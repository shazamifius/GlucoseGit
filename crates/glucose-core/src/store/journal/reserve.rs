//! **RESERVE-1 — ce qu'un champ inconnu devient quand son nœud change** (fiches 671 § 5 et 677).
//!
//! Deux moments, une seule question — le nœud est-il encore celui que ce champ décrivait ?
//!
//! * **un geste se referme ici** ([`perimes`]) : les champs qu'il rend faux sans les récrire partent dans ce même geste.
//!   `Ctrl+Z` les rend avec le reste ;
//! * **un geste d'un autre se fond sur ce qui est là** ([`fondre_la_reserve`], [`tenir_la_reserve`]) : chaque champ se fond par son
//!   nom ; puis ne restent que ceux qu'un des deux états portait tels quels, avec ce contenu-là ; et un nœud qu'il déplace perd
//!   ce qui tenait à sa place ([`perimer_les_deplaces`]). La règle ne demande pas ce que cette version connaît : une vieille et
//!   une neuve, dans la même salle, finissent pareilles.

use super::par_propriete::{Meler, ParPropriete};
use super::partage::{Deplacement, EditionPartagee, GestePartage};
use super::{Case, Edit, Slot};
use crate::types::{Annotation, Board, BoardImage, Inconnu, Project, Reserve};
use std::collections::{HashMap, HashSet};

/// Où il est, et sa taille.
const PLACE: &[&str] = &[
    "x",
    "y",
    "x2",
    "y2",
    "width",
    "height",
    "rotation",
    "waypoints",
    "membrane_id",
];

/// Ni ce qu'il dit, ni où il est. Les rideaux d'une membrane sont chacun à son propriétaire, et un rideau personnel ne se voit que
/// chez lui (PARTAGE-3) : les compter ferait partir un champ ici et pas là.
const A_COTE: &[&str] = &["reserve", "cursor_pos", "curtains"];

/// **Un nœud qui porte une réserve**, dans sa liste d'un tableau.
pub(in crate::store) trait Reserviste: Meler + ParPropriete + Case {
    fn reserve(&self) -> &Reserve;
    fn reserve_mut(&mut self) -> &mut Reserve;

    /// Ce que chaque machine mesure n'est la place de personne : la hauteur d'un texte, le bout d'une flèche accrochée
    /// (la règle de l'empreinte d'un canevas partagé, EMPREINTE-1).
    fn mesure(&self, champ: &str) -> bool;

    fn liste(b: &Board) -> &[Self];
    fn liste_mut(b: &mut Board) -> &mut [Self];
    /// La case de cette liste qu'une édition change, et son tableau.
    fn case(edit: &Edit) -> Option<(&str, &Slot<Self>)>;
    /// Les rangs de cette liste qu'un déplacement emporte, et leur tableau.
    fn deplaces(edit: &Edit) -> Option<(&str, &[u32])>;
    /// Les noms de cette liste qu'un déplacement partagé emporte.
    fn noms(d: &Deplacement) -> &[String];
    fn edition(board: String, slot: Slot<Self>) -> Edit;

    /// Dit-il la même chose, où qu'il soit ?
    fn meme_contenu(&self, autre: &Self) -> bool {
        self.meler(autre, &|c| PLACE.contains(&c) || A_COTE.contains(&c))
            .meme(autre)
    }

    /// Est-il au même endroit, quoi qu'il dise ?
    fn meme_place(&self, autre: &Self) -> bool {
        self.meler(autre, &|c| !PLACE.contains(&c) || self.mesure(c))
            .meme(autre)
    }
}

impl Reserviste for BoardImage {
    fn reserve(&self) -> &Reserve {
        &self.reserve
    }
    fn reserve_mut(&mut self) -> &mut Reserve {
        &mut self.reserve
    }
    fn mesure(&self, _: &str) -> bool {
        false
    }
    fn liste(b: &Board) -> &[Self] {
        &b.images
    }
    fn liste_mut(b: &mut Board) -> &mut [Self] {
        &mut b.images
    }
    fn case(edit: &Edit) -> Option<(&str, &Slot<Self>)> {
        match edit {
            Edit::Image { board, slot } => Some((board.as_str(), slot)),
            _ => None,
        }
    }
    fn deplaces(edit: &Edit) -> Option<(&str, &[u32])> {
        match edit {
            Edit::Translation { board, images, .. } => Some((board.as_str(), images.as_slice())),
            _ => None,
        }
    }
    fn noms(d: &Deplacement) -> &[String] {
        &d.images
    }
    fn edition(board: String, slot: Slot<Self>) -> Edit {
        Edit::Image { board, slot }
    }
}

impl Reserviste for Annotation {
    fn reserve(&self) -> &Reserve {
        Annotation::reserve(self)
    }
    fn reserve_mut(&mut self) -> &mut Reserve {
        Annotation::reserve_mut(self)
    }
    fn mesure(&self, champ: &str) -> bool {
        match self {
            Self::Text { .. } | Self::Sticky { .. } => champ == "height",
            Self::Arrow {
                source_id,
                target_id,
                ..
            } => match champ {
                "x" | "y" => source_id.is_some(),
                "x2" | "y2" => target_id.is_some(),
                _ => false,
            },
            Self::Membrane { .. } => false,
        }
    }
    fn liste(b: &Board) -> &[Self] {
        &b.annotations
    }
    fn liste_mut(b: &mut Board) -> &mut [Self] {
        &mut b.annotations
    }
    fn case(edit: &Edit) -> Option<(&str, &Slot<Self>)> {
        match edit {
            Edit::Annotation { board, slot } => Some((board.as_str(), slot)),
            _ => None,
        }
    }
    fn deplaces(edit: &Edit) -> Option<(&str, &[u32])> {
        match edit {
            Edit::Translation {
                board, annotations, ..
            } => Some((board.as_str(), annotations.as_slice())),
            _ => None,
        }
    }
    fn noms(d: &Deplacement) -> &[String] {
        &d.annotations
    }
    fn edition(board: String, slot: Slot<Self>) -> Edit {
        Edit::Annotation { board, slot }
    }
}

// ── Un geste d'un autre se fond ici ─────────────────────────────────────────

/// **Les champs inconnus se fondent un par un, par leur nom** : celui que l'un écrit n'ôte pas celui de l'autre. La règle de
/// chaque champ d'un nœud — ce que le geste a changé l'emporte, le reste demeure.
///
/// Un champ qui tient seul, changé des deux côtés, est un conflit. Un autre n'en est pas un : il décrivait un nœud que l'un des
/// deux a changé, et son sort se décide dans [`tenir_la_reserve`].
pub(super) fn fondre_la_reserve(
    fondue: &mut Reserve,
    [present, avant, apres]: [&Reserve; 3],
    pris: &mut Vec<&'static str>,
) {
    if [present, avant, apres].iter().all(|r| r.est_vide()) {
        return;
    }
    pris.retain(|c| *c != "reserve");
    let de = |r: &Reserve, nom: &str| r.champs().iter().find(|c| c.nom == nom).cloned();
    let mut fondus: Vec<Inconnu> = Vec::new();
    let mut croise = false;
    // Un nom porté par deux des trois passe deux fois, et donne deux fois le même champ : la réserve n'en garde qu'un.
    for c in [present, apres].into_iter().flat_map(Reserve::champs) {
        let (p, a, z) = (de(present, &c.nom), de(avant, &c.nom), de(apres, &c.nom));
        if a == z {
            fondus.extend(p);
            continue;
        }
        croise |= c.garde == Inconnu::SEUL && p != a && p != z;
        fondus.extend(z);
    }
    *fondue = Reserve::de(fondus);
    if croise {
        pris.push("reserve");
    }
}

/// **Ce qui, dans la réserve de `noeud`, n'est plus vrai s'en va** : un champ reste si l'un de ces états le portait tel quel, et
/// que `noeud` est encore ce que cet état disait. Deux mains en même temps — l'une traduit, l'autre corrige — feraient sinon
/// une traduction qui n'est celle de rien.
///
/// Ce n'est pas un conflit, et ne se dit pas : personne n'a perdu ce qu'il a écrit de sa main.
pub(in crate::store) fn tenir_la_reserve<T: Reserviste>(noeud: &mut T, etats: [&T; 2]) {
    if (noeud.reserve().champs().iter()).all(|c| c.garde == Inconnu::SEUL) {
        return;
    }
    let vus = etats.map(|e| (e.reserve(), noeud.meme_contenu(e), noeud.meme_place(e)));
    let tenue = noeud.reserve().sans(|c| {
        c.garde == Inconnu::SEUL
            || (vus.iter())
                .any(|(r, contenu, place)| r.champs().contains(c) && c.tient(*contenu, *place))
    });
    *noeud.reserve_mut() = tenue;
}

/// **Un déplacement ne porte que des noms** : celui qui l'a fait ne savait rien d'un champ qu'un autre écrivait au même instant.
/// Une fois le geste appliqué, chaque nœud qu'il a déplacé perd ce qui tenait à sa place — sauf ce que le geste lui-même a
/// écrit. Rend ce que cela a changé.
pub(super) fn perimer_les_deplaces(geste: &GestePartage, projet: &mut Project) -> Vec<Edit> {
    let mut edits = Vec::new();
    les_deplaces::<BoardImage>(geste, projet, &mut edits);
    les_deplaces::<Annotation>(geste, projet, &mut edits);
    edits
}

fn les_deplaces<T: Reserviste>(geste: &GestePartage, projet: &mut Project, edits: &mut Vec<Edit>) {
    for edition in &geste.editions {
        let EditionPartagee::Deplacement(d) = edition else {
            continue;
        };
        let Some(b) = projet.boards.iter_mut().find(|b| b.id == d.board) else {
            continue;
        };
        for (rang, n) in T::liste_mut(b).iter_mut().enumerate() {
            let tient_a_tout = n.reserve().champs().iter().any(Inconnu::tient_a_tout);
            if !tient_a_tout || !T::noms(d).iter().any(|nom| nom == n.cle()) {
                continue;
            }
            let reste = n
                .reserve()
                .sans(|c| !c.tient_a_tout() || ecrit::<T>(geste, n.cle(), c));
            if reste == *n.reserve() {
                continue;
            }
            let avant = n.clone();
            *n.reserve_mut() = reste;
            edits.push(T::edition(
                d.board.clone(),
                Slot::changed(rang, avant, n.clone()),
            ));
        }
    }
}

/// Ce geste a-t-il lui-même écrit ce champ dans ce nœud ? S'il est encore là, [`tenir_la_reserve`] l'a trouvé vrai.
fn ecrit<T: Reserviste>(geste: &GestePartage, nom: &str, c: &Inconnu) -> bool {
    geste.editions.iter().any(|edition| {
        let EditionPartagee::Telle(e) = edition else {
            return false;
        };
        let apres = T::case(e).and_then(|(_, slot)| slot.after.as_deref());
        apres.is_some_and(|n| n.cle() == nom && n.reserve().champs().contains(c))
    })
}

// ── Un geste se referme ici ─────────────────────────────────────────────────

/// Un nœud dont le geste a rendu un champ faux : son tableau, son rang, et la réserve qui lui reste.
pub(in crate::store) type Perime = (usize, usize, Reserve);

/// Ce qu'un nœud était avant le geste.
struct Depart<'a, T> {
    tableau: &'a str,
    noeud: &'a T,
}

/// **Ce que ces éditions, déjà dans `projet`, ont rendu faux** dans les réserves de cette sorte de nœuds. Ne coûte que la taille
/// du geste (JRN-1) : le document ne se parcourt que si un nœud touché porte un champ qui peut l'être.
pub(in crate::store) fn perimes<T: Reserviste>(edits: &[Edit], projet: &Project) -> Vec<Perime> {
    let mut departs: HashMap<&str, Option<Depart<'_, T>>> = HashMap::new();
    let mut bouges: HashSet<&str> = HashSet::new();
    for (i, edit) in edits.iter().enumerate() {
        if let Some((tableau, slot)) = T::case(edit) {
            let (avant, apres) = (slot.before.as_deref(), slot.after.as_deref());
            let porte = |n: &&T| n.reserve().est_perissable();
            if let Some(noeud) = avant.filter(porte).or(apres.filter(porte)) {
                let depart = || avant.map(|noeud| Depart { tableau, noeud });
                departs.entry(noeud.cle()).or_insert_with(depart);
            }
        }
        if let Some((tableau, rangs)) = T::deplaces(edit) {
            bouges.extend(encore_la::<T>(tableau, rangs, &edits[i + 1..], projet));
        }
    }
    if departs.is_empty() && bouges.is_empty() {
        return Vec::new();
    }
    let mut perimes = Vec::new();
    for (b, tableau) in projet.boards.iter().enumerate() {
        for (rang, n) in T::liste(tableau).iter().enumerate() {
            let (depart, bouge) = (departs.get(n.cle()), bouges.contains(n.cle()));
            // Un nœud que le geste a posé dit ce qu'il a voulu dire : il n'a rien rendu faux.
            let connu = match depart {
                Some(None) => continue,
                Some(Some(d)) => Some(d),
                None if bouge => None,
                None => continue,
            };
            let contenu = connu.is_none_or(|d| n.meme_contenu(d.noeud));
            let ici = connu.is_none_or(|d| d.tableau == tableau.id && n.meme_place(d.noeud));
            let place = ici && !bouge;
            let reste = n.reserve().sans(|c| {
                let ecrit_par_le_geste =
                    connu.is_some_and(|d| !d.noeud.reserve().champs().contains(c));
                !c.est_perissable() || ecrit_par_le_geste || c.tient(contenu, place)
            });
            if reste != *n.reserve() {
                perimes.push((b, rang, reste));
            }
        }
    }
    perimes
}

/// Les nœuds qu'un déplacement a emportés et qui portent un champ périssable, par leur nom. Un déplacement ne garde que des
/// rangs, ceux de son moment : `suite`, les éditions d'après, les a pu décaler.
fn encore_la<'p, T: Reserviste + 'p>(
    tableau: &str,
    rangs: &[u32],
    suite: &[Edit],
    projet: &'p Project,
) -> Vec<&'p str> {
    let Some(b) = projet.boards.iter().find(|b| b.id == tableau) else {
        return Vec::new();
    };
    // Presque toujours vide : ce qui pose ou retire un nœud de cette liste après le déplacement.
    let decalages: Vec<(usize, bool)> = (suite.iter())
        .filter_map(T::case)
        .filter(|(t, slot)| *t == tableau && slot.before.is_some() != slot.after.is_some())
        .map(|(_, slot)| (slot.index, slot.after.is_some()))
        .collect();
    let a_la_fin = |rang: usize| {
        decalages
            .iter()
            .try_fold(rang, |r, &(ou, pose)| match pose {
                true => Some(r + usize::from(ou <= r)),
                false if ou == r => None,
                false => Some(r - usize::from(ou < r)),
            })
    };
    (rangs.iter())
        .filter_map(|&r| T::liste(b).get(a_la_fin(r as usize)?))
        .filter(|n| n.reserve().est_perissable())
        .map(T::cle)
        .collect()
}

#[cfg(test)]
#[path = "reserve_tests.rs"]
pub(in crate::store) mod tests;
