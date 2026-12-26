//! **Le contenu des membranes minimisées, dessiné à leur échelle** (fiche 278, tranche 3).
//!
//! Le noyau dit quelle minimisée porte chaque nœud et la vue qu'elle lui prête
//! ([`glucose_core::membrane_reduite`]) ; ici, le cadrage d'une image en tire ses **sous-vues** :
//! la vue de la scène perd le contenu des minimisées, et chaque minimisée visible reçoit sa
//! propre vue — celle de l'écran composée de son échelle — et ses seuls rangs. Les passes ne le
//! savent pas : elles dessinent ce qu'on leur donne avec la vue qu'on leur donne, comme elles le
//! font pour une tuile.
//!
//! Le clic lit la même carte, pour viser ce qu'il voit.

use crate::params::ViewPass;
use glucose_core::membrane_reduite::{carte_des_reductions_figee, CarteDesReductions, Reduction};
use glucose_core::store::Store;
use glucose_core::types::Viewport;
use std::collections::HashMap;

/// Une vue prêtée par une minimisée : l'écran, composé de son échelle, et ce qu'elle porte.
#[derive(Debug, Clone, PartialEq)]
pub struct SousVue {
    pub vp: Viewport,
    pub rangs: Vec<u32>,
    /// La réduction qui la prête : ce qu'elle porte en `p` se voit en `decalage + echelle · p`.
    pub decalage: (f64, f64),
    pub echelle: f64,
    /// Son rang dans la carte des réductions : `None` pour une vue qui n'est pas dans une minimisée.
    pub cadre: Option<u32>,
    /// **Tant que son échelle s'anime** : l'écran composé de la réduction **d'où elle part**. Ses
    /// textures sont celles du repos, la carte graphique les pose plus petites ou plus grandes
    /// (REPOS-4) ; la mise en page nette ne se refait qu'au dernier pas.
    pub repos: Option<Viewport>,
}

impl SousVue {
    /// Une autre vue de l'écran — celle du repos d'un mouvement —, composée de la même réduction.
    pub fn composer(&self, vp: &Viewport) -> Viewport {
        composee(vp, self.decalage, self.echelle)
    }
}

/// **L'échelle d'une minimisée qui change, vue en train de changer** (fiche 278 : « l'échelle
/// s'anime doucement, 200 ms ») : elle part de ce qu'on voyait et rejoint la vraie sur l'amorti
/// universel, comme une glissade. Jamais dans le document.
#[derive(Debug, Clone, Copy, PartialEq)]
struct EchelleAnimee {
    depart: f64,
    vers: f64,
    debut_ms: f64,
}

/// Le passage d'un objet tenu d'un espace à l'autre : il part de l'échelle `de` (celle de l'espace
/// qu'il quitte, vue de l'écran) et rejoint celle de l'espace où il est, autour de son centre.
#[derive(Debug, Clone)]
struct Entree {
    ids: Vec<String>,
    de: f64,
    /// L'avancée de 0 à 1, sur le même amorti que les échelles.
    marche: EchelleAnimee,
    /// L'échelle montrée à la dernière image : une entrée interrompue repart de là.
    vue: f64,
}

impl EchelleAnimee {
    fn ecoule(&self, ms: f64) -> f64 {
        crate::animation::glissement::horloge_figee().unwrap_or(ms - self.debut_ms)
    }
    fn duree() -> f64 {
        glucose_core::anim::timing::MEMBRANE_TWEEN_MS as f64
    }
    fn valeur(&self, ms: f64) -> f64 {
        let t = glucose_core::anim::Curve::EaseOutCubic.at(self.ecoule(ms) / Self::duree());
        self.depart + (self.vers - self.depart) * t
    }
    fn finie(&self, ms: f64) -> bool {
        self.ecoule(ms) >= Self::duree()
    }
}

/// (tableau, membrane focalisée, version du document, échelles figées ?, le geste ouvert et ce qu'il a déjà écrit). La version
/// n'avance qu'à la fin d'un geste ; le document, lui, change à chaque pas (🐞 381).
type Cle = (String, Option<String>, u64, bool, Option<(u64, usize)>);

/// La carte des réductions telle que le rendu la tient, et l'état qui l'a produite.
#[derive(Debug, Default)]
pub struct ReduitesDuRendu {
    cle: Option<Cle>,
    carte: Option<CarteDesReductions>,
    /// Les sous-vues de l'image en cours, du dernier cadrage.
    pub sous_vues: Vec<SousVue>,
    /// L'échelle propre **vraie** de chaque minimisée, à la dernière carte : ce qui a changé depuis
    /// s'anime.
    k_vrai: HashMap<String, f64>,
    /// Les échelles qui s'animent encore.
    echelles: HashMap<String, EchelleAnimee>,
    /// **Ce qu'on tient entre deux espaces** (fiche 278, l'entrée animée) : l'objet prend la
    /// taille de son nouvel espace en 200 ms, sous la main.
    entree: Option<Entree>,
    /// Les rangs de ce que l'entrée dessine elle-même : ni le monde ni la minimisée ne le dessinent.
    rangs_entree: Vec<u32>,
    /// La réduction (décalage, échelle composée) que chacune montrait au départ de son animation.
    departs: HashMap<String, ((f64, f64), f64)>,
}

impl ReduitesDuRendu {
    /// La carte de l'état présent, recalculée seulement si le tableau, le focus ou le document
    /// ont changé — et à chaque image tant qu'une échelle s'anime (`ms` : l'heure, `None` hors de
    /// l'application : tout se pose d'un coup).
    pub fn regler(
        &mut self,
        (store, board): (&Store, Option<&glucose_core::types::Board>),
        focus: Option<&str>,
        ms: Option<f64>,
    ) {
        let tableau = board.map_or("", |b| b.id.as_str());
        let geste = store.journal.en_cours().map(|(n, e)| (n, e.len()));
        let a_jour = self.cle.as_ref().is_some_and(|(t, f, v, g, ouvert)| {
            t == tableau
                && f.as_deref() == focus
                && *v == store.version
                && *g == store.k_fige.is_some()
                && *ouvert == geste
        });
        let anime = ms.is_some_and(|ms| self.echelles.values().any(|e| !e.finie(ms)));
        if a_jour && !anime {
            return;
        }
        if !a_jour {
            let vraie =
                board.and_then(|b| carte_des_reductions_figee(b, focus, store.k_fige.as_ref()));
            self.annoncer_les_changements(store, vraie.as_ref(), ms, tableau);
            self.carte = vraie;
            self.cle = Some((
                tableau.to_string(),
                focus.map(str::to_string),
                store.version,
                store.k_fige.is_some(),
                geste,
            ));
        }
        // Tant qu'une échelle s'anime, la carte se refait avec sa valeur du moment.
        let Some(ms) = ms.filter(|_| !self.echelles.is_empty()) else {
            return;
        };
        let vues: HashMap<String, f64> = (self.echelles.iter())
            .filter(|(_, e)| !e.finie(ms))
            .map(|(id, e)| (id.clone(), e.valeur(ms)))
            .collect();
        if !vues.is_empty() {
            if let Some(b) = board {
                self.carte = carte_des_reductions_figee(b, focus, Some(&vues));
            }
        }
    }

    /// Compare les échelles de la nouvelle carte à celles d'avant : ce qui change **hors d'un geste
    /// en cours** s'anime depuis ce qu'on voyait ; en plein geste (une poignée tirée), l'échelle suit
    /// la main sans retard.
    fn annoncer_les_changements(
        &mut self,
        store: &Store,
        vraie: Option<&CarteDesReductions>,
        ms: Option<f64>,
        tableau: &str,
    ) {
        let neuves: HashMap<String, f64> = vraie
            .map(|c| {
                c.reductions
                    .iter()
                    .map(|r| (r.membrane.clone(), r.k))
                    .collect()
            })
            .unwrap_or_default();
        let en_geste = store.journal.en_cours().is_some();
        let anciennes = self.carte.take();
        let anciennes = anciennes.as_ref();
        let (autre_tableau, ms) = (self.cle.as_ref().is_none_or(|c| c.0 != tableau), ms);
        for (id, &k) in &neuves {
            let avant = self.k_vrai.get(id).copied();
            let change = avant.is_some_and(|a| (a - k).abs() > 1e-9);
            match (change, ms, en_geste || autre_tableau) {
                (true, Some(ms), false) => {
                    // Le départ ne change pas si l'animation est interrompue : ses textures sont
                    // déjà faites ; sinon, ce que la carte d'avant montrait.
                    if !self.echelles.contains_key(id) {
                        if let Some(r) =
                            anciennes.and_then(|c| c.reductions.iter().find(|r| &r.membrane == id))
                        {
                            self.departs.insert(id.clone(), (r.decalage, r.echelle));
                        }
                    }
                    let depart = self
                        .echelles
                        .get(id)
                        .map_or(avant.unwrap_or(k), |e| e.valeur(ms));
                    self.echelles.insert(
                        id.clone(),
                        EchelleAnimee {
                            depart,
                            vers: k,
                            debut_ms: ms,
                        },
                    );
                }
                (true, _, _) => {
                    self.echelles.remove(id);
                    self.departs.remove(id);
                }
                _ => {}
            }
        }
        if autre_tableau {
            self.echelles.clear();
            self.departs.clear();
        }
        self.k_vrai = neuves;
    }

    /// **Le réveil des échelles qui s'animent** : vrai tant qu'elles courent, et une fois de plus
    /// quand elles finissent (l'image où chaque échelle est la vraie), même si la peindre une première fois a duré plus que
    /// l'animation. Les finies s'oublient.
    pub fn demande_une_image(&mut self, ms: f64) -> bool {
        let entree_finie = self.entree.as_ref().is_some_and(|e| e.marche.finie(ms));
        if entree_finie {
            self.entree = None;
            self.rangs_entree.clear();
        }
        let court = (self.echelles.values().any(|e| !e.finie(ms))) || self.entree.is_some();
        let finies = entree_finie || self.echelles.values().any(|e| e.finie(ms));
        if finies {
            // La carte à jour de ce qui est fini : la prochaine image la refait.
            self.cle = None;
        }
        self.echelles.retain(|_, e| !e.finie(ms));
        let en_cours = &self.echelles;
        self.departs.retain(|id, _| en_cours.contains_key(id));
        court || finies
    }

    /// La réduction que cette membrane montrait au départ de son animation, **tant qu'elle
    /// s'anime** à l'heure `ms` : ses textures sont celles-là.
    fn depart_de(&self, id: &str, ms: Option<f64>) -> Option<((f64, f64), f64)> {
        let ms = ms?;
        self.echelles.get(id).filter(|e| !e.finie(ms))?;
        self.departs.get(id).copied()
    }

    /// **Un objet tenu change d'espace** : il glisse de l'échelle `de` à celle de son nouvel espace.
    /// Une entrée interrompue repart de ce qu'on voyait.
    pub fn lancer_l_entree(&mut self, ids: Vec<String>, de: f64, ms: f64) {
        let de = self.entree.as_ref().map_or(de, |e| e.vue);
        let marche = EchelleAnimee {
            depart: 0.0,
            vers: 1.0,
            debut_ms: ms,
        };
        self.entree = Some(Entree {
            ids,
            de,
            marche,
            vue: de,
        });
    }

    /// Un objet tenu est-il en train de prendre la taille de son nouvel espace ?
    #[cfg(test)]
    pub(crate) fn entree_en_cours(&self) -> bool {
        self.entree.is_some()
    }

    /// Retire de la vue du monde ce que l'entrée dessine elle-même.
    pub fn retirer_l_entree(&self, rangs: &mut Vec<u32>) {
        rangs.retain(|r| !self.rangs_entree.contains(r));
    }

    /// Oublie la carte : le prochain cadrage la refait. Un dépôt en plein glisser fond les pas d'avant en un seul : le geste peut
    /// avoir écrit autant qu'à la dernière image, et la clé ne le verrait pas.
    pub fn invalider(&mut self) {
        self.cle = None;
    }

    pub fn carte(&self) -> Option<&CarteDesReductions> {
        self.carte.as_ref()
    }

    /// La réduction qui porte ce nœud, s'il est dans une minimisée.
    pub fn de(&self, id: &str) -> Option<&Reduction> {
        self.carte.as_ref()?.de(id)
    }

    /// **Le point vrai que la main vise dans ce nœud** : sous `p` du monde dessiné, le point de son
    /// contenu, s'il est dans une minimisée — `p` lui-même sinon. La seule conversion des gestes qui
    /// le touchent (écrire, ses poignées) : ils raisonnent ensuite à sa place vraie.
    pub fn sous(&self, id: &str, p: (f64, f64)) -> (f64, f64) {
        self.de(id).map_or(p, |r| r.depuis_le_monde(p))
    }

    /// **Où se voit, dans le monde, la boîte `r` de ce nœud** : à l'échelle de sa minimisée, s'il
    /// est dans une — `r` elle-même sinon. L'inverse de [`Self::sous`].
    pub fn montree(
        &self,
        id: &str,
        r: glucose_core::geometry::Rect,
    ) -> glucose_core::geometry::Rect {
        boite_dessinee(self.carte(), id, r)
    }

    /// **Ce qu'on écrit, si c'est le monde qui le dessine** (🐞 341) : un texte d'une minimisée se
    /// montre par sa sous-vue, et le monde ne le redessine pas — sa lueur restait seule à sa place
    /// vraie, là où le texte ne se voit pas.
    pub fn saisie_du_monde<'e>(
        &self,
        saisie: Option<&'e crate::renderer::TextEditSession>,
    ) -> Option<&'e crate::renderer::TextEditSession> {
        saisie.filter(|s| self.de(&s.ann_id).is_none())
    }

    /// Retire de la vue de la scène ce qu'une minimisée porte.
    pub fn retirer_le_reduit(&self, rangs: &mut Vec<u32>) {
        if let Some(c) = &self.carte {
            rangs.retain(|&r| c.cadre_du_rang(r).is_none());
        }
    }
}

/// **La boîte dessinée d'un nœud — l'unique définition**, qui vit dans le noyau : le lasso et
/// cadrer la sélection la partagent avec le rendu (fiche 299).
pub use glucose_core::membrane_reduite::boite_dessinee;

/// **Le cadre du groupe, tel qu'on le voit** : l'emprise des boîtes dessinées de la sélection
/// (deux nœuds ou plus), `None` sinon. Sans nœud réduit, c'est le cadre du noyau, qui ne sait rien
/// du rendu ; avec un, le bureau le refait **par `boite_dessinee`** — un mélange englobe les
/// boîtes que l'œil voit. Le second rend si ce cadre s'attrape : seulement quand rien n'y est réduit
/// (ses poignées vivent à la place vraie, un coin dessiné qu'aucune souris n'atteindrait serait
/// un mensonge — loi L4).
pub fn emprise_du_groupe_dessinee(
    store: &Store,
    carte: Option<&CarteDesReductions>,
) -> Option<(glucose_core::geometry::Rect, bool)> {
    let board = store.active_board()?;
    // Le cas de presque tous les gestes — aucune minimisée, ou rien de réduit dans la sélection — ne
    // parcourt pas le tableau : le cadre du noyau, gardé d'une image à l'autre, répond.
    let touche = carte.is_some_and(|c| {
        !c.par_id.is_empty()
            && [
                &store.selected_image_ids,
                &store.selected_annotation_ids,
                &store.selected_folder_ids,
            ]
            .iter()
            .any(|choix| choix.iter().any(|id| c.par_id.contains_key(id.as_str())))
    });
    if !touche {
        return store
            .emprise_du_groupe(&board.id)
            .map(|cadre| (cadre, true));
    }
    let noeuds = store.boites_du_groupe(&board.id);
    let boites: Vec<_> = noeuds
        .iter()
        .map(|(id, r)| boite_dessinee(carte, id, *r))
        .collect();
    if boites.len() < 2 {
        return None;
    }
    glucose_core::smart_align::union_rect(&boites).map(|cadre| (cadre, false))
}

/// La passe d'une sous-vue : celle de la scène, avec sa vue et ses rangs.
pub fn passe_de<'a>(pass: ViewPass<'a>, sv: &'a SousVue) -> ViewPass<'a> {
    ViewPass {
        vp: sv.vp,
        visibles: &sv.rangs,
        // Ses `vues` sont celles de la scène (`..pass`) : un nœud poussé glisse aussi là-dedans.
        // Ses flèches lisent leurs bouts depuis son contenu.
        contournement: pass
            .contournement
            .map(|c| sv.cadre.map_or(c, |cadre| c.dans_le_cadre(cadre))),
        ..pass
    }
}

/// La vue de l'écran, composée d'une réduction : ce qu'elle porte en `p` se voit en
/// `decalage + echelle · p`, puis l'écran fait le reste.
fn composee(vp: &Viewport, decalage: (f64, f64), echelle: f64) -> Viewport {
    let (x, y) = vp.vers_l_ecran(decalage);
    Viewport {
        x,
        y,
        scale: vp.scale * echelle,
    }
}

impl super::Renderer {
    /// **Les sous-vues de cette image** : pour chaque minimisée, ce qu'elle porte dans la fenêtre
    /// `rect` (en coordonnées du monde), cherché dans l'index par sa vue défaite.
    pub(super) fn decouper_les_reduites(
        &mut self,
        store: &Store,
        vp: &Viewport,
        (rect, marge): ((f64, f64, f64, f64), f64),
    ) -> Vec<SousVue> {
        self.reduites.regler(
            (store, self.cible(store)),
            self.focus.membrane(),
            self.horloge_ms,
        );
        let Some(carte) = self.reduites.carte.take() else {
            return Vec::new();
        };
        let mut sous_vues = Vec::new();
        for (i, r) in carte.reductions.iter().enumerate() {
            // Son contenu tient dans sa boîte : la fenêtre n'en voit que ce qu'elle en croise —
            // rien, pour une minimisée hors de l'écran.
            let b = &r.boite;
            let vue = (rect.0.max(b.left - marge), rect.1.max(b.top - marge));
            let fin = (
                rect.2.min(b.right() + marge),
                rect.3.min(b.bottom() + marge),
            );
            if vue.0 >= fin.0 || vue.1 >= fin.1 {
                continue;
            }
            let (x0, y0) = r.depuis_le_monde(vue);
            let (x1, y1) = r.depuis_le_monde(fin);
            let mut rangs = self.visibles_du_present(store, (x0, y0, x1, y1), marge / r.echelle);
            self.focus.filtrer(&mut rangs);
            let porte = |&rg: &u32| carte.cadre_du_rang(rg);
            rangs.retain(|rg| porte(rg) == Some(i as u32));
            if !rangs.is_empty() {
                let repos = (self.reduites.depart_de(&r.membrane, self.horloge_ms))
                    .map(|(decalage, echelle)| composee(vp, decalage, echelle));
                sous_vues.push(SousVue {
                    repos,
                    vp: composee(vp, r.decalage, r.echelle),
                    rangs,
                    decalage: r.decalage,
                    echelle: r.echelle,
                    cadre: Some(i as u32),
                });
            }
        }
        self.ajouter_l_entree(store, vp, &carte, &mut sous_vues);
        self.reduites.carte = Some(carte);
        sous_vues
    }

    /// **La sous-vue de l'objet tenu qui change d'espace** : lui seul, à l'échelle du moment, son
    /// centre là où l'espace où il est le montre. Ses textures sont celles de son départ (REPOS-4) :
    /// la mise en page ne se refait qu'au dernier pas.
    fn ajouter_l_entree(
        &mut self,
        store: &Store,
        vp: &Viewport,
        carte: &CarteDesReductions,
        sous_vues: &mut Vec<SousVue>,
    ) {
        self.reduites.rangs_entree.clear();
        let (Some(ms), Some(board)) = (self.horloge_ms, self.cible(store)) else {
            return;
        };
        let Some(e) = self
            .reduites
            .entree
            .as_ref()
            .filter(|e| !e.marche.finie(ms))
        else {
            return;
        };
        let (de, t) = (e.de, e.marche.valeur(ms));
        let boites: Vec<glucose_core::geometry::Rect> = (e.ids.iter())
            .filter_map(|id| glucose_core::arrow::node_rect(board, id))
            .collect();
        let rangs: Vec<u32> = (e.ids.iter())
            .filter_map(|id| self.spatial_hash.rang_de(id))
            .collect();
        let reduction = e.ids.first().and_then(|id| carte.de(id)).cloned();
        let Some(union) =
            glucose_core::smart_align::union_rect(&boites).filter(|_| !rangs.is_empty())
        else {
            return;
        };
        let vers = reduction.as_ref().map_or(1.0, |r| r.echelle);
        let f = de + (vers - de) * t;
        let c = (
            union.left + union.width / 2.0,
            union.top + union.height / 2.0,
        );
        let vu = reduction.as_ref().map_or(c, |r| r.vers_le_monde(c));
        let en = |f: f64| (vu.0 - f * c.0, vu.1 - f * c.1);
        for sv in sous_vues.iter_mut() {
            sv.rangs.retain(|r| !rangs.contains(r));
        }
        sous_vues.retain(|sv| !sv.rangs.is_empty());
        let cadre = rangs.first().and_then(|&r| carte.cadre_du_rang(r));
        sous_vues.push(SousVue {
            vp: composee(vp, en(f), f),
            decalage: en(f),
            echelle: f,
            cadre,
            repos: Some(composee(vp, en(de), de)),
            rangs: rangs.clone(),
        });
        if let Some(e) = self.reduites.entree.as_mut() {
            e.vue = f;
        }
        self.reduites.rangs_entree = rangs;
    }
}

#[cfg(test)]
#[path = "reduites_tests.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "reduites_echelles_tests.rs"]
mod echelles_tests;
