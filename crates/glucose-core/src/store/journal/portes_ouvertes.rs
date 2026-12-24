//! **Un rideau ouvert ne perd pas sa porte** (PARTAGE-4) : la membrane où sa fiche est. Qui la retire sans avoir encore reçu
//! l'ouverture, ou ouvre un rideau dans une membrane qu'un autre vient de retirer, laisserait chez tous un tableau que rien
//! n'ouvre.
//!
//! La règle est à chaque lettre, au moment où elle s'applique : la membrane revient avec le rideau, la même chez tous et au même
//! numéro. Elle se lit dans le document et dans la lettre, jamais dans ce que chacun a de plus chez lui.

use super::partage::{EditionPartagee, GestePartage};
use super::{Edit, Slot};
use crate::store::noms_de_tableaux::ouvert_dit;
use crate::store::rideau_ouvert::fiches_de;
use crate::types::{Annotation, MembraneCurtain, Project};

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

/// **Ces portes reviennent**, pour chaque rideau ouvert qui est encore là et que plus rien n'ouvre.
pub(super) fn rendre(projet: &mut Project, portes: Vec<Porte>) -> Vec<Edit> {
    let mut edits = Vec::new();
    for (tableau, mut note) in portes {
        let miens: Vec<MembraneCurtain> = (sans_porte(projet, &note).into_iter())
            .filter(|c| ouverte(c))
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
    let perdue = |c: &&MembraneCurtain| {
        (c.board_id.as_deref()).is_some_and(|t| la(t) && !ouvert(t))
    };
    fiches_de(note).iter().filter(perdue).cloned().collect()
}

/// La membrane elle-même — ou, si celui qui l'avait retirée l'a déjà rendue, ces rideaux dans la sienne. Son tableau a pu partir
/// avec elle : le premier l'accueille.
pub(in crate::store) fn rendre_la_porte(
    projet: &mut Project,
    tableau: &str,
    note: Annotation,
    rideaux: Vec<MembraneCurtain>,
) -> Option<Edit> {
    let boards = &mut projet.boards;
    for b in boards.iter_mut() {
        let Some(i) = b.annotations.iter().position(|a| a.id() == note.id()) else {
            continue;
        };
        let avant = b.annotations[i].clone();
        let Annotation::Membrane { curtains, .. } = &mut b.annotations[i] else {
            return None;
        };
        curtains.extend(rideaux);
        return Some(Edit::Annotation {
            board: b.id.clone(),
            slot: Slot::changed(i, avant, b.annotations[i].clone()),
        });
    }
    let ou = boards.iter().position(|b| b.id == tableau).unwrap_or(0);
    let b = boards.get_mut(ou)?;
    b.annotations.push(note.clone());
    Some(Edit::Annotation {
        board: b.id.clone(),
        slot: Slot::inserted(b.annotations.len() - 1, note),
    })
}
