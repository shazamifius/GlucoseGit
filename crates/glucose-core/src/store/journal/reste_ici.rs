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
use crate::store::noms_de_tableaux::{est_d_ici, ouvert_dit, racine, rideau_dit};
use crate::types::{Annotation, Board, CurtainVisibility, MembraneCurtain, Project};
use std::collections::HashSet;

/// **Les tableaux qui restent ici** : ceux des rideaux personnels de ce document — de `a_moi`
/// seulement, s'il est dit —, et ceux qu'on ouvre depuis eux, de proche en proche.
pub fn tableaux_d_ici(projet: &Project, a_moi: Option<&str>) -> HashSet<String> {
    let notes = projet.boards.iter().flat_map(|b| &b.annotations);
    let mut ici: HashSet<String> = (rideaux_personnels(notes, a_moi))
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

/// **Ce tableau reste ici** : son nom le dit, ou la fiche d'un rideau. Le nom seul suffit : un rideau qui a perdu sa membrane
/// (🐞 387) est toujours personnel. `ici` : [`tableaux_d_ici`].
pub fn reste(tableau: &str, ici: &HashSet<String>) -> bool {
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

/// **Ce qui part d'un geste** : ses éditions, sans ce qui touche un tableau d'ici — d'un rideau
/// personnel de quiconque : ce qu'un autre a laissé ici avant cette règle ne repart jamais.
/// `ici` : ceux que la fiche d'un rideau personnel dit d'ici ([`tableaux_d_ici`]) ; ceux que leur nom dit d'ici restent, quoi qu'il arrive.
///
/// **Un tableau qui change de nom pour en prendre un d'ici se retire sans son contenu** ([`renomme`]) : il vit ici.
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
/// Sa membrane retirée par un geste d'avant, qui ne revient qu'après le dernier, n'y change rien : le nom de son tableau dit
/// qu'il est d'ici.
pub(in crate::store) fn ce_qui_arrive(
    geste: &GestePartage,
    projet: &Project,
    moi: Option<&str>,
) -> GestePartage {
    let notes = projet.boards.iter().flat_map(|b| &b.annotations);
    let personnels: Vec<&MembraneCurtain> = rideaux_personnels(notes, moi).collect();
    let tableaux: Vec<String> = (personnels.iter())
        .filter_map(|c| c.board_id.clone())
        .collect();
    let ici = crate::store::boards::atteints(&projet.boards, &tableaux);
    let miens: HashSet<&str> = personnels.iter().map(|c| c.id.as_str()).collect();
    let siens = tableaux_de_ses_rideaux(geste, projet);
    let pas_les_miens = |c: &MembraneCurtain| {
        (!miens.contains(c.id.as_str())).then(|| fiche_d_un_autre(c.clone(), &siens))
    };
    let tels = sans_ici(geste, &ici, false).editions.into_iter();
    let editions = tels.filter_map(|e| match e {
        EditionPartagee::Telle(Edit::Board { mut slot }) => {
            for b in slot.before.iter_mut().chain(&mut slot.after) {
                for a in &mut b.annotations {
                    *a = fiches(a, |c| Some(fiche_d_un_autre(c.clone(), &siens)));
                }
            }
            Some(EditionPartagee::Telle(Edit::Board { slot }))
        }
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

/// **Les tableaux que la fiche personnelle d'un autre peut nommer** : ceux qui viennent avec elle, dans la même lettre, et ceux
/// que la fiche d'un rideau personnel dit déjà d'ici. Un tableau à tous le reste, quoi qu'une fiche en dise ensuite.
fn tableaux_de_ses_rideaux(geste: &GestePartage, projet: &Project) -> HashSet<String> {
    let notes = projet.boards.iter().flat_map(|b| &b.annotations);
    let deja = rideaux_personnels(notes, None).filter_map(|c| c.board_id.clone());
    let poses = geste.editions.iter().filter_map(|e| match e {
        EditionPartagee::Telle(Edit::Board { slot }) if slot.before.is_none() => slot_nom(slot),
        _ => None,
    });
    let neufs = poses.filter(|id| projet.boards.iter().all(|b| b.id != *id));
    deja.chain(neufs.map(str::to_string)).collect()
}

/// La fiche du rideau d'un autre : personnelle, elle ne nomme que l'un de `siens`.
fn fiche_d_un_autre(mut c: MembraneCurtain, siens: &HashSet<String>) -> MembraneCurtain {
    if c.visibility == CurtainVisibility::Private {
        c.board_id = c.board_id.filter(|t| siens.contains(t));
    }
    c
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
            // Une membrane retirée emporte ses rideaux : aucun squelette à dire. Celle d'un tableau d'ici n'est jamais partie.
            let tue = |c: &MembraneCurtain| {
                slot.after.is_none()
                    || restent.contains(&c.id)
                    || c.board_id.as_deref().is_some_and(est_d_ici)
            };
            let avant = |c: &MembraneCurtain| match a_moi(c, moi) {
                true if tue(c) => None,
                true => Some(squelette(c)),
                false => Some(c.clone()),
            };
            let sans = slot.before.as_ref().map(|a| Box::new(fiches(a, avant)));
            let slot = Slot {
                before: sans,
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

/// **Les racines des noms d'ici que ce geste pose** : ce qu'il retire de la même racine vit désormais sous ce nom. Un rideau
/// d'avant les noms n'a pas de racine : dans un geste qui pose un nom d'ici, on ne sait pas que ce n'est pas lui.
fn noms_d_ici_poses(geste: &GestePartage) -> Vec<Option<&str>> {
    let poses = geste.editions.iter().filter_map(|e| match e {
        EditionPartagee::Telle(Edit::Board { slot }) if slot.before.is_none() => {
            slot.after.as_deref()
        }
        _ => None,
    });
    (poses.filter(|b| est_d_ici(&b.id)))
        .map(|b| racine(&b.id))
        .collect()
}

/// Ce tableau retiré a-t-il pris un de ces noms ?
fn renomme(nom: &str, poses: &[Option<&str>]) -> bool {
    match racine(nom) {
        None => !poses.is_empty(),
        racine => poses.contains(&racine),
    }
}

/// Le geste sans ce qui touche ces tableaux ; `sortant`, leurs retraits en squelette.
pub(super) fn sans_ici(geste: &GestePartage, ici: &HashSet<String>, sortant: bool) -> GestePartage {
    let poses = noms_d_ici_poses(geste);
    let editions = (geste.editions.iter())
        .filter_map(|e| match e {
            // Ailleurs, son nom seul, pour qui en a une copie. Dans la file aussi : la lettre qui l'a posé, refaite, le repose.
            // Sauf un tableau que sa fiche dit d'ici : `Ctrl+Z` l'a peut-être rendu, et la file n'en sait rien.
            EditionPartagee::Telle(Edit::Board { slot })
                if slot.after.is_none()
                    && slot_nom(slot).is_some_and(|n| renomme(n, &poses) || reste(n, ici)) =>
            {
                let b = slot.before.as_deref().filter(|b| {
                    !est_d_ici(&b.id)
                        && (sortant || !ici.contains(&b.id) || ouvert_dit(&b.id).is_some())
                })?;
                let slot = Slot::removed(slot.index, squelette_de_tableau(b));
                Some(EditionPartagee::Telle(Edit::Board { slot }))
            }
            EditionPartagee::Telle(edit) => edition_sans_ici(edit, ici)
                .and_then(|e| sans_ces_noms(e, &est_d_ici, sortant))
                .map(EditionPartagee::Telle),
            EditionPartagee::Deplacement(d) => (!reste(&d.board, ici)).then(|| e.clone()),
        })
        .collect();
    GestePartage { editions }
}

/// Le tableau que touche cette édition ; aucun si elle vaut pour tout le document.
fn tableau_touche(edit: &Edit) -> Option<&str> {
    match edit {
        Edit::Image { board, .. }
        | Edit::Annotation { board, .. }
        | Edit::Folder { board, .. }
        | Edit::Panel { board, .. }
        | Edit::Zones { board, .. }
        | Edit::BoardName { board, .. }
        | Edit::Storyboard { board, .. }
        | Edit::Translation { board, .. } => Some(board.as_str()),
        Edit::Board { slot } => slot_nom(slot),
        Edit::BoardOrder { .. }
        | Edit::Domain { .. }
        | Edit::Preset { .. }
        | Edit::ProjectName { .. }
        | Edit::ActiveBoard { .. } => None,
    }
}

/// Une édition telle qu'elle passe, ou rien si elle ne regarde qu'ici.
fn edition_sans_ici(edit: &Edit, ici: &HashSet<String>) -> Option<Edit> {
    if let Edit::BoardOrder { whole } = edit {
        let garder = |ids: &Vec<String>| -> Vec<String> {
            ids.iter().filter(|id| !reste(id, ici)).cloned().collect()
        };
        let mut whole = whole.clone();
        (whole.before, whole.after) = (garder(&whole.before), garder(&whole.after));
        return (whole.before != whole.after).then_some(Edit::BoardOrder { whole });
    }
    // Un tableau d'ici ne prend pas un autre nom de la main d'un autre : le nom d'avant compte autant que celui d'après.
    if let Edit::Board { slot } = edit {
        if slot.before.as_deref().is_some_and(|b| reste(&b.id, ici)) {
            return None;
        }
    }
    match tableau_touche(edit) {
        Some(id) if reste(id, ici) => None,
        _ => Some(edit.clone()),
    }
}

/// **Les tableaux que touche ce geste**, chacun une fois : de quoi savoir plus tard si l'on peut encore en parler aux autres.
pub fn tableaux_touches(edits: &[Edit]) -> Vec<String> {
    let mut touches: Vec<String> = Vec::new();
    for t in edits.iter().filter_map(tableau_touche) {
        if !touches.iter().any(|la| la == t) {
            touches.push(t.to_string());
        }
    }
    touches
}

/// **Ce qu'on écrit d'un geste qui a touché ces tableaux peut-il partir ?** Pas si l'un d'eux est derrière un rideau fermé, ni
/// s'il était dans un rideau ouvert qui ne l'est plus : l'écrit dirait ce que les autres ne voient pas.
pub fn peut_se_dire(touches: &[String], projet: &Project) -> bool {
    let ici = tableaux_d_ici(projet, None);
    let ouvert = |t: &str| match rideau_dit(t) {
        Some(rideau) => projet.boards.iter().any(|b| b.id == rideau),
        None => true,
    };
    touches.iter().all(|t| !reste(t, &ici) && ouvert(t))
}

/// Un nom de tableau à taire.
pub(in crate::store) type ATaire<'a> = &'a dyn Fn(&str) -> bool;

/// **Un tableau à tous peut encore nommer un tableau dont on ne parle pas** — d'ici, ou repris : un dossier, le portail d'une
/// flèche, la fiche d'un rideau. Le dossier et la fiche se taisent avec ce qu'ils ouvrent ; la flèche va sans son portail.
/// Rien si l'édition ne disait que cela.
///
/// `fiches_apres` : les fiches attendent [`fiches_pour_la_salle`], qui en dit le retrait à qui les aurait.
fn sans_ces_noms(edit: Edit, taire: ATaire, fiches_apres: bool) -> Option<Edit> {
    let sans = |a: Option<Box<Annotation>>| {
        a.map(|a| Box::new(note_sans_ces_noms(*a, taire, fiches_apres)))
    };
    match edit {
        Edit::Folder { board, mut slot } => {
            slot.before = slot.before.filter(|f| !taire(&f.child_board_id));
            slot.after = slot.after.filter(|f| !taire(&f.child_board_id));
            let reste = slot.before.is_some() || slot.after.is_some();
            reste.then_some(Edit::Folder { board, slot })
        }
        Edit::Annotation { board, mut slot } => {
            let change = slot.before != slot.after;
            (slot.before, slot.after) = (sans(slot.before), sans(slot.after));
            (!change || slot.before != slot.after).then_some(Edit::Annotation { board, slot })
        }
        Edit::Board { mut slot } => {
            for b in slot.before.iter_mut().chain(&mut slot.after) {
                tableau_sans_ces_noms(b, taire, fiches_apres);
            }
            Some(Edit::Board { slot })
        }
        autre => Some(autre),
    }
}

pub(in crate::store) fn tableau_sans_ces_noms(b: &mut Board, taire: ATaire, fiches_apres: bool) {
    b.folders.retain(|f| !taire(&f.child_board_id));
    let notes = std::mem::take(&mut b.annotations).into_iter();
    b.annotations = notes
        .map(|a| note_sans_ces_noms(a, taire, fiches_apres))
        .collect();
}

pub(in crate::store) fn note_sans_ces_noms(
    mut a: Annotation,
    taire: ATaire,
    fiches_apres: bool,
) -> Annotation {
    let a_taire = |t: &Option<String>| t.as_deref().is_some_and(taire);
    match &mut a {
        Annotation::Arrow {
            target_board_id, ..
        } if a_taire(target_board_id) => *target_board_id = None,
        Annotation::Membrane { curtains, .. } if !fiches_apres => {
            curtains.retain(|c| !a_taire(&c.board_id));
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

/// **Ce qui arrive entier** — la base d'une salle — n'apporte aucun nom d'ici : les miens ne sont qu'à moi.
pub(in crate::store) fn sans_un_nom_d_ici(projet: &mut Project) {
    projet.boards.retain(|b| !est_d_ici(&b.id));
    for b in &mut projet.boards {
        tableau_sans_ces_noms(b, &est_d_ici, false);
    }
}

/// La même, pour un canevas qu'on rejoint : son auteur a pu y laisser un nom qui se dirait à moi.
pub(in crate::store) fn sans_les_noms_d_ici_d_un_autre(projet: &mut Project) {
    if projet.boards.iter().any(|b| est_d_ici(&b.id)) {
        sans_un_nom_d_ici(projet);
    }
}

/// **Une porte ne ferme pas la pièce où elle est** (🐞 357, fiche 594) : l'auteur d'un canevas qu'on rejoint a pu y poser une
/// fiche personnelle qui nomme le tableau de sa propre membrane, tout droit ou par des dossiers. Ce tableau commun passerait
/// alors pour un rideau : rien de ce qu'on y fait ne partirait. Aucun rideau honnête n'est fait ainsi ; la fiche s'en va, à la
/// lecture de la lettre : ouvrir le document déplacerait déjà la porte, et cacherait la boucle.
pub(crate) fn sans_une_porte_sur_elle_meme(projet: &mut Project) {
    let mut fausses: HashSet<(String, String)> = HashSet::new();
    for b in &projet.boards {
        for c in rideaux_personnels(b.annotations.iter(), None) {
            let mut fermes: HashSet<String> = c.board_id.iter().cloned().collect();
            ouvrir_de_proche_en_proche(projet, &mut fermes);
            if fermes.contains(&b.id) {
                fausses.insert((b.id.clone(), c.id.clone()));
            }
        }
    }
    for b in projet.boards.iter_mut().filter(|_| !fausses.is_empty()) {
        for a in &mut b.annotations {
            if let Annotation::Membrane { curtains, .. } = a {
                curtains.retain(|c| !fausses.contains(&(b.id.clone(), c.id.clone())));
            }
        }
    }
}

/// **La base d'un canevas partagé** : le document, sans ses tableaux d'ici, ni les fiches des
/// rideaux personnels. L'onglet regardé, s'il
/// en était un, devient le premier qui part.
pub fn projet_pour_la_salle(projet: &Project) -> Project {
    let ici = tableaux_d_ici(projet, None);
    let mut base = projet.clone();
    base.boards.retain(|b| !reste(&b.id, &ici));
    for b in &mut base.boards {
        tableau_sans_ces_noms(b, &est_d_ici, false);
    }
    if reste(&base.active_board_id, &ici) {
        if let Some(premier) = base.boards.first() {
            base.active_board_id.clone_from(&premier.id);
        }
    }
    base
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curtain_model::{create_curtain, CurtainOwner};
    use crate::types::CanvasFolder;

    /// Un document d'avant que les noms disent où l'on est : le rideau personnel d'Alice s'y appelle comme un onglet, et le
    /// dossier qu'il contient aussi.
    fn d_avant_les_noms() -> (Project, Annotation) {
        let elle = CurtainOwner {
            id: "Alice".into(),
            name: "Alice".into(),
            color: "#ff0000".into(),
        };
        let mut rideau = create_curtain("r", elle, 0);
        rideau.board_id = Some("board-7".into());
        let mut porte = Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0);
        if let Annotation::Membrane { curtains, .. } = &mut porte {
            curtains.push(rideau);
        }
        let mut p = Project::new("ancien");
        p.boards[0].annotations.push(porte.clone());
        let mut dedans = Board::new("board-7", "Rideau");
        dedans
            .folders
            .push(CanvasFolder::new("d", "Dossier", "board-9"));
        p.boards.extend([dedans, Board::new("board-9", "Dossier")]);
        (p, porte)
    }

    #[test]
    fn rideau_137_ce_qu_un_rideau_d_avant_les_noms_ouvre_reste_ici() {
        let (p, _) = d_avant_les_noms();
        let attendu = HashSet::from(["board-7".to_string(), "board-9".to_string()]);
        assert_eq!(tableaux_d_ici(&p, None), attendu);
    }

    /// **La lettre d'un autre retire ma fiche** : elle n'en dit plus rien.
    #[test]
    fn rideau_145_une_lettre_ne_touche_pas_ma_fiche_d_avant_les_noms() {
        let (p, porte) = d_avant_les_noms();
        let sans = Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0);
        let lettre = GestePartage {
            editions: vec![EditionPartagee::Telle(Edit::Annotation {
                board: p.boards[0].id.clone(),
                slot: Slot {
                    index: 0,
                    before: Some(Box::new(porte)),
                    after: Some(Box::new(sans)),
                },
            })],
        };
        let lue = ce_qui_arrive(&lettre, &p, Some("Alice"));
        assert_eq!(lue, GestePartage::default());
    }
}
