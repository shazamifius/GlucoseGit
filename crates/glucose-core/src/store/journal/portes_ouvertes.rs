//! **Un rideau ouvert ne perd pas sa porte** (PARTAGE-4) : la membrane où sa fiche est. Qui la retire sans avoir encore reçu
//! l'ouverture, ou ouvre un rideau dans une membrane qu'un autre vient de retirer, laisserait chez tous un tableau que rien
//! n'ouvre.
//!
//! La règle est à chaque lettre, au moment où elle s'applique : la membrane revient avec le rideau, la même chez tous et au même
//! numéro. Elle se lit dans le document et dans la lettre, jamais dans ce que chacun a de plus chez lui.
//!
//! **Sauf une porte qui était dans un rideau que la lettre retire** : ce qu'il contient part avec lui, qu'on l'ait su ou non.

use super::partage::{EditionPartagee, GestePartage};
use super::{Edit, Slot};
use crate::store::entree_du_rideau::poser;
use crate::store::noms_de_tableaux::ouvert_dit;
use crate::store::rideau_ouvert::fiches_de;
use crate::types::{Annotation, MembraneCurtain, Project};
use std::collections::HashSet;

/// Une membrane qui porte des rideaux, et le tableau où elle est.
pub(in crate::store) type Porte = (String, Annotation);

/// La fiche d'un rideau ouvert.
fn ouverte(c: &MembraneCurtain) -> bool {
    (c.board_id.as_deref()).is_some_and(|b| ouvert_dit(b) == Some(b))
}

/// **Les portes que ce geste peut fermer, ou n'arriver pas à poser** : aucune pour presque tous, qui ne retirent rien et n'ouvrent
/// aucun rideau.
pub(super) fn en_jeu(geste: &GestePartage, projet: &Project) -> Vec<Porte> {
    let porte = |a: &Annotation| fiches_de(a).iter().any(ouverte);
    let mut retire = false;
    let mut portes = Vec::new();
    for e in &geste.editions {
        match e {
            EditionPartagee::Telle(Edit::Annotation { board, slot }) => {
                retire |= slot.after.is_none();
                let posee = slot.after.as_deref().filter(|a| porte(a));
                portes.extend(posee.map(|a| (board.clone(), a.clone())));
            }
            EditionPartagee::Telle(Edit::Board { slot }) => retire |= slot.after.is_none(),
            _ => {}
        }
    }
    if retire && projet.boards.iter().any(|b| ouvert_dit(&b.id).is_some()) {
        let notes = (projet.boards.iter()).flat_map(|b| b.annotations.iter().map(|a| (&b.id, a)));
        let la = notes.filter(|(_, a)| porte(a));
        portes.extend(la.map(|(b, a)| (b.clone(), a.clone())));
    }
    portes
}

/// Les rideaux ouverts de ce document.
pub(super) fn ouverts(projet: &Project) -> HashSet<String> {
    (projet
        .boards
        .iter()
        .filter(|b| ouvert_dit(&b.id) == Some(&b.id)))
    .map(|b| b.id.clone())
    .collect()
}

/// **Un rideau qui part emporte ceux qui étaient ouverts dedans**, à quelque profondeur : leur porte était chez lui.
/// Sa fiche aussi, si la lettre la cherchait ailleurs : sa membrane a pu changer de tableau entre-temps.
/// `avant` : les rideaux ouverts d'avant la lettre.
pub(super) fn emporter(
    projet: &mut Project,
    portes: &[Porte],
    avant: &HashSet<String>,
) -> Vec<Edit> {
    let la = ouverts(projet);
    let mut partis: HashSet<&str> = (avant.difference(&la)).map(String::as_str).collect();
    if partis.is_empty() {
        return Vec::new();
    }
    loop {
        let combien = partis.len();
        for (tableau, note) in portes {
            let part = |t: &str| ouvert_dit(t).is_some_and(|r| partis.contains(r));
            if !part(tableau) {
                continue;
            }
            // Sa membrane a pu revenir ailleurs, avant que ce rideau-ci n'arrive : il y garde sa porte.
            let restent = projet.boards.iter().filter(|b| !part(&b.id));
            let encore: HashSet<&str> = (restent.flat_map(|b| &b.annotations))
                .flat_map(fiches_de)
                .filter_map(|c| c.board_id.as_deref())
                .collect();
            let dedans = fiches_de(note).iter().filter(|c| ouverte(c));
            let seuls = dedans.filter_map(|c| c.board_id.as_deref());
            partis.extend(seuls.filter(|r| !encore.contains(r)).collect::<Vec<_>>());
        }
        if partis.len() == combien {
            break;
        }
    }
    let mut edits = Vec::new();
    for i in (0..projet.boards.len()).rev() {
        if ouvert_dit(&projet.boards[i].id).is_some_and(|r| partis.contains(r)) {
            let slot = Slot::removed(i, projet.boards.remove(i));
            edits.push(Edit::Board { slot });
        }
    }
    let partie = |c: &MembraneCurtain| (c.board_id.as_deref()).is_some_and(|t| partis.contains(t));
    for b in &mut projet.boards {
        for (i, note) in b.annotations.iter_mut().enumerate() {
            if !fiches_de(note).iter().any(partie) {
                continue;
            }
            let avant = note.clone();
            if let Annotation::Membrane { curtains, .. } = note {
                curtains.retain(|c| !partie(c));
            }
            let slot = Slot::changed(i, avant, note.clone());
            let board = b.id.clone();
            edits.push(Edit::Annotation { board, slot });
        }
    }
    edits
}

/// **Ces portes reviennent**, pour chaque rideau ouvert qui est encore là et que plus rien n'ouvre.
pub(super) fn rendre(projet: &mut Project, portes: Vec<Porte>) -> Vec<Edit> {
    let mut edits = Vec::new();
    for (tableau, mut note) in portes {
        let miens: Vec<MembraneCurtain> = (sans_porte(projet, &note).into_iter())
            .filter(ouverte)
            .collect();
        let Annotation::Membrane { curtains, .. } = &mut note else {
            continue;
        };
        if !miens.is_empty() {
            curtains.clone_from(&miens);
            edits.extend(rendre_la_porte(projet, &tableau, note, miens));
        }
    }
    edits
}

/// Les fiches de cette membrane dont le rideau est là, et que rien n'ouvre.
pub(in crate::store) fn sans_porte(projet: &Project, note: &Annotation) -> Vec<MembraneCurtain> {
    let la = |t: &str| projet.boards.iter().any(|b| b.id == t);
    let ouvert = |t: &str| {
        let notes = projet.boards.iter().flat_map(|b| &b.annotations);
        (notes.flat_map(fiches_de)).any(|c| c.board_id.as_deref() == Some(t))
    };
    let perdue =
        |c: &&MembraneCurtain| (c.board_id.as_deref()).is_some_and(|t| la(t) && !ouvert(t));
    fiches_de(note).iter().filter(perdue).cloned().collect()
}

/// La membrane elle-même — ou, si celui qui l'avait retirée l'a déjà rendue, ces rideaux dans la sienne. Son tableau a pu partir
/// avec elle : le premier onglet l'accueille, jamais un rideau (🐞 314).
pub(in crate::store) fn rendre_la_porte(
    projet: &mut Project,
    tableau: &str,
    note: Annotation,
    rideaux: Vec<MembraneCurtain>,
) -> Vec<Edit> {
    for b in &mut projet.boards {
        let Some(i) = b.annotations.iter().position(|a| a.id() == note.id()) else {
            continue;
        };
        let avant = b.annotations[i].clone();
        let Annotation::Membrane { curtains, .. } = &mut b.annotations[i] else {
            return Vec::new();
        };
        curtains.extend(rideaux);
        return vec![Edit::Annotation {
            board: b.id.clone(),
            slot: Slot::changed(i, avant, b.annotations[i].clone()),
        }];
    }
    poser(projet, Some(tableau), note)
}
