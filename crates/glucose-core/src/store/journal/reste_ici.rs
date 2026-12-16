//! **PARTAGE-3 — un rideau personnel reste ici** (🐞 137, fiche 374).
//!
//! Un rideau naît personnel (`CurtainVisibility::Private`) : son tableau est un carnet. Dans un
//! canevas partagé, il partait pourtant chez tous ceux de la salle, comme le reste — le réglage
//! « privé » s'enregistrait sans rien changer. Décidé par le chef (bug-137, option 1) : **le contenu
//! d'un rideau personnel ne quitte plus l'appareil où il est né.**
//!
//! # Ce qui reste, ce qui part
//!
//! * **Reste** : le tableau d'un rideau personnel, et les tableaux qu'on ouvre depuis lui (ses
//!   dossiers, de proche en proche) — leur création, leur contenu, chaque geste qui s'y fait, leur
//!   place dans l'ordre des tableaux.
//! * **Part** : la fiche du rideau, dans sa membrane (son propriétaire, sa couleur, le nom de son
//!   tableau) — un champ de la membrane comme un autre. Ceux de la salle ne la montrent pas (elle
//!   n'est pas à eux, `can_see`), et le tableau qu'elle nomme n'existe pas chez eux.
//!
//! Garder la fiche dans le document commun est ce qui rend la règle simple : rien de ce qui arrive
//! ne vise un tableau d'ici (les autres ne l'ont pas), il n'y a donc rien à protéger à la réception,
//! ni au rebasage, ni au retour (REVENIR) — **un seul filtre, à la porte** : la lettre qui part
//! ([`pour_la_salle`]) et la base d'un canevas qu'on partage ([`projet_pour_la_salle`]).
//!
//! Un rideau personnel d'un autre, parti chez nous avant cette règle, reste ici de même : on ne le
//! renvoie jamais. Le retirer de chez les autres est l'affaire de son propriétaire
//! ([`crate::store::Store::rapatrier_mes_rideaux`]).

use super::partage::{EditionPartagee, GestePartage};
use super::{Edit, Slot};
use crate::types::{Annotation, CurtainVisibility, MembraneCurtain, Project};
use std::collections::HashSet;

/// **Les tableaux qui restent ici** : ceux des rideaux personnels de ce document — de `a_moi`
/// seulement, s'il est dit —, et ceux qu'on ouvre depuis eux, de proche en proche.
pub fn tableaux_d_ici(projet: &Project, a_moi: Option<&str>) -> HashSet<String> {
    let notes = projet.boards.iter().flat_map(|b| &b.annotations);
    let mut ici = (rideaux_personnels(notes, a_moi))
        .filter_map(|c| c.board_id.clone())
        .collect();
    ouvrir_de_proche_en_proche(projet, &mut ici);
    ici
}

/// Les rideaux personnels de ces notes — de `a_moi` seulement, s'il est dit.
pub(crate) fn rideaux_personnels<'a>(
    notes: impl Iterator<Item = &'a Annotation>,
    a_moi: Option<&'a str>,
) -> impl Iterator<Item = &'a MembraneCurtain> {
    notes
        .filter_map(|a| match a {
            Annotation::Membrane { curtains, .. } => Some(curtains),
            _ => None,
        })
        .flatten()
        .filter(|c| c.visibility == CurtainVisibility::Private)
        .filter(move |c| a_moi.is_none_or(|m| c.owner_id == m))
}

/// Ajoute les tableaux qu'un dossier d'un tableau d'ici ouvre.
fn ouvrir_de_proche_en_proche(projet: &Project, ici: &mut HashSet<String>) {
    let mut a_lire: Vec<String> = ici.iter().cloned().collect();
    while let Some(id) = a_lire.pop() {
        let Some(tableau) = projet.boards.iter().find(|b| b.id == id) else {
            continue;
        };
        for dossier in &tableau.folders {
            if ici.insert(dossier.child_board_id.clone()) {
                a_lire.push(dossier.child_board_id.clone());
            }
        }
    }
}

/// **Ce qui part d'un geste** : ses éditions, sans ce qui touche un tableau d'ici — d'un rideau
/// personnel de quiconque : ce qu'un autre a laissé ici avant cette règle ne repart jamais.
/// `projet` est l'état qui suit le geste ; un rideau que ce geste retire n'y est plus, son tableau
/// se reconnaît à la fiche que ses éditions portent encore (l'avant de sa membrane). Un rideau qui
/// change de tableau ([`crate::store::Store::rapatrier_mes_rideaux`]) y est encore : le retrait de
/// son ancien tableau part.
///
/// Le geste entier reste ici, tel quel : c'est lui qui attend son retour (et se rejoue par-dessus
/// ceux des autres), lui que `Ctrl+Z` défait — un pas dans un rideau personnel se défait comme
/// les autres, même dans un canevas partagé.
pub fn pour_la_salle(geste: &GestePartage, projet: &Project) -> GestePartage {
    let mut ici = tableaux_d_ici(projet, None);
    let notes = projet.boards.iter().flat_map(|b| &b.annotations);
    let encore: HashSet<&str> = rideaux_personnels(notes, None)
        .map(|c| c.id.as_str())
        .collect();
    let avants = geste.editions.iter().filter_map(|e| match e {
        EditionPartagee::Telle(Edit::Annotation { slot, .. }) => slot.before.as_deref(),
        _ => None,
    });
    let retires = rideaux_personnels(avants, None).filter(|c| !encore.contains(c.id.as_str()));
    ici.extend(retires.filter_map(|c| c.board_id.clone()));
    ouvrir_de_proche_en_proche(projet, &mut ici);
    sans_ici(geste, &ici)
}

/// **Ce qui arrive d'un geste d'un autre** : ses éditions, sans ce qui viserait un tableau de mes
/// rideaux personnels. Personne d'autre ne les a ; une version d'avant cette règle a pu en garder
/// une copie, et l'homonyme d'un autre appareil (l'identité est encore le nom, 🐞 82) pourrait la
/// retirer : un tableau d'ici n'écoute que la main d'ici.
pub fn ce_qui_arrive(geste: &GestePartage, projet: &Project, moi: Option<&str>) -> GestePartage {
    let ici = tableaux_d_ici(projet, moi);
    if ici.is_empty() {
        return geste.clone();
    }
    sans_ici(geste, &ici)
}

/// Le geste sans ce qui touche ces tableaux.
fn sans_ici(geste: &GestePartage, ici: &HashSet<String>) -> GestePartage {
    let editions = (geste.editions.iter())
        .filter_map(|e| match e {
            EditionPartagee::Telle(edit) => edition_sans_ici(edit, ici).map(EditionPartagee::Telle),
            EditionPartagee::Deplacement(d) => (!ici.contains(&d.board)).then(|| e.clone()),
        })
        .collect();
    GestePartage { editions }
}

/// Une édition telle qu'elle passe, ou rien si elle ne regarde qu'ici.
fn edition_sans_ici(edit: &Edit, ici: &HashSet<String>) -> Option<Edit> {
    let tableau = match edit {
        Edit::Image { board, .. }
        | Edit::Annotation { board, .. }
        | Edit::Folder { board, .. }
        | Edit::Panel { board, .. }
        | Edit::Zones { board, .. }
        | Edit::BoardName { board, .. }
        | Edit::Storyboard { board, .. }
        | Edit::Translation { board, .. } => Some(board.as_str()),
        Edit::Board { slot } => slot_nom(slot),
        Edit::BoardOrder { whole } => {
            let garder = |ids: &Vec<String>| -> Vec<String> {
                ids.iter()
                    .filter(|id| !ici.contains(*id))
                    .cloned()
                    .collect()
            };
            let mut whole = whole.clone();
            (whole.before, whole.after) = (garder(&whole.before), garder(&whole.after));
            return (whole.before != whole.after).then_some(Edit::BoardOrder { whole });
        }
        Edit::Domain { .. }
        | Edit::Preset { .. }
        | Edit::ProjectName { .. }
        | Edit::ActiveBoard { .. } => None,
    };
    match tableau {
        Some(id) if ici.contains(id) => None,
        _ => Some(edit.clone()),
    }
}

fn slot_nom(slot: &Slot<crate::types::Board>) -> Option<&str> {
    (slot.after.as_deref())
        .or(slot.before.as_deref())
        .map(|b| b.id.as_str())
}

/// **La base d'un canevas partagé** : le document, sans ses tableaux d'ici. L'onglet regardé, s'il
/// en était un, devient le premier qui part.
pub fn projet_pour_la_salle(projet: &Project) -> Project {
    let ici = tableaux_d_ici(projet, None);
    let mut base = projet.clone();
    base.boards.retain(|b| !ici.contains(&b.id));
    if ici.contains(&base.active_board_id) {
        if let Some(premier) = base.boards.first() {
            base.active_board_id.clone_from(&premier.id);
        }
    }
    base
}
