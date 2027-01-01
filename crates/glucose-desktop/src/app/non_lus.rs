//! **Ce qu'il n'a pas encore lu** (LU-1, fiche 690) : un point bleu dans la marge de chaque nœud qu'un autre a posé et
//! qu'il n'a pas eu sous les yeux, et, sous la barre, « 2 réponses » — celles qu'on a faites à ses textes. Un clic y mène.
//!
//! # Ce qui attend
//!
//! * **Un texte ou une photo posé par un autre** : une IA, quelqu'un d'autre. Le récrire ensuite ne le rend pas neuf : un
//!   nœud de service récrit cent fois par jour aurait toujours son point.
//! * **Une réponse à un de ses textes**, posée ou récrite : la flèche porte le mot du geste « Répondre »
//!   ([`REPONSE`]). C'est elle qu'on compte. Le nombre des nœuds posés par des IA ne lui dirait rien : 374 en un jour.
//! * Ce qu'il a lui-même écrit depuis n'attend plus : il l'a lu pour l'écrire.
//!
//! Qui a écrit quoi, et quand, se lit dans les mains du document ([`glucose_core::store::journal::Provenances`]) : rien n'est relu de l'histoire.
//!
//! # Lu, c'est quand il l'a eu sous les yeux
//!
//! Le haut du nœud était à l'écran, assez grand pour se lire ([`TAILLE_LUE`]), la vue immobile depuis [`LE_TEMPS_DE_LIRE`],
//! **et sa main fait alors quelque chose**. Glucose resté ouvert pendant qu'il dort ne marque rien.
//!
//! # Cela ne sort pas de l'appareil
//!
//! Voir [`crate::persist::recents::lus`]. Ni l'image qu'une IA demande, ni un export ne montrent ces points : ils ne se
//! posent que sur l'image de cette fenêtre.
//!
//! **Deux appareils à lui** : chacun a ses points. Un texte qu'il a écrit au téléphone n'est pas neuf au PC si les deux
//! appareils portent le même nom dans « Collaborer », ou s'il a dit « C'est moi » (`app/c_est_moi.rs`).

use crate::app::GlucoseApp;
use crate::params::{MarqueDAcces, Pointer};
use crate::persist::recents::lus::Lu;
use crate::renderer::acces;
use crate::theme::CIBLE_DU_DOIGT;
use crate::ui::{breadcrumb, rail};
use glucose_core::persist::histoire::Auteur;
use glucose_core::store::journal::{Provenance, HUMAIN};
use glucose_core::store::mettre_en_ordre::REPONSE;
use glucose_core::store::Store;
use glucose_core::types::{Board, Viewport};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// **La vue s'est arrêtée** : un nombre de ressenti (valeur essayée : une demi-seconde, sur personne encore). Plus court,
/// un coup de molette lirait ce qu'il traverse.
const LE_TEMPS_DE_LIRE: Duration = Duration::from_millis(500);
/// **Assez grand pour se lire** : la moitié de la taille réelle, des lettres de 7 pixels. Un nombre de ressenti (valeur
/// essayée : celle-ci, sur personne encore).
const TAILLE_LUE: f64 = 0.5;
/// Le rayon d'un point, et son écart au bord du nœud, à la taille réelle. Il rétrécit avec le nœud, et ne grandit pas.
const RAYON: f64 = 4.0;
const ECART: f64 = 12.0;
/// Ce que son point ajoute à la largeur de la pastille, en points.
const POINT_DE_LA_PASTILLE: f32 = 16.0;
/// Un point plus petit que cela à l'écran ne se dessine pas : de loin, la pastille parle seule.
const TROP_PETIT: f64 = 1.0;

/// Un nœud qui attend d'être lu.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NonLu {
    pub tableau: String,
    pub id: String,
    /// La date de ce qu'il y a à lire, celle de l'histoire du document.
    pub date: i64,
    /// Il répond à un de ses textes.
    pub reponse: bool,
    /// Depuis quand il attend ici : arrivé sous une vue immobile, il n'est pas lu dans la même seconde.
    depuis: Instant,
}

#[cfg(test)]
impl NonLu {
    /// Une réponse à ce nœud, venue à l'instant.
    pub(crate) fn une_reponse(id: &str) -> Self {
        Self {
            tableau: String::new(),
            id: id.to_string(),
            date: 1,
            reponse: true,
            depuis: Instant::now(),
        }
    }
}

/// **Ce que cette fenêtre sait de ce qui est lu** dans le document ouvert.
#[derive(Default)]
pub(crate) struct NonLus {
    /// Le document (son identité dans ce lancement, son fichier) que ceci décrit.
    document: Option<(String, PathBuf)>,
    lu: Lu,
    pub(crate) attendent: Vec<NonLu>,
    /// Combien de gestes l'histoire portait quand `attendent` s'est fait : un de plus, et les mains ont pu changer.
    gestes: Option<usize>,
    a_garder: bool,
    /// La vue montrée, et depuis quand elle ne bouge plus.
    vue: Option<(String, Viewport, Instant)>,
    /// La réponse où la pastille l'a mené.
    menee: Option<(String, String)>,
}

impl NonLus {
    /// Ce qu'on sait des mains a changé : tout se recompte au prochain tour.
    pub(crate) fn a_refaire(&mut self) {
        self.gestes = None;
    }

    pub(crate) fn reponses(&self) -> usize {
        self.attendent.iter().filter(|n| n.reponse).count()
    }
}

/// Ce que la pastille dit ; rien quand rien ne répond.
pub(crate) fn mots(reponses: usize) -> Option<String> {
    match reponses {
        0 => None,
        1 => Some("1 réponse".to_string()),
        n => Some(format!("{n} réponses")),
    }
}

/// Cette main est-elle la sienne, sur un autre de ses appareils ([`GlucoseApp::est_moi`]) ?
type Moi<'a> = &'a dyn Fn(&Auteur) -> bool;

/// **La date de la dernière écriture d'un autre** ; `None` si c'est lui qui a écrit en dernier.
fn derniere_d_un_autre(p: &Provenance, moi: Moi<'_>) -> Option<i64> {
    (p.autres.iter())
        .filter(|(a, _)| !moi(a))
        .map(|(_, quand)| *quand)
        .max()
        .filter(|quand| *quand >= p.le)
}

/// Ce nœud porte-t-il des mots à lui ?
fn de_ma_main(p: &Provenance, moi: Moi<'_>) -> bool {
    p.par.iter().any(|m| m == HUMAIN) || p.autres.iter().any(|(a, _)| moi(a))
}

/// **Les réponses à ses textes** sur ce tableau, parmi les `venus` : une flèche « réponse » joint un texte à lui et un nœud
/// né après. Le sens de la flèche ne compte pas : qui répond la trace dans l'un ou l'autre.
fn reponses<'a>(
    board: &'a Board,
    mains: &HashMap<String, Provenance>,
    venus: &HashSet<&str>,
    moi: Moi<'_>,
) -> HashSet<&'a str> {
    let ne = |id: &str| mains.get(id).and_then(|p| p.ne).unwrap_or(i64::MIN);
    let repond = |de: &str, a: &str| {
        venus.contains(de) && mains.get(a).is_some_and(|p| de_ma_main(p, moi)) && ne(de) > ne(a)
    };
    let mut trouvees = HashSet::new();
    for (s, t, _) in board.fleches_dites().filter(|f| f.2.trim() == REPONSE) {
        trouvees.extend(
            [(s, t), (t, s)]
                .iter()
                .filter(|(d, a)| repond(d, a))
                .map(|(d, _)| *d),
        );
    }
    trouvees
}

/// **Tout ce qui attend d'être lu**, le plus ancien d'abord. `maintenant` date ce qui vient d'arriver.
fn ce_qui_attend(store: &Store, lu: &Lu, moi: Moi<'_>, maintenant: Instant) -> Vec<NonLu> {
    let mut attendent = Vec::new();
    for (tableau, mains) in store.journal.provenances.iter() {
        let recents: HashMap<&str, i64> = (mains.iter())
            .filter(|(_, p)| p.retire.is_none())
            .filter_map(|(id, p)| Some((id.as_str(), derniere_d_un_autre(p, moi)?)))
            .filter(|(_, date)| *date > lu.jusqu_a)
            .collect();
        let Some(board) = store.board(tableau).filter(|_| !recents.is_empty()) else {
            continue;
        };
        let venus: HashSet<&str> = recents.keys().copied().collect();
        let repondent = reponses(board, mains, &venus, moi);
        for id in board.ce_qui_se_lit() {
            let (Some(derniere), Some(p)) = (recents.get(id), mains.get(id)) else {
                continue;
            };
            let reponse = repondent.contains(id);
            // Posé par lui, puis récrit par un autre : ce n'est pas un nœud neuf. Une réponse se relit quand on la récrit.
            let date = match (reponse, de_ma_main(p, moi)) {
                (true, _) => Some(*derniere),
                (false, true) => None,
                (false, false) => p.ne,
            };
            let Some(date) = date.filter(|d| !lu.porte(tableau, id, *d)) else {
                continue;
            };
            attendent.push(NonLu {
                tableau: tableau.clone(),
                id: id.to_string(),
                date,
                reponse,
                depuis: maintenant,
            });
        }
    }
    attendent.sort_by(|a, b| (a.date, &a.id).cmp(&(b.date, &b.id)));
    attendent
}

/// La date de la dernière écriture de ce document : au premier lancement, tout ce qu'il porte est lu.
fn tout_est_lu(store: &Store) -> Lu {
    let dates = (store.journal.provenances.values()).flat_map(|m| m.values().map(|p| p.le));
    Lu::jusqu_a(dates.max().unwrap_or(0))
}

/// Un nœud qui attend, là où l'image le montre : son point (centre, rayon), et s'il est lisible à cette vue.
struct Place {
    rang: usize,
    point: (f32, f32, f32),
    lisible: bool,
}

impl GlucoseApp {
    /// **À chaque tour de la boucle**, avant ce que les autres apportent : suit le document ouvert, ce qui vient d'y être
    /// écrit, et la vue. Au repos, il ne compare que deux noms et une vue.
    pub(crate) fn suivre_les_non_lus(&mut self) {
        self.suivre_le_document_lu();
        self.suivre_la_vue_lue();
        let lus = &mut self.non_lus;
        if std::mem::take(&mut lus.a_garder) {
            if let Some((_, fichier)) = &lus.document {
                // Ce qui ne s'écrit pas se relira : au pire, un point de trop au prochain lancement.
                let _ = self.disque.recents.lus.garder(fichier, &lus.lu);
            }
        }
    }

    fn suivre_le_document_lu(&mut self) {
        let identite = &self.store.identite;
        let ecriture = self.disque.ecriture.as_ref();
        let lus = &mut self.non_lus;
        let Some((fichier, gestes)) = ecriture.map(|e| (&e.chemin, e.gestes_ecrits())) else {
            if lus.document.is_some() {
                *lus = NonLus::default();
            }
            return;
        };
        match &lus.document {
            Some((i, f)) if i == identite && f == fichier => {}
            // Le même document sous un autre nom : ce qu'il en a lu le suit.
            Some((i, _)) if i == identite => {
                lus.document = Some((identite.clone(), fichier.clone()));
                lus.a_garder = true;
            }
            _ => {
                let connu = self.disque.recents.lus.lire(fichier);
                *lus = NonLus {
                    document: Some((identite.clone(), fichier.clone())),
                    a_garder: connu.is_none(),
                    lu: connu.unwrap_or_else(|| tout_est_lu(&self.store)),
                    ..NonLus::default()
                };
            }
        }
        if self.non_lus.gestes != Some(gestes) {
            self.non_lus.gestes = Some(gestes);
            self.refaire_les_non_lus();
        }
    }

    fn refaire_les_non_lus(&mut self) {
        let lus = &self.non_lus;
        let moi = |a: &Auteur| self.est_moi(a);
        let mut attendent = ce_qui_attend(&self.store, &lus.lu, &moi, Instant::now());
        for n in &mut attendent {
            let deja = (lus.attendent.iter())
                .find(|d| d.id == n.id && d.tableau == n.tableau && d.date == n.date);
            n.depuis = deja.map_or(n.depuis, |d| d.depuis);
        }
        if attendent != lus.attendent {
            self.non_lus.attendent = attendent;
            self.sonder();
        }
    }

    fn suivre_la_vue_lue(&mut self) {
        let (tableau, vue) = (self.store.active_board_id(), self.store.viewport());
        let lus = &mut self.non_lus;
        let la_meme = |(t, v, _): &(String, Viewport, Instant)| t == tableau && *v == vue;
        if !lus.vue.as_ref().is_some_and(la_meme) {
            lus.vue = Some((tableau.to_string(), vue, Instant::now()));
        }
    }

    /// **Ce qui attend sur le tableau qu'on regarde**, à sa place à l'écran. Rien quand le document ne se voit pas tel qu'il
    /// est : le passé, une période de la frise, l'interface cachée.
    fn non_lus_places(&self) -> Vec<Place> {
        let attendent = &self.non_lus.attendent;
        let cache = self.ui.sans_interface()
            || self.disque.voyage.is_some()
            || self.store.temporal_filter.is_some();
        let Some(board) = (self.store.active_board()).filter(|_| !attendent.is_empty() && !cache)
        else {
            return Vec::new();
        };
        let ecran = self.ui.ecran_visible(self.taille_de_la_fenetre());
        let (vp, densite) = (self.store.viewport(), self.densite());
        let haut = f64::from(self.ui.header_height());
        let place = |(rang, n): (usize, &NonLu)| {
            let vraie =
                glucose_core::arrow::node_rect_indexe(board, &self.renderer.spatial_hash, &n.id)?;
            // Dans une minimisée, là où l'œil le voit, et à sa taille réduite.
            let boite = self.renderer.reduites.montree(&n.id, vraie);
            let reduit = if vraie.width > 0.0 {
                boite.width / vraie.width
            } else {
                1.0
            };
            let taille = self.zoom_logique() * reduit;
            let k = taille.min(1.0) * densite;
            let (x, y) = vp.vers_l_ecran((boite.left, boite.top));
            let (droite, y) = (x + boite.width * vp.scale, y + ECART * k);
            let dedans =
                droite > 0.0 && x < f64::from(ecran.w) && y >= haut && y < f64::from(ecran.h);
            // Un texte aussi large que le téléphone n'y a plus de marge : son point reste au bord.
            let x = (x - ECART * k).max(RAYON * k);
            dedans.then_some(Place {
                rang,
                point: (x as f32, y as f32, (RAYON * k) as f32),
                lisible: taille >= TAILLE_LUE,
            })
        };
        (attendent.iter().enumerate())
            .filter(|(_, n)| n.tableau == board.id)
            .filter_map(place)
            .collect()
    }

    /// **Sa main vient de faire quelque chose** : ce qu'il avait sous les yeux est lu. Avant le geste : c'est la vue d'avant
    /// qu'il regardait.
    pub(crate) fn la_main_a_lu(&mut self) {
        let lus = &self.non_lus;
        let arretee = (lus.vue.as_ref()).is_some_and(|(tableau, vue, depuis)| {
            depuis.elapsed() >= LE_TEMPS_DE_LIRE
                && tableau == self.store.active_board_id()
                && *vue == self.store.viewport()
        });
        // Une question voile le canevas : ce qui est derrière ne se lit pas.
        if lus.attendent.is_empty() || !arretee || self.ui.question.is_some() {
            return;
        }
        let vus: Vec<usize> = (self.non_lus_places().iter())
            .filter(|p| p.lisible && lus.attendent[p.rang].depuis.elapsed() >= LE_TEMPS_DE_LIRE)
            .map(|p| p.rang)
            .collect();
        self.marquer_lus(&vus);
    }

    fn marquer_lus(&mut self, rangs: &[usize]) {
        if rangs.is_empty() {
            return;
        }
        let lus = &mut self.non_lus;
        for &r in rangs {
            let n = &lus.attendent[r];
            lus.lu.noter(&n.tableau, &n.id, n.date);
        }
        let mut rang = 0..;
        (lus.attendent).retain(|_| !rang.next().is_some_and(|r| rangs.contains(&r)));
        lus.lu.resserrer(lus.attendent.first().map(|n| n.date));
        lus.a_garder = true;
        self.sonder();
    }

    /// **Les points de cette image** : un par nœud qui attend, et celui de la pastille.
    pub(crate) fn points_des_non_lus(&self) -> Vec<(f32, f32, f32)> {
        let s = self.ui.scale();
        let de_la_pastille = self.pastille_des_reponses().map(|m| {
            let (x, y, l, h) = m.place;
            (
                x + l - POINT_DE_LA_PASTILLE / 2.0 * s,
                y + h / 2.0,
                RAYON as f32 * s,
            )
        });
        (self.non_lus_places().into_iter())
            .map(|p| p.point)
            .filter(|(_, _, rayon)| f64::from(*rayon) >= TROP_PETIT)
            .chain(de_la_pastille)
            .collect()
    }

    /// **La pastille « 2 réponses »**, sous la barre et le chemin des dossiers, à gauche : la plaque d'une marque d'IA
    /// ([`acces`]), un point bleu au bout.
    pub(crate) fn pastille_des_reponses(&self) -> Option<MarqueDAcces> {
        // Dans l'interface neuve, la bande la porte, à côté du nom ([`crate::ui::neuve::coins`]).
        if self.ui.sans_interface() || self.disque.voyage.is_some() || self.ui.neuve.is_some() {
            return None;
        }
        let texte = mots(self.non_lus.reponses())?;
        let s = self.ui.scale();
        let chemin = match self.store.folder_path().len() > 1 {
            true => breadcrumb::HEIGHT,
            false => 0.0,
        };
        // Au téléphone, la languette de la barre est là : dessous, on ne lisait plus combien (728).
        let gauche = rail::bord_pris(&self.ui) + breadcrumb::MARGIN * s;
        let haut = self.ui.header_height() + (chemin + breadcrumb::MARGIN) * s;
        let largeur = acces::largeur(&self.renderer.typography, &texte, s);
        let place = (
            gauche,
            haut.round(),
            largeur + POINT_DE_LA_PASTILLE * s,
            acces::HAUTEUR * s,
        );
        Some(MarqueDAcces { place, texte })
    }

    /// Un clic sur la pastille ; rend s'il l'a pris.
    pub(crate) fn cliquer_les_reponses(&mut self, p: Pointer) -> bool {
        let dedans = self.pastille_des_reponses().is_some_and(|m| {
            // La plaque est fine ; le doigt en prend une cible entière autour d'elle.
            let (x, y, l, h) = m.place;
            let autour = ((CIBLE_DU_DOIGT * self.ui.scale() - h) / 2.0).max(0.0);
            p.x >= x - autour && p.x < x + l + autour && p.y >= y - autour && p.y < y + h + autour
        });
        dedans && self.aller_a_la_reponse_suivante()
    }

    /// **La plus ancienne réponse qui attend** : la vue y vole, sur son tableau. Demander la suivante, c'est avoir lu
    /// celle-ci, même si elle est trop longue pour tenir à l'écran à une taille lisible.
    pub(crate) fn aller_a_la_reponse_suivante(&mut self) -> bool {
        let lus = &self.non_lus;
        let menee = lus.menee.as_ref().and_then(|(tableau, id)| {
            (lus.attendent.iter()).position(|n| n.tableau == *tableau && n.id == *id)
        });
        if let Some(rang) = menee {
            self.marquer_lus(&[rang]);
        }
        let lus = &mut self.non_lus;
        let suivante = lus.attendent.iter().find(|n| n.reponse);
        let suivante = suivante.map(|n| (n.tableau.clone(), n.id.clone()));
        lus.menee = suivante.clone();
        let Some((tableau, id)) = suivante else {
            return true;
        };
        if self.store.active_board_id() == tableau || self.regarder_le_tableau(&tableau) {
            self.voler_vers_le_noeud(&id);
        }
        self.sonder();
        true
    }
}

#[cfg(test)]
mod tests;
