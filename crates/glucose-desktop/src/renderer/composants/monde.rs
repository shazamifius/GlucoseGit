//! **Le monde dans un tampon qui dure, côté processeur** (🐞 53, fiche 301) : le gris de tous les
//! nœuds de texte du tableau, relevé **une fois** en unités du monde, par tuile — et plus à
//! chaque image.
//!
//! Avant, `composants_de_texte` parcourait chaque nœud visible à chaque image, en relevait les
//! formes à l'écran, et la carte les recevait en entier (104 000 formes, 15 Mo) : un pixel de
//! défilement les invalidait toutes. Ici, un nœud se relève dans **la tuile de sa cellule** (la
//! cellule de l'index spatial : mille unités), en coordonnées locales à l'origine de cette tuile ;
//! la tuile garde ses primitives tant que ses nœuds ne changent pas. Ce qui change à chaque image
//! tient dans l'uniforme de la carte : l'échelle et le décalage, calculés en `f64`.
//!
//! # Ce qui change une tuile
//!
//! Le tableau (sa version), le thème, les lentilles (la présence d'un nœud), les passages qui
//! brillent, et ce qui **n'est plus à sa place du document** — un nœud en glissade, un nœud qu'on
//! édite : ils se dessinent par l'ancien chemin, à leur place vue, et la tuile les laisse. Quand le
//! repère change, chaque nœud se résume en une clé ; une tuile dont la clé n'a pas bougé garde ses
//! primitives (et sa version : la carte ne les relit pas).

use super::contenu::{Contenu, Passages};
use super::Regime;
use crate::params::{Eclairage, ViewPass};
use crate::present::formes_gpu::{Genre, Monde as MondeDesFormes, Primitive};
use crate::present::lueurs_gpu::{Lueur, Monde as MondeDesLueurs};
use crate::present::monde_gpu::{Tuile as TuileGpu, Vue};
use crate::renderer::card::vecteurs::carte_en_gris;
use crate::renderer::halo;
use crate::renderer::pass::{Clip, Pass};
use crate::renderer::scale::WorldScale;
use crate::renderer::vectoriel::Releve;
use crate::renderer::{PaintKit, TextEditSession};
use glucose_core::store::Store;
use glucose_core::timeline::TemporalFilter;
use glucose_core::types::{Annotation, Board, Viewport};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// **La cellule d'une tuile** : celle de l'index spatial (`SpatialHash::new(1000.0)`,
/// `renderer.rs`) — aucune taille de plus à choisir.
pub(in crate::renderer) const CELLULE: f64 = 1000.0;

/// L'infini d'un relevé qui ne rogne rien : le plus grand écran qu'on puisse nommer.
const SANS_BORNE: f32 = 1.0e9;

/// Ce dont dépend ce que les tuiles portent : s'il change, chaque nœud se résume de nouveau.
#[derive(Debug, Clone, PartialEq)]
struct Repere {
    tableau: String,
    version: u64,
    theme: u64,
    lentilles: (Option<TemporalFilter>, Option<String>),
    eclairages: Vec<Eclairage>,
    /// Les lueurs désignées : leur vivacité, par nœud.
    designees: Vec<(String, f32)>,
    /// Les nœuds qui se voient ailleurs que dans le document : glissade, saisie.
    volants: Vec<String>,
}

/// Une tuile : le gris de ses nœuds, en unités du monde relatives à son origine.
struct Tuile {
    rang: u32,
    /// Ce que ses nœuds ont montré : la tuile ne se relève que si elle change.
    cle: u64,
    origine: (f64, f64),
    /// Où ses formes touchent le monde : gauche, haut, droite, bas.
    boite: [f64; 4],
    version: u64,
    primitives: Arc<Vec<Primitive>>,
    lueurs: Arc<Vec<Lueur>>,
}

/// Les tuiles du monde, d'une image à l'autre.
#[derive(Default)]
pub(in crate::renderer) struct Pavage {
    repere: Option<Repere>,
    chantier: Option<Chantier>,
    tuiles: HashMap<(i32, i32), Tuile>,
    libres: Vec<u32>,
    prochain: u32,
    versions: u64,
}

/// Ce que le monde lit hors du document : les passages qui brillent, les lueurs désignées, la saisie.
pub(in crate::renderer) type Reglages<'a> = (
    &'a [Eclairage],
    &'a [(String, f32)],
    Option<&'a TextEditSession>,
);

/// Ce que le gris d'un nœud lit, hors de lui : tout le reste d'une image à l'autre.
struct Lecture<'a> {
    kit: PaintKit<'a>,
    store: &'a Store,
    eclairages: &'a [Eclairage],
    designees: &'a [(String, f32)],
}

/// **Une reconstruction en cours** : les nœuds du tableau groupés par cellule, et où on en est. Elle se
/// fait en plusieurs images au-dessus du seuil de détail (le préchauffage), d'un coup au-dessous.
struct Chantier {
    repere: Repere,
    /// Chaque cellule, et les rangs (dans le tableau) de ses nœuds de texte.
    cellules: Vec<((i32, i32), Vec<usize>)>,
    suivant: usize,
}

/// **Ce qu'une image donne au préchauffage** : le quart de la période d'une image à cent images par
/// seconde (la charte) — dix millisecondes, le quart. Aucune image n'en pâtit, et une tuile prête
/// d'avance n'a plus de raison de bloquer le passage du seuil.
pub(in crate::renderer) const PRECHAUFFAGE: Duration = Duration::from_micros(2_500);

impl Pavage {
    /// **Tient les tuiles à jour** : relance la reconstruction si le repère a changé, et l'avance —
    /// d'un coup si `budget` est `None` (sous le seuil, où l'image en a besoin), dans ce temps sinon
    /// (au-dessus, où on prépare).
    pub(in crate::renderer) fn avancer(
        &mut self,
        (kit, store, pass): (PaintKit<'_>, &Store, ViewPass<'_>),
        (eclairages, designees, edition): Reglages<'_>,
        budget: Option<Duration>,
    ) {
        let Some(board) = pass.board else {
            return;
        };
        let repere = repere_de(board, (store, kit), (pass, eclairages, designees, edition));
        let en_cours = self.chantier.as_ref().is_some_and(|c| c.repere == repere);
        if !en_cours && self.repere.as_ref() == Some(&repere) {
            return;
        }
        let mut chantier = match self.chantier.take().filter(|_| en_cours) {
            Some(c) => c,
            None => Chantier::ouvrir(board, repere),
        };
        let lecture = Lecture {
            kit,
            store,
            eclairages,
            designees,
        };
        let debut = Instant::now();
        while let Some((cellule, rangs)) = chantier.cellules.get(chantier.suivant) {
            let noeuds: Vec<&Annotation> =
                rangs.iter().map(|&r| board.annotation_de_rang(r)).collect();
            self.relever_la_tuile(*cellule, &noeuds, &lecture);
            chantier.suivant += 1;
            if budget.is_some_and(|b| debut.elapsed() >= b) {
                break;
            }
        }
        if chantier.suivant < chantier.cellules.len() {
            self.chantier = Some(chantier);
            return;
        }
        // Fini : les tuiles qui n'ont plus de nœud s'en vont.
        let gardees: HashSet<(i32, i32)> = chantier.cellules.iter().map(|(c, _)| *c).collect();
        let partis: Vec<(i32, i32)> = (self.tuiles.keys())
            .filter(|c| !gardees.contains(*c))
            .copied()
            .collect();
        for c in partis {
            if let Some(t) = self.tuiles.remove(&c) {
                self.libres.push(t.rang);
            }
        }
        self.repere = Some(chantier.repere);
    }

    /// **Le monde de cette image** : sous le seuil, les tuiles se tiennent à jour d'un coup, et se
    /// posent ; juste au-dessus, elles se préparent dans le temps qui reste, pour que le seuil ne
    /// bloque pas.
    pub(in crate::renderer) fn pour_l_image(
        &mut self,
        (regime, gris): (&Regime, bool),
        vue: (PaintKit<'_>, &Store, ViewPass<'_>),
        lecture: Reglages<'_>,
    ) -> (MondeDesFormes, MondeDesLueurs) {
        if gris {
            self.avancer(vue, lecture, None);
            return self.a_poser(regime);
        }
        if regime.est_au_franchissement() {
            self.avancer(vue, lecture, Some(PRECHAUFFAGE));
        }
        Default::default()
    }

    /// **Le monde de cette image** : les tuiles qui touchent l'écran — leurs formes et leurs lueurs.
    pub(in crate::renderer) fn a_poser(&self, regime: &Regime) -> (MondeDesFormes, MondeDesLueurs) {
        let vp = regime.vue;
        let (largeur, hauteur) = (regime.ecran.0 as f64, regime.ecran.1 as f64);
        // L'écran, dans le monde : ce que les tuiles ont à toucher pour se poser.
        // Élargi de quatre pixels : le flou d'une lueur et le demi-pixel d'une forme dépassent.
        let marge = 4.0 / vp.scale;
        let ecran = [
            -vp.x / vp.scale - marge,
            -vp.y / vp.scale - marge,
            (largeur - vp.x) / vp.scale + marge,
            (hauteur - vp.y) / vp.scale + marge,
        ];
        let mut visibles: Vec<&Tuile> = (self.tuiles.values())
            .filter(|t| touche(t.boite, ecran))
            .collect();
        // Un ordre qui ne dépend pas de la table de hachage : l'image est la même d'une fois sur l'autre.
        visibles.sort_by_key(|t| t.rang);
        let vue = Vue {
            echelle: vp.scale,
            decalage: (vp.x, vp.y),
        };
        fn tuile<T>(t: &Tuile, elements: &Arc<Vec<T>>) -> TuileGpu<T> {
            TuileGpu {
                rang: t.rang,
                origine: t.origine,
                version: t.version,
                elements: Arc::clone(elements),
            }
        }
        let formes = (visibles.iter()).map(|t| tuile(t, &t.primitives)).collect();
        let lueurs = (visibles.iter()).map(|t| tuile(t, &t.lueurs)).collect();
        (
            MondeDesFormes {
                vue,
                tuiles: formes,
            },
            MondeDesLueurs {
                vue,
                tuiles: lueurs,
            },
        )
    }

    /// Relève la tuile de cette cellule — si ses nœuds ont changé depuis la dernière fois.
    fn relever_la_tuile(
        &mut self,
        cellule: (i32, i32),
        noeuds: &[&Annotation],
        lecture: &Lecture<'_>,
    ) {
        let cle = cle_de_la_tuile(noeuds, lecture);
        if self.tuiles.get(&cellule).is_some_and(|t| t.cle == cle) {
            return;
        }
        self.versions += 1;
        let rang = self.tuiles.get(&cellule).map_or_else(
            || {
                self.libres.pop().unwrap_or_else(|| {
                    self.prochain += 1;
                    self.prochain - 1
                })
            },
            |t| t.rang,
        );
        let origine = (
            f64::from(cellule.0) * CELLULE,
            f64::from(cellule.1) * CELLULE,
        );
        let (primitives, lueurs, boite) = relever(noeuds, origine, lecture);
        self.tuiles.insert(
            cellule,
            Tuile {
                rang,
                cle,
                origine,
                boite,
                version: self.versions,
                primitives: Arc::new(primitives),
                lueurs: Arc::new(lueurs),
            },
        );
    }
}

impl Chantier {
    /// Les nœuds de texte du tableau, dans la cellule de leur coin ; ceux qui ne sont pas à leur
    /// place du document n'y sont pas.
    fn ouvrir(board: &Board, repere: Repere) -> Self {
        let volants: HashSet<&str> = repere.volants.iter().map(String::as_str).collect();
        let mut cellules: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (rang, ann) in board.annotations_avec_rang() {
            let Annotation::Text { x, y, .. } = ann else {
                continue;
            };
            if ann.size().is_none() || volants.contains(ann.id()) {
                continue;
            }
            let cellule = ((x / CELLULE).floor() as i32, (y / CELLULE).floor() as i32);
            cellules.entry(cellule).or_default().push(rang);
        }
        let mut cellules: Vec<_> = cellules.into_iter().collect();
        // Un ordre qui ne dépend pas de la table de hachage : les rangs des tuiles sont les mêmes
        // d'une fois sur l'autre.
        cellules.sort_by_key(|(c, _)| *c);
        Self {
            repere,
            cellules,
            suivant: 0,
        }
    }
}

/// Ce que le repère lit de l'image : les nœuds en vol, les éclairages, les passages désignés, la saisie.
type DeLImage<'a> = (
    ViewPass<'a>,
    &'a [Eclairage],
    &'a [(String, f32)],
    Option<&'a TextEditSession>,
);

fn repere_de(
    board: &Board,
    (store, kit): (&Store, PaintKit<'_>),
    (pass, eclairages, designees, edition): DeLImage<'_>,
) -> Repere {
    let mut volants: Vec<String> = pass.vues.iter().map(|(_, a)| a.id().to_string()).collect();
    volants.extend(edition.map(|e| e.ann_id.clone()));
    volants.sort();
    volants.dedup();
    let l = store.lentilles();
    Repere {
        tableau: board.id.to_string(),
        version: store.version,
        theme: kit.theme.empreinte(),
        lentilles: (l.periode, l.domaine.map(str::to_string)),
        eclairages: eclairages.to_vec(),
        designees: designees.to_vec(),
        volants,
    }
}

/// L'écran touche-t-il cette boîte ? Les deux sont `[gauche, haut, droite, bas]`, dans le monde.
fn touche(a: [f64; 4], b: [f64; 4]) -> bool {
    a[2] >= b[0] && a[0] <= b[2] && a[3] >= b[1] && a[1] <= b[3]
}

/// **Ce que le gris d'un nœud montre**, et la couleur qu'il prend : la teinte, le papier, les
/// passages, la présence.
fn contenu_de(ann: &Annotation, lecture: &Lecture<'_>) -> Option<(Contenu, f32)> {
    let Annotation::Text { x, y, text, .. } = ann else {
        return None;
    };
    let (w, h) = ann.size()?;
    let teinte = lecture.kit.sens.teinte(ann);
    let eclaires = crate::renderer::passages::eclaires_de(lecture.eclairages, ann.id(), teinte)
        .map(|e| Passages {
            plages: e.plages.to_vec(),
            teinte: e.teinte,
        });
    let contenu = Contenu::Carte {
        origine: (*x, *y),
        taille: (w as f32, h as f32),
        corps: text.clone(),
        teinte,
        fond: crate::renderer::card::papier(lecture.kit.theme),
        eclaires,
        edition: None,
    };
    Some((contenu, lecture.store.presence(ann.regard())))
}

/// La clé d'une tuile : tout ce que ses nœuds lui font porter, dans leur ordre.
fn cle_de_la_tuile(noeuds: &[&Annotation], lecture: &Lecture<'_>) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    lecture.kit.theme.empreinte().hash(&mut h);
    for ann in noeuds {
        let Annotation::Text { x, y, text, .. } = ann else {
            continue;
        };
        let (w, hauteur) = ann.size().unwrap_or_default();
        [*x, *y, w, hauteur].map(f64::to_bits).hash(&mut h);
        text.hash(&mut h);
        let teinte = lecture.kit.sens.teinte(ann);
        teinte.hash(&mut h);
        let eclaires = crate::renderer::passages::eclaires_de(lecture.eclairages, ann.id(), teinte);
        if let Some(e) = eclaires {
            (e.plages, e.teinte).hash(&mut h);
        }
        lecture.store.presence(ann.regard()).to_bits().hash(&mut h);
        // Ce que sa lueur lit : sa sûreté, sa vivacité (désignée ou non).
        lecture.kit.sens.lueur(ann).1.to_bits().hash(&mut h);
        vivacite_de(ann, lecture.designees).to_bits().hash(&mut h);
    }
    h.finish()
}

/// La vivacité de la lueur d'un nœud : désigné, ou au repos (`halo::Eclat::de`).
fn vivacite_de(ann: &Annotation, designees: &[(String, f32)]) -> f32 {
    (designees.iter())
        .find(|(id, _)| id == ann.id())
        .map_or(0.0, |(_, v)| v.clamp(0.0, 1.0))
}

/// **La passe des tuiles** : l'échelle 1, la vue calée sur l'origine de la tuile (le local), rien
/// qui rogne. C'est elle qui fait de `écran = local × échelle + décalage` une égalité.
fn passe_locale<'a>(kit: PaintKit<'a>, origine: (f64, f64)) -> Pass<'a> {
    let echelle = WorldScale::new(1.0, 1.0);
    Pass {
        typography: kit.typography,
        math: kit.math,
        mises_en_page: kit.mises_en_page,
        tints: kit.tints,
        theme: kit.theme,
        vp: Viewport {
            x: -origine.0,
            y: -origine.1,
            scale: 1.0,
        },
        scale: echelle,
        clip: Clip::nouveau((SANS_BORNE, SANS_BORNE), -SANS_BORNE, echelle),
        poignees: false,
    }
}

/// **Le gris et la lueur de ces nœuds, en unités du monde relatives à `origine`**, et où ils
/// touchent le monde.
fn relever(
    noeuds: &[&Annotation],
    origine: (f64, f64),
    lecture: &Lecture<'_>,
) -> (Vec<Primitive>, Vec<Lueur>, [f64; 4]) {
    let ctx = passe_locale(lecture.kit, origine);
    let (vp, echelle) = (ctx.vp, ctx.scale);
    let mut releve = Releve::nouveau((SANS_BORNE, SANS_BORNE));
    let mut lueurs = Vec::with_capacity(noeuds.len());
    for ann in noeuds {
        let Some((contenu, presence)) = contenu_de(ann, lecture) else {
            continue;
        };
        let Some(carte) = contenu.carte() else {
            continue;
        };
        let avant = releve.primitives.len();
        carte_en_gris(&ctx, carte, &mut releve);
        if presence < 1.0 {
            for p in &mut releve.primitives[avant..] {
                p.couleur = p.couleur.map(|v| v * presence);
            }
        }
        lueurs.extend(sa_lueur(ann, presence, (&vp, echelle), lecture));
    }
    let boite = boite_des_formes(&releve.primitives, &lueurs, origine);
    (releve.primitives, lueurs, boite)
}

/// **La lueur de ce nœud**, en unités du monde : celle que `lueurs_a_poser` pose à l'écran, à
/// l'échelle 1 et sans rogner. Sa portée est celle d'un flou continu : à l'écran, la carte y ajoute
/// deux pixels — le quad n'est qu'une borne, la loi est analytique.
fn sa_lueur(
    ann: &Annotation,
    presence: f32,
    (vp, echelle): (&Viewport, WorldScale),
    lecture: &Lecture<'_>,
) -> Option<Lueur> {
    let mesure = (
        lecture.kit.typography,
        lecture.kit.math,
        lecture.kit.mises_en_page,
    );
    let montree = crate::renderer::card::boite_montree(mesure, ann, None)?;
    let eclat = halo::Eclat::de(ann, lecture.designees);
    let (teinte, surete) = lecture.kit.sens.lueur(ann);
    let alpha = halo::alpha_montre(eclat, surete, presence);
    let cadre = (SANS_BORNE, SANS_BORNE, -SANS_BORNE);
    let boite = halo::halo_geometry(montree, (vp, echelle), cadre, eclat)?;
    let mut lueur = Lueur::de(boite, teinte, alpha);
    // Le flou continu : la portée d'un sigma de 64, ramenée à celui-ci (un peu large, jamais courte).
    const REFERENCE: f32 = 64.0;
    lueur.portee = halo::portee_du_flou(REFERENCE, alpha) / REFERENCE * lueur.sigma * 1.02;
    Some(lueur)
}

/// Où ces formes et ces lueurs touchent le monde : gauche, haut, droite, bas.
fn boite_des_formes(primitives: &[Primitive], lueurs: &[Lueur], origine: (f64, f64)) -> [f64; 4] {
    let mut boite = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut etendre = |g: f32, h: f32, d: f32, b: f32, marge: f32| {
        boite[0] = boite[0].min(origine.0 + f64::from(g - marge));
        boite[1] = boite[1].min(origine.1 + f64::from(h - marge));
        boite[2] = boite[2].max(origine.0 + f64::from(d + marge));
        boite[3] = boite[3].max(origine.1 + f64::from(b + marge));
    };
    for p in primitives {
        if let Genre::Arrondi { forme, demi } = &p.genre {
            etendre(
                forme.gauche,
                forme.haut,
                forme.droite,
                forme.bas,
                demi + 1.0,
            );
        }
    }
    for l in lueurs {
        etendre(l.gauche, l.haut, l.droite, l.bas, l.portee + 2.0);
    }
    boite
}

impl Regime {
    /// **Cette image est-elle juste au-dessus du seuil ?** Les textures y viennent d'être demandées
    /// (🐞 71) : les tuiles du gris se préparent.
    pub(in crate::renderer) fn est_au_franchissement(&self) -> bool {
        !WorldScale::new(self.vue.scale * 0.5, self.densite).draws_detail()
    }

    /// **Cette image est-elle au gris ?** Sous le seuil de détail (SCALE-2), un nœud de texte n'est
    /// que le gris de ses lignes : c'est le régime où les tuiles du monde le portent.
    pub(in crate::renderer) fn est_au_gris(&self) -> bool {
        !WorldScale::new(self.vue.scale, self.densite).draws_detail()
    }
}

#[cfg(test)]
mod tests;
