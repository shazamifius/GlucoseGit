//! **PARTAGE-3 — un rideau personnel reste ici** (🐞 137, fiche 374).
//!
//! Un rideau naît personnel (`CurtainVisibility::Private`) : son tableau est un carnet. Dans un
//! canevas partagé, il partait pourtant chez tous ceux de la salle, comme le reste — le réglage
//! « privé » s'enregistrait sans rien changer. Décidé (bug-137, option 1) : **le contenu
//! d'un rideau personnel ne quitte plus l'appareil où il est né.**
//!
//! # Ce qui reste, ce qui part
//!
//! * **Reste** : le tableau d'un rideau personnel, et les tableaux qu'on ouvre depuis lui (ses
//!   dossiers, de proche en proche) — leur création, leur contenu, chaque geste qui s'y fait, leur
//!   place dans l'ordre des tableaux. **Et sa fiche** (🐞 145, fiche 380), dans sa membrane : son
//!   propriétaire, sa couleur, le nom de son tableau. Partie, elle faisait chez Bob une languette
//!   « Rideau d'Alice » qui n'ouvrait rien, et disait à tous qu'Alice avait un rideau là.
//! * **Part** : tout le reste. **Le retrait de ce qui est d'ici part en squelette** — une fiche,
//!   un tableau : son identifiant seul, rien de ce qu'il contient. Celui qui en garde une copie
//!   d'avant cette règle la retire ([`crate::store::Store::rapatrier_mes_rideaux`]) ; celui qui ne
//!   l'a jamais eue n'y trouve rien à retirer.
//!
//! **Un seul filtre, à la porte** : la lettre qui part ([`pour_la_salle`]) et la base d'un canevas
//! qu'on partage ([`projet_pour_la_salle`]). Ce qui arrive n'a rien à épargner : les rideaux d'une
//! membrane se fondent un par un (`rideaux_par_id`), un geste de Bob ne touche que ceux qu'il
//! nomme — jamais une fiche qu'il n'a pas. [`ce_qui_arrive`] retire seulement ce qui nommerait les
//! miens (l'homonyme d'un autre appareil, 🐞 82, une version d'avant).
//!
//! Un rideau personnel d'un autre, parti chez nous avant cette règle, reste ici de même : on ne le
//! renvoie jamais. Le retirer de chez les autres est l'affaire de son propriétaire
//! ([`crate::store::Store::rapatrier_mes_rideaux`]).

use super::partage::{EditionPartagee, GestePartage};
use super::rideaux_par_id::squelette;
use super::{Edit, Slot};
use crate::store::noms_de_tableaux::{est_d_ici, nom_d_avant};
use crate::types::{Annotation, Board, CanvasFolder, CurtainVisibility, MembraneCurtain, Project};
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

/// **Ce tableau reste ici** : son nom le dit, ou la fiche d'un rideau.
fn reste(tableau: &str, ici: &HashSet<String>) -> bool {
    est_d_ici(tableau) || ici.contains(tableau)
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

/// **Les tableaux dont ce que je fais ne part pas**, en plus de ceux que leur nom dit d'ici : ceux que la fiche d'un rideau
/// personnel dit d'ici, et les anciens noms de ceux qui en ont changé — leur contenu vit ici, seul leur retrait se dit.
pub fn tableaux_qui_restent(projet: &Project) -> HashSet<String> {
    let mut ici = tableaux_d_ici(projet, None);
    ici.extend(projet.boards.iter().filter_map(|b| nom_d_avant(&b.id)));
    ici
}

/// **Ce qui part d'un geste** : ses éditions, sans ce qui touche un tableau d'ici — d'un rideau
/// personnel de quiconque : ce qu'un autre a laissé ici avant cette règle ne repart jamais.
/// `ici` : [`tableaux_qui_restent`] ; ceux que leur nom dit d'ici restent, quoi qu'il arrive.
///
/// **Un tableau retiré part sans son contenu** : son nom suffit à le retirer.
///
/// Le geste entier est dans la pile : c'est lui que `Ctrl+Z` défait — un pas dans un rideau personnel se défait comme les
/// autres, même dans un canevas partagé.
pub fn pour_la_salle(
    geste: &GestePartage,
    ici: &HashSet<String>,
    moi: Option<&str>,
) -> GestePartage {
    filtrer(geste, ici, moi, true)
}

/// **Ce qui se défait et se refait ici d'une lettre en attente** : ce qu'elle dit, tableaux retirés en entier — les défaire
/// les rend —, sans rien de mes rideaux. Ils ne bougent que de ma main, et ce que j'y écris pendant qu'une lettre attend —
/// des heures, sans réseau — n'est pas défait avec elle (🐞 261).
pub fn pour_la_file(
    geste: &GestePartage,
    ici: &HashSet<String>,
    moi: Option<&str>,
) -> GestePartage {
    filtrer(geste, ici, moi, false)
}

fn filtrer(
    geste: &GestePartage,
    ici: &HashSet<String>,
    moi: Option<&str>,
    sortant: bool,
) -> GestePartage {
    let tels = sans_ici(geste, ici, sortant).editions.into_iter();
    let editions = tels.filter_map(|e| match e {
        EditionPartagee::Telle(edit) => fiches_pour_la_salle(edit, moi).map(EditionPartagee::Telle),
        d @ EditionPartagee::Deplacement(_) => Some(d),
    });
    GestePartage {
        editions: editions.collect(),
    }
}

/// **Ce qui arrive d'un geste d'un autre** : ses éditions, sans ce qui viserait un tableau de mes
/// rideaux personnels. Personne d'autre ne les a ; une version d'avant cette règle a pu en garder
/// une copie, et l'homonyme d'un autre appareil (l'identité est encore le nom, 🐞 82) pourrait la
/// retirer : un tableau d'ici n'écoute que la main d'ici.
///
/// `portes` : les membranes de mes rideaux avant ces arrivées. Un geste d'avant a pu en retirer une, qui ne revient
/// qu'après le dernier : d'ici là, elles seules disent encore que le rideau est personnel.
pub(in crate::store) fn ce_qui_arrive<'a>(
    geste: &GestePartage,
    projet: &'a Project,
    portes: impl Iterator<Item = &'a Annotation>,
    moi: Option<&'a str>,
) -> GestePartage {
    let notes = projet.boards.iter().flat_map(|b| &b.annotations);
    let personnels: Vec<&MembraneCurtain> = rideaux_personnels(notes.chain(portes), moi).collect();
    let tableaux: Vec<String> = (personnels.iter())
        .filter_map(|c| c.board_id.clone())
        .collect();
    let ici = crate::store::boards::atteints(&projet.boards, &tableaux);
    let miens: HashSet<&str> = personnels.iter().map(|c| c.id.as_str()).collect();
    let pas_les_miens = |c: &MembraneCurtain| (!miens.contains(c.id.as_str())).then(|| c.clone());
    let tels = sans_ici(geste, &ici, false).editions.into_iter();
    let editions = tels.filter_map(|e| match e {
        EditionPartagee::Telle(Edit::Annotation { board, slot }) => {
            let slot = Slot {
                before: slot.before.map(|a| Box::new(fiches(&a, pas_les_miens))),
                after: slot.after.map(|a| Box::new(fiches(&a, pas_les_miens))),
                ..slot
            };
            let reste = slot.before.is_none() || slot.before != slot.after;
            reste.then_some(EditionPartagee::Telle(Edit::Annotation { board, slot }))
        }
        autre => Some(autre),
    });
    GestePartage {
        editions: editions.collect(),
    }
}

/// **Une édition sans les fiches des rideaux personnels** (🐞 145) : l'après n'en a aucune ;
/// l'avant garde, en squelette, celles que l'édition retire d'une membrane qui reste. Rien si elle
/// ne changeait qu'elles.
fn fiches_pour_la_salle(edit: Edit, moi: Option<&str>) -> Option<Edit> {
    match edit {
        Edit::Annotation { board, slot } => {
            let restent: HashSet<String> = (slot.after.iter())
                .flat_map(|a| rideaux_d_une_note(a))
                .filter(|c| a_moi(c, moi))
                .map(|c| c.id.clone())
                .collect();
            // Une membrane retirée emporte ses rideaux : aucun squelette à dire.
            let retiree = slot.after.is_none();
            let avant = |c: &MembraneCurtain| match a_moi(c, moi) {
                true if retiree || restent.contains(&c.id) => None,
                true => Some(squelette(c)),
                false => Some(c.clone()),
            };
            let slot = Slot {
                before: slot.before.map(|a| Box::new(fiches(&a, avant))),
                after: slot.after.map(|a| Box::new(sans_fiches(&a, moi))),
                ..slot
            };
            let reste = slot.before.is_none() || slot.before != slot.after;
            reste.then_some(Edit::Annotation { board, slot })
        }
        Edit::Board { slot } => {
            let sans = |mut b: Box<crate::types::Board>| {
                b.annotations = (b.annotations.iter())
                    .map(|a| sans_fiches(a, moi))
                    .collect();
                b
            };
            let (before, after) = (slot.before.map(sans), slot.after.map(sans));
            Some(Edit::Board {
                slot: Slot {
                    before,
                    after,
                    ..slot
                },
            })
        }
        autre => Some(autre),
    }
}

/// La note sans les fiches de mes rideaux personnels.
fn sans_fiches(a: &Annotation, moi: Option<&str>) -> Annotation {
    fiches(a, |c| (!a_moi(c, moi)).then(|| c.clone()))
}

/// **Une fiche qui ne part pas** : celle d'un de mes rideaux personnels — de tous, si l'on ne sait
/// pas qui l'on est. Celle d'un autre, il l'a lui-même envoyée (une version d'avant le 🐞 145) :
/// la salle l'a déjà, et une version d'avant le 🐞 132, qui pose un nœud reçu en entier, la
/// perdrait si on la taisait.
fn a_moi(c: &MembraneCurtain, moi: Option<&str>) -> bool {
    c.board_id.as_deref().is_some_and(est_d_ici)
        || c.visibility == CurtainVisibility::Private && moi.is_none_or(|m| c.owner_id == m)
}

fn rideaux_d_une_note(a: &Annotation) -> &[MembraneCurtain] {
    match a {
        Annotation::Membrane { curtains, .. } => curtains,
        _ => &[],
    }
}

/// La note, chaque fiche de rideau gardée, changée ou retirée par `garder`.
fn fiches(
    a: &Annotation,
    garder: impl Fn(&MembraneCurtain) -> Option<MembraneCurtain>,
) -> Annotation {
    let mut a = a.clone();
    if let Annotation::Membrane { curtains, .. } = &mut a {
        *curtains = curtains.iter().filter_map(garder).collect();
    }
    a
}

/// Le geste sans ce qui touche ces tableaux ; `sortant`, leurs retraits en squelette.
fn sans_ici(geste: &GestePartage, ici: &HashSet<String>, sortant: bool) -> GestePartage {
    let editions = (geste.editions.iter())
        .filter_map(|e| match e {
            EditionPartagee::Telle(edit) => edition_sans_ici(edit, ici, sortant)
                .and_then(|e| sans_un_nom_d_ici(e, sortant))
                .map(EditionPartagee::Telle),
            EditionPartagee::Deplacement(d) => (!reste(&d.board, ici)).then(|| e.clone()),
        })
        .collect();
    GestePartage { editions }
}

/// Une édition telle qu'elle passe, ou rien si elle ne regarde qu'ici.
fn edition_sans_ici(edit: &Edit, ici: &HashSet<String>, sortant: bool) -> Option<Edit> {
    let tableau = match edit {
        Edit::Image { board, .. }
        | Edit::Annotation { board, .. }
        | Edit::Folder { board, .. }
        | Edit::Panel { board, .. }
        | Edit::Zones { board, .. }
        | Edit::BoardName { board, .. }
        | Edit::Storyboard { board, .. }
        | Edit::Translation { board, .. } => Some(board.as_str()),
        // Un tableau retiré : son nom seul part, pour qui en a une copie (🐞 145) — jamais un nom d'ici.
        Edit::Board { slot } if sortant && slot.after.is_none() => {
            let b = slot.before.as_deref().filter(|b| !est_d_ici(&b.id))?;
            let slot = Slot::removed(slot.index, squelette_de_tableau(b));
            return Some(Edit::Board { slot });
        }
        Edit::Board { slot } => slot_nom(slot),
        Edit::BoardOrder { whole } => {
            let garder = |ids: &Vec<String>| -> Vec<String> {
                ids.iter().filter(|id| !reste(id, ici)).cloned().collect()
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
        Some(id) if reste(id, ici) => None,
        _ => Some(edit.clone()),
    }
}

/// **Un tableau à tous peut encore nommer un tableau d'ici** : un dossier, le portail d'une flèche, la fiche d'un rideau. Le
/// dossier et la fiche restent avec ce qu'ils ouvrent ; la flèche va sans son portail. Rien si l'édition ne disait que cela.
///
/// `sortant` : la fiche attend [`fiches_pour_la_salle`], qui en dit le retrait à qui l'aurait.
fn sans_un_nom_d_ici(edit: Edit, sortant: bool) -> Option<Edit> {
    match edit {
        Edit::Folder { board, slot } => {
            let garder = |f: Option<Box<CanvasFolder>>| f.filter(|f| !est_d_ici(&f.child_board_id));
            let (before, after) = (garder(slot.before), garder(slot.after));
            let slot = Slot {
                before,
                after,
                ..slot
            };
            let reste = slot.before.is_some() || slot.after.is_some();
            reste.then_some(Edit::Folder { board, slot })
        }
        Edit::Annotation { board, slot } => {
            let sans =
                |a: Option<Box<Annotation>>| a.map(|a| Box::new(sans_portail_d_ici(*a, sortant)));
            let change = slot.before != slot.after;
            let (before, after) = (sans(slot.before), sans(slot.after));
            let slot = Slot {
                before,
                after,
                ..slot
            };
            (!change || slot.before != slot.after).then_some(Edit::Annotation { board, slot })
        }
        Edit::Board { slot } => {
            let sans =
                |b: Option<Box<Board>>| b.map(|b| Box::new(tableau_sans_un_nom_d_ici(*b, sortant)));
            let (before, after) = (sans(slot.before), sans(slot.after));
            let slot = Slot {
                before,
                after,
                ..slot
            };
            Some(Edit::Board { slot })
        }
        autre => Some(autre),
    }
}

fn tableau_sans_un_nom_d_ici(mut b: Board, sortant: bool) -> Board {
    b.folders.retain(|f| !est_d_ici(&f.child_board_id));
    let notes = b.annotations.into_iter();
    b.annotations = notes.map(|a| sans_portail_d_ici(a, sortant)).collect();
    b
}

fn sans_portail_d_ici(mut a: Annotation, sortant: bool) -> Annotation {
    let d_ici = |t: &Option<String>| t.as_deref().is_some_and(est_d_ici);
    match &mut a {
        Annotation::Arrow {
            target_board_id, ..
        } if d_ici(target_board_id) => *target_board_id = None,
        Annotation::Membrane { curtains, .. } if !sortant => {
            curtains.retain(|c| !d_ici(&c.board_id))
        }
        _ => {}
    }
    a
}

/// **Le squelette d'un tableau** : son nom seul, rien de ce qu'il contient.
pub(crate) fn squelette_de_tableau(b: &crate::types::Board) -> crate::types::Board {
    crate::types::Board::new(b.id.clone(), "")
}

fn slot_nom(slot: &Slot<crate::types::Board>) -> Option<&str> {
    (slot.after.as_deref())
        .or(slot.before.as_deref())
        .map(|b| b.id.as_str())
}

/// **La base d'un canevas partagé** : le document, sans ses tableaux d'ici, ni les fiches des
/// rideaux personnels. L'onglet regardé, s'il
/// en était un, devient le premier qui part.
pub fn projet_pour_la_salle(projet: &Project, moi: Option<&str>) -> Project {
    let ici = tableaux_d_ici(projet, None);
    let mut base = projet.clone();
    base.boards.retain(|b| !reste(&b.id, &ici));
    for b in &mut base.boards {
        b.annotations = (b.annotations.iter())
            .map(|a| sans_portail_d_ici(sans_fiches(a, moi), true))
            .collect();
        b.folders.retain(|f| !est_d_ici(&f.child_board_id));
    }
    if reste(&base.active_board_id, &ici) {
        if let Some(premier) = base.boards.first() {
            base.active_board_id.clone_from(&premier.id);
        }
    }
    base
}
