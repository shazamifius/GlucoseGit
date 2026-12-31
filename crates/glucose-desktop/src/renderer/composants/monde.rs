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
use crate::present::formes_gpu::{Monde as MondeDesFormes, Primitive};
use crate::present::lueurs_gpu::{Lueur, Monde as MondeDesLueurs};
use crate::present::lumiere_gpu::Encre;
use crate::present::monde_gpu::{Tuile as TuileGpu, Vue};
use crate::renderer::pass::{Clip, Pass};
use crate::renderer::scale::WorldScale;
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
    /// Les couleurs que l'IA donne aux textes arrivent après le document, sans que sa version avance :
    /// sans elles ici, les halos d'un document ouvert restaient gris jusqu'au premier geste.
    sens: u64,
    /// Les textes posés sur quelque chose (fiche 676) : ils se relèvent avec l'index, parfois sans que la version avance.
    poses: u64,
    lentilles: (Option<TemporalFilter>, Option<String>, Option<u64>),
    /// Combien de nœuds ont leur main connue, si la lumière la dit : l'histoire l'apprend après le document.
    ecrits: usize,
    eclairages: Vec<Eclairage>,
    /// Les lueurs désignées : leur vivacité, par nœud.
    designees: Vec<(String, f32)>,
    /// Les nœuds qui se voient ailleurs que dans le document : glissade, saisie.
    volants: Vec<String>,
    /// Les annotations que le geste en cours a touchées (🐞 102) : la version du document n'avance
    /// qu'à sa fin, et la tuile gardait la lueur d'un texte qu'on glisse à sa place de départ.
    en_geste: Vec<u32>,
    /// La membrane du focus : son contenu se montre à sa place vraie, même minimisée (🐞 84).
    focus: Option<String>,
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
    /// Ce que ses lignes éclairent de loin (fiche 675) ; rien, réglage éteint.
    encres: Arc<Vec<Encre>>,
    /// Le rang, dans le tableau, du nœud de chaque forme et de chaque lueur.
    cles_p: Arc<Vec<u32>>,
    cles_l: Arc<Vec<u32>>,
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
    /// Les cellules dont la tuile attend d'être relevée : absente, ou relevée pour d'autres nœuds.
    perimees: HashSet<(i32, i32)>,
    /// Les jours où l'on a écrit, tels que les tuiles les disent ; aucun, lumière éteinte.
    jours: Arc<Jours>,
    /// Cette image : a-t-on résumé tout le tableau, et combien de tuiles a-t-on relevées (la mesure).
    pub(in crate::renderer) cette_image: (bool, u32),
}

/// Ce que le monde lit hors du document : les passages qui brillent, les lueurs désignées, la saisie,
/// les annotations que le geste en cours a touchées, la membrane du focus.
pub(in crate::renderer) type Reglages<'a> = (
    &'a [Eclairage],
    &'a [(String, f32)],
    Option<&'a TextEditSession>,
    (&'a [u32], Option<&'a str>),
);

/// Ce que le gris d'un nœud lit, hors de lui : tout le reste d'une image à l'autre.
struct Lecture<'a> {
    kit: PaintKit<'a>,
    store: &'a Store,
    eclairages: &'a [Eclairage],
    designees: &'a [(String, f32)],
    /// Qui a écrit chaque nœud, si la lumière le dit (fiche 675).
    ecrits: encre::Ecrits<'a>,
    /// Les jours où l'on a écrit dans ce tableau : ce que la lumière dit de *quand* (fiche 681).
    jours: &'a Jours,
}

/// **Une reconstruction en cours** : les nœuds du tableau groupés par cellule, et où on en est. Elle se
/// fait en plusieurs images au-dessus du seuil de détail (le préchauffage), d'un coup au-dessous.
struct Chantier {
    repere: Repere,
    /// Chaque cellule, les rangs (dans le tableau) de ses nœuds de texte, et ce qu'ils montrent.
    cellules: Vec<Cellule>,
    /// Les cellules dont la tuile n'est pas à jour (indices de `cellules`) : celles-là se relèvent.
    a_faire: Vec<usize>,
}

struct Cellule {
    cellule: (i32, i32),
    rangs: Vec<usize>,
    /// Ce que ses nœuds montrent : la tuile ne se relève que si elle change.
    cle: u64,
}

/// **Ce que les tuiles ne portent pas à cette image** : les cellules dont la tuile n'est pas à
/// jour, et les annotations que le geste en cours a touchées (🐞 102). Les unes et les autres se
/// dessinent par l'ancien chemin — à leur place vue — et non par la tuile.
#[derive(Debug, Clone, Default)]
pub(in crate::renderer) struct Retard {
    pub cellules: HashSet<(i32, i32)>,
    /// Triées : les indices au présent (`SuiviDuGeste::annotations_touchees`).
    pub en_geste: Vec<u32>,
}

#[cfg(test)]
impl Retard {
    /// Seulement des cellules pas encore prêtes : hors geste.
    pub fn des_cellules(cellules: HashSet<(i32, i32)>) -> Self {
        Self {
            cellules,
            en_geste: Vec::new(),
        }
    }
}

/// **Ce qu'une image donne aux tuiles** : le quart de la période d'une image à cent images par
/// seconde (la charte) — dix millisecondes, le quart. À toute échelle : un tableau qui change ou qui
/// s'ouvre se retaille en quelques images, et le zoom le plus rapide ne rencontre plus de tuile à froid.
pub(in crate::renderer) const PRECHAUFFAGE: Duration = Duration::from_micros(2_500);

impl Pavage {
    /// Les deux compteurs de l'image : le résumé des clés s'est-il ouvert, combien de tuiles relevées.
    pub(in crate::renderer) fn compter_l_image(&self) {
        crate::perf::compteur("monde_ouvert", f64::from(u8::from(self.cette_image.0)));
        crate::perf::compteur("monde_relevees", f64::from(self.cette_image.1));
    }

    /// **Tient les tuiles à jour, sous un budget de temps par image** : ce que le document dit de
    /// nouveau se résume d'abord (une clé par cellule : peu coûteux), puis les tuiles périmées se
    /// relèvent — celles que l'écran touche d'abord —, au moins une par image, et plus tant que
    /// `budget` n'est pas écoulé. Ce qui n'est pas prêt se dessine par l'ancien chemin
    /// ([`Pavage::pour_l_image`]) : aucune image ne paie la reconstruction entière.
    pub(in crate::renderer) fn avancer(
        &mut self,
        (kit, store, pass): (PaintKit<'_>, &Store, ViewPass<'_>),
        (eclairages, designees, edition, en_geste): Reglages<'_>,
        (budget, ecran): (Duration, [f64; 4]),
    ) {
        self.cette_image = (false, 0);
        // **Un seul budget pour tout le travail des tuiles de l'image** (🐞 69, 10/12) : le chronomètre part
        // ici, avant le résumé des clés (`ouvrir`, 2,9 ms sur 26 000 nœuds) — qui s'ajoutait au budget des
        // relevés, hors de lui, et faisait les images de 11 ms quand le tableau change.
        let debut = Instant::now();
        let Some(board) = pass.board else {
            return;
        };
        let repere = repere_de(
            board,
            (store, kit),
            (pass, eclairages, designees, edition),
            en_geste,
        );
        let en_cours = self.chantier.as_ref().is_some_and(|c| c.repere == repere);
        if !en_cours && self.repere.as_ref() == Some(&repere) {
            return;
        }
        let ecrits = encre::ecrits(store, kit, &board.id);
        if !en_cours {
            self.jours = Arc::new(Jours::du(board, ecrits));
        }
        let jours = Arc::clone(&self.jours);
        let lecture = Lecture {
            kit,
            store,
            eclairages,
            designees,
            ecrits,
            jours: &jours,
        };
        let mut chantier = match self.chantier.take().filter(|_| en_cours) {
            Some(c) => c,
            None => {
                self.cette_image.0 = true;
                self.ouvrir(board, repere, &lecture)
            }
        };
        // Ce que l'écran touche se relève d'abord (le tri est stable : l'ordre des cellules reste).
        let touchee = |i: &usize| {
            let (cx, cy) = chantier.cellules[*i].cellule;
            let (x, y) = (f64::from(cx) * CELLULE, f64::from(cy) * CELLULE);
            !touche([x, y, x + CELLULE, y + CELLULE], ecran)
        };
        let mut ordre = std::mem::take(&mut chantier.a_faire);
        ordre.sort_by_key(touchee);
        let mut faits = 0;
        for &i in &ordre {
            let c = &chantier.cellules[i];
            let noeuds: Vec<(usize, &Annotation)> = (c.rangs.iter())
                .map(|&r| (r, board.annotation_de_rang(r)))
                .collect();
            self.relever_la_tuile((c.cellule, c.cle), &noeuds, &lecture);
            self.perimees.remove(&c.cellule);
            faits += 1;
            self.cette_image.1 += 1;
            if debut.elapsed() >= budget {
                break;
            }
        }
        ordre.drain(..faits);
        chantier.a_faire = ordre;
        if chantier.a_faire.is_empty() {
            self.repere = Some(chantier.repere);
        } else {
            self.chantier = Some(chantier);
        }
    }

    /// **Ouvre une reconstruction** : les cellules du tableau avec leur clé, les tuiles qui n'ont
    /// plus de nœud s'en vont, et celles dont la clé a changé deviennent périmées.
    fn ouvrir(&mut self, board: &Board, repere: Repere, lecture: &Lecture<'_>) -> Chantier {
        let mut chantier = Chantier::ouvrir(board, repere, lecture);
        let gardees: HashSet<(i32, i32)> = chantier.cellules.iter().map(|c| c.cellule).collect();
        let partis: Vec<(i32, i32)> = (self.tuiles.keys())
            .filter(|c| !gardees.contains(*c))
            .copied()
            .collect();
        for c in partis {
            if let Some(t) = self.tuiles.remove(&c) {
                self.libres.push(t.rang);
            }
        }
        chantier.a_faire = (0..chantier.cellules.len())
            .filter(|&i| {
                let c = &chantier.cellules[i];
                self.tuiles.get(&c.cellule).is_none_or(|t| t.cle != c.cle)
            })
            .collect();
        self.perimees = (chantier.a_faire.iter())
            .map(|&i| chantier.cellules[i].cellule)
            .collect();
        chantier
    }

    /// **Le monde de cette image** : les tuiles se tiennent à jour sous un budget de temps — à
    /// toute échelle, aucun seuil : le zoom le plus rapide trouve ce qui a eu le temps d'être prêt, et
    /// le reste (`Retard`) se dessine par l'ancien chemin. Au-dessus du seuil de détail, rien ne se
    /// pose (`None`).
    pub(in crate::renderer) fn pour_l_image(
        &mut self,
        (regime, gris): (&Regime, bool),
        vue: (PaintKit<'_>, &Store, ViewPass<'_>),
        lecture: Reglages<'_>,
    ) -> (MondeDesFormes, MondeDesLueurs, Option<Retard>) {
        self.avancer(vue, lecture, (PRECHAUFFAGE, ecran_du_monde(regime)));
        let (formes, lueurs) = self.a_poser(regime);
        // Les lueurs vivent dans les tuiles à toute échelle (leur géométrie est homogène à
        // l'échelle) ; les formes, seulement au gris : au-dessus, chaque texte a sa texture.
        let formes = if gris { formes } else { Default::default() };
        let (_, _, _, (en_geste, _)) = lecture;
        let retard = Retard {
            cellules: self.perimees.clone(),
            en_geste: en_geste.to_vec(),
        };
        (formes, lueurs, Some(retard))
    }

    /// **Le monde de cette image** : les tuiles qui touchent l'écran — leurs formes et leurs lueurs.
    pub(in crate::renderer) fn a_poser(&self, regime: &Regime) -> (MondeDesFormes, MondeDesLueurs) {
        let vp = regime.vue;
        let ecran = ecran_du_monde(regime);
        let mut visibles: Vec<&Tuile> = (self.tuiles.iter())
            .filter(|(c, t)| !self.perimees.contains(*c) && touche(t.boite, ecran))
            .map(|(_, t)| t)
            .collect();
        // Un ordre qui ne dépend pas de la table de hachage : l'image est la même d'une fois sur l'autre.
        visibles.sort_by_key(|t| t.rang);
        let vue = Vue {
            echelle: vp.scale,
            decalage: (vp.x, vp.y),
        };
        fn tuile<T>(t: &Tuile, (elements, cles): (&Arc<Vec<T>>, &Arc<Vec<u32>>)) -> TuileGpu<T> {
            TuileGpu {
                rang: t.rang,
                origine: t.origine,
                version: t.version,
                elements: Arc::clone(elements),
                cles: Arc::clone(cles),
            }
        }
        let formes = (visibles.iter())
            .map(|t| tuile(t, (&t.primitives, &t.cles_p)))
            .collect();
        let lueurs = (visibles.iter())
            .map(|t| tuile(t, (&t.lueurs, &t.cles_l)))
            .collect();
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

    /// Relève la tuile de cette cellule, pour ce que ses nœuds montrent (`cle`).
    fn relever_la_tuile(
        &mut self,
        (cellule, cle): ((i32, i32), u64),
        noeuds: &[(usize, &Annotation)],
        lecture: &Lecture<'_>,
    ) {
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
        let gris = releve::relever(noeuds, origine, lecture);
        self.tuiles.insert(
            cellule,
            Tuile {
                rang,
                cle,
                origine,
                boite: gris.boite,
                version: self.versions,
                primitives: Arc::new(gris.primitives),
                lueurs: Arc::new(gris.lueurs),
                encres: Arc::new(gris.encres),
                cles_p: Arc::new(gris.cles_p),
                cles_l: Arc::new(gris.cles_l),
            },
        );
    }
}

/// La cellule du coin d'un nœud de texte : celle de sa tuile. Les autres n'ont pas de tuile.
pub(in crate::renderer) fn cellule_de(ann: &Annotation) -> Option<(i32, i32)> {
    let Annotation::Text { x, y, .. } = ann else {
        return None;
    };
    ann.size()?;
    Some(((x / CELLULE).floor() as i32, (y / CELLULE).floor() as i32))
}

/// L'écran, dans le monde : ce que les tuiles ont à toucher pour se poser. Élargi de quatre pixels :
/// le flou d'une lueur et le demi-pixel d'une forme dépassent.
fn ecran_du_monde(regime: &Regime) -> [f64; 4] {
    let vp = regime.vue;
    let (largeur, hauteur) = (f64::from(regime.ecran.0), f64::from(regime.ecran.1));
    let marge = 4.0 / vp.scale;
    let (g, h) = vp.vers_le_monde((0.0, 0.0));
    let (d, b) = vp.vers_le_monde((largeur, hauteur));
    [g - marge, h - marge, d + marge, b + marge]
}

impl Chantier {
    /// Les nœuds de texte du tableau, dans la cellule de leur coin, avec leur clé ; ceux qui ne
    /// sont pas à leur place du document n'y sont pas. `a_faire` se remplit à l'ouverture.
    fn ouvrir(board: &Board, repere: Repere, lecture: &Lecture<'_>) -> Self {
        let volants: HashSet<&str> = repere.volants.iter().map(String::as_str).collect();
        let en_geste = |rang: usize| repere.en_geste.binary_search(&(rang as u32)).is_ok();
        let mut par_cellule: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        // Le contenu d'une minimisée se dessine par ses sous-vues, à son échelle : jamais à sa place vraie —
        // **sauf en focus sur elle** (🐞 84). Lue sans le focus, cette carte en privait les tuiles, que
        // personne ne remplaçait : ses textes disparaissaient de loin, et leurs lueurs à tout zoom.
        let focus = repere.focus.as_deref();
        let reduites = glucose_core::membrane_reduite::carte_des_reductions(board, focus);
        for (rang, ann) in board.annotations_avec_rang() {
            let Some(cellule) = cellule_de(ann) else {
                continue;
            };
            let reduit = reduites.as_ref().is_some_and(|c| c.de(ann.id()).is_some());
            if !volants.contains(ann.id()) && !en_geste(rang) && !reduit {
                par_cellule.entry(cellule).or_default().push(rang);
            }
        }
        let mut cellules: Vec<Cellule> = (par_cellule.into_iter())
            .map(|(cellule, rangs)| {
                let noeuds: Vec<&Annotation> =
                    rangs.iter().map(|&r| board.annotation_de_rang(r)).collect();
                let cle = cle_de_la_tuile(&noeuds, lecture);
                Cellule {
                    cellule,
                    rangs,
                    cle,
                }
            })
            .collect();
        // Un ordre qui ne dépend pas de la table de hachage : les rangs des tuiles sont les mêmes
        // d'une fois sur l'autre.
        cellules.sort_by_key(|c| c.cellule);
        Self {
            repere,
            cellules,
            a_faire: Vec::new(),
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
    (en_geste, focus): (&[u32], Option<&str>),
) -> Repere {
    let mut volants: Vec<String> = pass.vues.iter().map(|(_, v)| v.id().to_string()).collect();
    volants.extend(edition.map(|e| e.ann_id.clone()));
    volants.sort();
    volants.dedup();
    let l = store.lentilles();
    Repere {
        tableau: board.id.to_string(),
        version: store.version,
        theme: kit.theme.empreinte(),
        sens: kit.sens.revision(),
        poses: kit.defilement.poses.revision(),
        lentilles: (
            l.periode,
            l.domaine.map(|d| d.id.to_string()),
            l.allumes.map(|a| a.numero()),
        ),
        ecrits: encre::ecrits(store, kit, &board.id).map_or(0, HashMap::len),
        eclairages: eclairages.to_vec(),
        designees: designees.to_vec(),
        volants,
        en_geste: en_geste.to_vec(),
        focus: focus.map(str::to_string),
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
    let papier = crate::renderer::card::papier_du(lecture.kit);
    let contenu = Contenu::Carte {
        origine: (*x, *y),
        taille: (w as f32, h as f32),
        corps: text.clone(),
        teinte: papier.couleurs(lecture.kit.sens, ann),
        fond: papier.de(ann, None),
        eclaires,
        edition: None,
        defile: lecture.kit.defilement.de(ann.id(), ann.rect()?),
    };
    Some((contenu, lecture.store.presence(ann.regard())))
}

/// La clé d'une tuile : tout ce que ses nœuds lui font porter, dans leur ordre.
fn cle_de_la_tuile(noeuds: &[&Annotation], lecture: &Lecture<'_>) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    lecture.kit.theme.empreinte().hash(&mut h);
    let papier = crate::renderer::card::papier_du(lecture.kit);
    for ann in noeuds {
        let Annotation::Text { x, y, text, .. } = ann else {
            continue;
        };
        let (w, hauteur) = ann.size().unwrap_or_default();
        [*x, *y, w, hauteur].map(f64::to_bits).hash(&mut h);
        text.hash(&mut h);
        if let Some(r) = ann.rect() {
            lecture.kit.defilement.de(ann.id(), r).hash(&mut h);
        }
        let teinte = lecture.kit.sens.teinte(ann);
        teinte.hash(&mut h);
        let eclaires = crate::renderer::passages::eclaires_de(lecture.eclairages, ann.id(), teinte);
        if let Some(e) = eclaires {
            (e.plages, e.teinte).hash(&mut h);
        }
        lecture.store.presence(ann.regard()).to_bits().hash(&mut h);
        // Nu, ou sur son papier : une photo glissée dessous le lui rend. Et l'encre de ses mots, son contour.
        papier.de(ann, None).is_some().hash(&mut h);
        papier.couleurs(lecture.kit.sens, ann).hash(&mut h);
        // Ce que sa lueur lit : sa sûreté, sa vivacité (désignée ou non).
        lecture.kit.sens.lueur(ann).1.to_bits().hash(&mut h);
        vivacite_de(ann, lecture.designees).to_bits().hash(&mut h);
        lecture.store.est_allume(ann.id()).hash(&mut h);
        encre::hacher(ann, lecture, &mut h);
    }
    h.finish()
}

/// La vivacité de la lueur d'un nœud : désigné, ou au repos (`halo::Eclat::de`).
fn vivacite_de(ann: &Annotation, designees: &[(String, f32)]) -> f32 {
    let vivacite = crate::animation::designation::de(designees, ann.id());
    vivacite.map_or(0.0, |v| v.clamp(0.0, 1.0))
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

impl Regime {
    /// **Cette image est-elle au gris ?** Sous le seuil de détail (SCALE-2), un nœud de texte n'est
    /// que le gris de ses lignes : c'est le régime où les tuiles du monde le portent.
    pub(in crate::renderer) fn est_au_gris(&self) -> bool {
        !WorldScale::new(self.vue.scale, self.densite).draws_detail()
    }
}

#[cfg(test)]
mod allume_tests;
#[cfg(test)]
mod avis_tests;
mod encre;
mod releve;
pub(in crate::renderer) use encre::hors_tuile;
use encre::jours::Jours;
#[cfg(test)]
mod tests;
