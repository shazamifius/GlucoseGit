//! **Un nœud n'existe qu'une fois** (🐞 372, fiche 593). Je change l'ordre d'une photo, ce qui s'écrit « la retirer, puis la
//! remettre » ; ou je la supprime, puis `Ctrl+Z`. Si un autre l'a rangée dans un dossier entre-temps, le retrait ne trouve rien
//! et la pose la fait revivre : elle est dans le dossier **et** sur le tableau, chez tous.
//!
//! **La lettre ne se relit pas autrement** : une version d'avant et celle-ci différeraient. Celui dont le geste a fait revivre
//! le nœud envoie une lettre de plus, un geste ordinaire que toutes les versions jouent pareil : il le range là où l'autre
//! l'avait mis.
//!
//! **Il range, il ne retire pas.** L'autre a pu défaire son rangement pendant que la lettre voyageait : retiré, le nœud
//! n'existerait plus nulle part ; rangé, il en reste un.

use crate::store::journal::partage::{EditionPartagee, GestePartage};
use crate::store::journal::reste_ici::tableaux_d_ici;
use crate::store::journal::{Edit, Main, Slot};
use crate::store::Store;
use crate::types::{Annotation, Board, Project};
use std::collections::{HashMap, HashSet};

/// Un nœud qu'un geste retire d'un tableau : le tableau, et son nom.
type Place = (String, String);

/// Un nœud en double : là où je l'ai posé, et le tableau où il vit aussi.
pub(super) type Double = (Place, String);

/// Le nœud que cette édition retire ou pose, et si elle le pose. Rien pour les autres éditions.
fn case(e: &EditionPartagee) -> Option<(Place, bool)> {
    let EditionPartagee::Telle(e) = e else {
        return None;
    };
    let (board, avant, apres) = match e {
        Edit::Image { board, slot } => (
            board,
            slot.before.as_ref().map(|i| i.id.clone()),
            slot.after.as_ref().map(|i| i.id.clone()),
        ),
        Edit::Annotation { board, slot } => (
            board,
            slot.before.as_ref().map(|a| a.id().to_string()),
            slot.after.as_ref().map(|a| a.id().to_string()),
        ),
        Edit::Folder { board, slot } => (
            board,
            slot.before.as_ref().map(|d| d.id.clone()),
            slot.after.as_ref().map(|d| d.id.clone()),
        ),
        _ => return None,
    };
    match (avant, apres) {
        (Some(parti), None) => Some(((board.clone(), parti), false)),
        (None, Some(pose)) => Some(((board.clone(), pose), true)),
        _ => None,
    }
}

/// Tous les nœuds de ce tableau.
fn noeuds(b: &Board) -> impl Iterator<Item = &str> {
    let photos = b.images.iter().map(|i| i.id.as_str());
    let notes = b.annotations.iter().map(Annotation::id);
    photos
        .chain(notes)
        .chain(b.folders.iter().map(|d| d.id.as_str()))
}

/// **Ce que ce geste pose** : chaque nœud, et le tableau où il le pose — un tableau rendu avec ce qu'il porte compris.
fn poses(geste: &GestePartage) -> Vec<Place> {
    let mut poses = Vec::new();
    for e in &geste.editions {
        match (case(e), e) {
            (Some((place, true)), _) => poses.push(place),
            (None, EditionPartagee::Telle(Edit::Board { slot })) if slot.before.is_none() => {
                if let Some(b) = slot.after.as_deref() {
                    poses.extend(noeuds(b).map(|id| (b.id.clone(), id.to_string())));
                }
            }
            _ => {}
        }
    }
    poses
}

/// **Ceux de ces nœuds qui vivent aussi ailleurs**, avec cet autre tableau. Le document se lit une fois, quel que soit leur
/// nombre.
fn ailleurs(projet: &Project, places: &[Place]) -> Vec<Double> {
    if places.is_empty() {
        return Vec::new();
    }
    let mut cherches: HashMap<&str, Vec<&Place>> = HashMap::new();
    for p in places {
        cherches.entry(&p.1).or_default().push(p);
    }
    let mut trouves = Vec::new();
    for b in &projet.boards {
        for id in noeuds(b) {
            let siens = cherches.get(id).into_iter().flatten();
            trouves.extend(
                siens
                    .filter(|p| p.0 != b.id)
                    .map(|p| ((*p).clone(), b.id.clone())),
            );
        }
    }
    trouves
}

/// **Ce que ce geste fait vivre deux fois** : chaque nœud qu'il pose, et le tableau où il vivait déjà.
pub(super) fn fait_vivre_deux_fois(projet: &Project, geste: &GestePartage) -> Vec<Double> {
    ailleurs(projet, &poses(geste))
}

/// **Un pas de ma pile, sans ce qu'il ferait revivre** : rangé ailleurs par un autre depuis, le nœud n'a plus rien à faire ici.
/// Ce pas devient une lettre neuve, la même pour tous : elle peut le taire. Celui que ce même pas retire de cet ailleurs, lui,
/// revient : c'est mon rangement que je défais.
pub(super) fn sans_les_revenants(mut geste: GestePartage, projet: &Project) -> GestePartage {
    let mut retires: HashSet<Place> = HashSet::new();
    let mut tableaux: HashSet<String> = HashSet::new();
    for e in &geste.editions {
        match (case(e), e) {
            (Some((place, false)), _) => drop(retires.insert(place)),
            (_, EditionPartagee::Telle(Edit::Board { slot })) if slot.after.is_none() => {
                tableaux.extend(slot.before.as_ref().map(|b| b.id.clone()));
            }
            _ => {}
        }
    }
    let revenants: HashSet<Place> = (ailleurs(projet, &poses(&geste)).into_iter())
        .filter(|((_, id), la)| {
            !tableaux.contains(la) && !retires.contains(&(la.clone(), id.clone()))
        })
        .map(|(place, _)| place)
        .collect();
    if !revenants.is_empty() {
        (geste.editions).retain(|e| case(e).is_none_or(|(place, _)| !revenants.contains(&place)));
    }
    geste
}

/// **La lettre de plus** : le nœud quitte ce tableau, et se range là où l'autre l'a mis, tel qu'il y est.
fn ranger_le_double(projet: &Project, (tableau, id): &Place, la: &str) -> Option<GestePartage> {
    let ici = projet.boards.iter().find(|b| b.id == *tableau)?;
    let la = projet.boards.iter().find(|b| b.id == *la)?;
    let rang = |b: &Board| b.images.iter().position(|i| i.id == *id);
    let note = |b: &Board| b.annotations.iter().position(|a| a.id() == id);
    let dossier = |b: &Board| b.folders.iter().position(|d| d.id == *id);
    let (de, vers) = (ici.id.clone(), la.id.clone());
    let edits = if let (Some(i), Some(j)) = (rang(ici), rang(la)) {
        let double = &la.images[j];
        [
            (de, Slot::removed(i, ici.images[i].clone())),
            (vers.clone(), Slot::removed(j, double.clone())),
            (vers, Slot::inserted(j, double.clone())),
        ]
        .map(|(board, slot)| Edit::Image { board, slot })
    } else if let (Some(i), Some(j)) = (note(ici), note(la)) {
        let double = &la.annotations[j];
        [
            (de, Slot::removed(i, ici.annotations[i].clone())),
            (vers.clone(), Slot::removed(j, double.clone())),
            (vers, Slot::inserted(j, double.clone())),
        ]
        .map(|(board, slot)| Edit::Annotation { board, slot })
    } else {
        let (i, j) = (dossier(ici)?, dossier(la)?);
        let double = &la.folders[j];
        [
            (de, Slot::removed(i, ici.folders[i].clone())),
            (vers.clone(), Slot::removed(j, double.clone())),
            (vers, Slot::inserted(j, double.clone())),
        ]
        .map(|(board, slot)| Edit::Folder { board, slot })
    };
    let editions = edits.map(EditionPartagee::Telle).to_vec();
    Some(GestePartage { editions })
}

impl Store {
    /// **Mes gestes que la salle vient de numéroter ont-ils fait revivre un nœud ?** Lui seul le range, et une fois : tout ce que
    /// la salle a mis avant sa lettre est là, et rien de ce qui viendra après ne peut plus lui donner tort.
    ///
    /// La lettre part **entière**, sans passer par la main : le journal fondrait « le retirer du dossier, l'y remettre » en rien,
    /// et il ne resterait que le retrait.
    pub(super) fn ranger_mes_doubles(&mut self, doubles: Vec<Double>) {
        for (place, la) in doubles {
            let Store {
                partage: Some(p),
                journal,
                project,
                proprietaire,
                appareil,
                ..
            } = self
            else {
                return;
            };
            let Some(geste) = ranger_le_double(project, &place, &la) else {
                continue;
            };
            let realisee = geste.appliquer(project).realisee;
            let ici = tableaux_d_ici(project, None);
            let nom = p.envoyer(
                Main::Humain,
                realisee.a_partager(project),
                (&ici, (appareil, proprietaire.as_deref())),
            );
            journal.publier_tel(realisee.clone(), Main::Humain, nom);
            crate::store::undo::oublier_les_retires(self, &realisee);
            self.settle_navigation();
            self.bump_version();
        }
    }
}
