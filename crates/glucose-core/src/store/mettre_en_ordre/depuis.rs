//! **Ce que mes gestes disent d'un nœud, depuis un rangement** (REVENIR-2, fiches 595 et 596) : qui l'a posé là, et quel cadre
//! une main a agrandi. La pile garde ce qu'un geste a changé, pas la main qui l'a fait.

use super::sortis::{que_des_places, une_place};
use crate::geometry::RIEN;
use crate::store::journal::partage::{EditionPartagee, GestePartage};
use crate::store::journal::{Edit, Slot, Suivi, Transaction};
use crate::store::Store;
use crate::types::{Annotation, Project};
use std::collections::{HashMap, HashSet};

/// De combien un cadre s'est agrandi : à gauche, en haut, à droite, en bas.
pub(super) type Marges = [f64; 4];

impl Store {
    /// **Parmi ces nœuds, qui ne sont plus où le rangement les a mis, ceux qu'on a posés là.** Les autres ont été poussés. Dans
    /// un canevas partagé, ma pile ne dit rien de ce qu'un autre a fait : ce qu'elle n'explique pas, il l'a posé.
    pub(super) fn poses_expres(&self, rang: u64, deplaces: Vec<String>) -> HashSet<String> {
        let depuis = self.rang_d_annulation().saturating_sub(rang) as usize;
        let expres = |id: &String| match self.mes_gestes_partages(depuis) {
            Some(gestes) => expres_par_le_nom(&gestes, id),
            None => expres_par_le_rang(self.journal.derniers(depuis), &self.project, id),
        };
        deplaces.into_iter().filter(expres).collect()
    }
    /// **Les cadres qu'on a agrandis exprès** (fiche 596), parmi ces membranes et ce qu'elles portent : le geste a changé le
    /// cadre sans rien changer dedans. Un cadre qui a grandi pour ce qu'on y posait, ou y écrivait, n'y est pas.
    pub(super) fn cadres_agrandis(
        &self,
        rang: u64,
        membranes: Vec<(String, HashSet<String>)>,
    ) -> HashMap<String, Marges> {
        let depuis = self.rang_d_annulation().saturating_sub(rang) as usize;
        let agrandi = |(m, porte): (String, HashSet<String>)| {
            let marges = match self.mes_gestes_partages(depuis) {
                Some(gestes) => agrandi_par_le_nom(&gestes, &m, porte),
                None => {
                    agrandi_par_le_rang(self.journal.derniers(depuis), &self.project, &m, porte)
                }
            };
            let marges = marges.map(|c| c.max(0.0));
            marges.iter().any(|c| *c > RIEN).then_some((m, marges))
        };
        membranes.into_iter().filter_map(agrandi).collect()
    }
}

/// Ce que `gestes` a fait de ce nœud, du dernier au premier, dit s'il l'a touché et s'il l'a posé là : posé, ou jamais vu.
fn juger(gestes: impl Iterator<Item = (bool, bool)>) -> bool {
    let (touche, pose) = gestes.fold((false, false), |(t, p), (touche, pose)| {
        (t || touche, p || (touche && pose))
    });
    pose || !touche
}

fn expres_par_le_rang(gestes: &[Transaction], projet: &Project, id: &str) -> bool {
    let mut suivi = Suivi::de(projet, id);
    juger(gestes.iter().rev().map(|t| {
        let pose = que_des_places(t) || t.edits.iter().any(|e| le_pose(e, id));
        (suivi.remonter(t), pose)
    }))
}

fn expres_par_le_nom(gestes: &[&GestePartage], id: &str) -> bool {
    juger(gestes.iter().map(|g| {
        let que_des_places = g.editions.iter().all(|e| match e {
            EditionPartagee::Telle(e) => une_place(e),
            EditionPartagee::Deplacement(_) => true,
        });
        let le_pose = g.editions.iter().any(|e| match e {
            EditionPartagee::Telle(e) => le_pose(e, id),
            EditionPartagee::Deplacement(_) => false,
        });
        (le_touche(g, id), que_des_places || le_pose)
    }))
}

/// Ce geste partagé change-t-il ce nœud, ou l'emporte-t-il ?
fn le_touche(g: &GestePartage, id: &str) -> bool {
    g.editions.iter().any(|e| match e {
        EditionPartagee::Telle(e) => le_nomme(e, id),
        EditionPartagee::Deplacement(d) => {
            let mut emportes = d.images.iter().chain(&d.annotations).chain(&d.folders);
            emportes.any(|n| n == id)
        }
    })
}

fn le_nomme(e: &Edit, id: &str) -> bool {
    fn dit<T>(slot: &Slot<T>, est_lui: impl Fn(&T) -> bool) -> bool {
        (slot.before.iter().chain(&slot.after)).any(|x| est_lui(x))
    }
    match e {
        Edit::Annotation { slot, .. } => dit(slot, |a| a.id() == id),
        Edit::Image { slot, .. } => dit(slot, |i| i.id == id),
        Edit::Folder { slot, .. } => dit(slot, |f| f.id == id),
        _ => false,
    }
}

/// Cette édition lui écrit elle-même une place neuve : une IA qui récrit un texte en disant où. Une poussée le translate, et une
/// membrane change de coin en grandissant.
fn le_pose(e: &Edit, id: &str) -> bool {
    let coins = match e {
        Edit::Annotation { slot, .. } if le_nomme(e, id) => {
            let coin = |a: &Annotation| match a {
                Annotation::Membrane { .. } => None,
                _ => Some((a.bounds().left, a.bounds().top)),
            };
            [&slot.before, &slot.after].map(|a| a.as_deref().and_then(coin))
        }
        Edit::Image { slot, .. } if le_nomme(e, id) => {
            [&slot.before, &slot.after].map(|i| i.as_deref().map(|i| (i.x, i.y)))
        }
        _ => return false,
    };
    matches!(coins, [Some(avant), Some(apres)] if avant != apres)
}

fn ajouter(a: Marges, b: Marges) -> Marges {
    std::array::from_fn(|k| a[k] + b[k])
}

/// Ce que cette édition ajoute à chaque côté du cadre `m`.
fn agrandit(e: &Edit, m: &str) -> Marges {
    let cadre = |a: &Annotation| match a {
        Annotation::Membrane { .. } if a.id() == m => Some(a.bounds()),
        _ => None,
    };
    let Edit::Annotation { slot, .. } = e else {
        return Marges::default();
    };
    let [avant, apres] = [&slot.before, &slot.after].map(|a| a.as_deref().and_then(cadre));
    match (avant, apres) {
        (Some(a), Some(b)) => [
            a.left - b.left,
            a.top - b.top,
            b.right() - a.right(),
            b.bottom() - a.bottom(),
        ],
        _ => Marges::default(),
    }
}

/// Ce que cette édition nomme dans la membrane `m`, avant ou après elle.
fn nomme_dedans(e: &Edit, m: &str) -> Vec<String> {
    match e {
        Edit::Annotation { slot, .. } => (slot.before.iter().chain(&slot.after))
            .filter(|a| a.membrane_id() == Some(m))
            .map(|a| a.id().to_string())
            .collect(),
        Edit::Image { slot, .. } => (slot.before.iter().chain(&slot.after))
            .filter(|i| i.membrane_id.as_deref() == Some(m))
            .map(|i| i.id.clone())
            .collect(),
        _ => Vec::new(),
    }
}

/// `porte` : ce qu'elle porte aujourd'hui. Ce qui en est sorti depuis compte aussi, et les gestes le nomment.
fn agrandi_par_le_rang(
    gestes: &[Transaction],
    projet: &Project,
    m: &str,
    mut porte: HashSet<String>,
) -> Marges {
    porte.extend((gestes.iter().flat_map(|t| &t.edits)).flat_map(|e| nomme_dedans(e, m)));
    let mut suivis: Vec<Suivi> = porte.iter().map(|id| Suivi::de(projet, id)).collect();
    gestes.iter().rev().fold(Marges::default(), |somme, t| {
        // Tous, sans s'arrêter au premier : chacun remonte d'un geste.
        let touches = suivis
            .iter_mut()
            .filter_map(|s| s.remonter(t).then_some(()));
        match touches.count() {
            0 => t.edits.iter().map(|e| agrandit(e, m)).fold(somme, ajouter),
            _ => somme,
        }
    })
}

fn agrandi_par_le_nom(gestes: &[&GestePartage], m: &str, mut porte: HashSet<String>) -> Marges {
    let telles = |g: &GestePartage| -> Vec<Edit> {
        let telle = |e: &EditionPartagee| match e {
            EditionPartagee::Telle(e) => Some(e.clone()),
            EditionPartagee::Deplacement(_) => None,
        };
        g.editions.iter().filter_map(telle).collect()
    };
    for g in gestes {
        porte.extend(telles(g).iter().flat_map(|e| nomme_dedans(e, m)));
    }
    let intact = |g: &&GestePartage| !porte.iter().any(|id| le_touche(g, id));
    (gestes.iter().copied().filter(intact))
        .flat_map(telles)
        // Cette pile garde de quoi défaire : ce qu'elle rétrécirait a grandi.
        .map(|e| agrandit(&e, m).map(|c| -c))
        .fold(Marges::default(), ajouter)
}
