//! **L'enclos d'une IA** (fiche 554) : une IA branchée sur une seule membrane ne travaille pas dans
//! le document, elle travaille dans un **petit document** qui ne contient que ce qu'elle a le droit de
//! voir. Ce qu'elle y change est jugé, puis refait dans le vrai — en entier, ou pas du tout.
//!
//! # ENCLOS-1 — ce qui est caché n'existe pas
//!
//! Un filtre par outil oublie toujours un champ. Ici l'outil n'a pas le reste : il ne peut ni le dire,
//! ni le compter, ni se tromper dessus. Un nœud caché répond comme un nœud qui n'existe pas. Chaque
//! champ d'un nœud est nommé dans [`masque`] : un champ de plus au modèle ne compile pas tant qu'on n'a
//! pas dit s'il se montre.
//!
//! # ENCLOS-2 — le juge lit ce qui a changé, pas la recette
//!
//! Le petit document d'avant et celui d'après disent tout ce que l'appel a fait, quel que soit l'outil
//! ([`rejouer`]). Le vrai le refait nœud par nœud, dans un geste d'agent (AGENT-1) ; puis le juge en
//! retire un petit document neuf : s'il n'est pas celui que l'IA a laissé, ou si le geste a écrit
//! ailleurs que chez elle, rien ne se fait.
//!
//! # ENCLOS-3 — le vrai a pu bouger
//!
//! Le juge décide sur le vrai, au moment de refaire. Si ce que l'IA voit n'est plus ce qu'elle a vu,
//! l'appel est à recommencer sur un petit document neuf ([`super::agents::Refus::MembraneBouge`]).

mod mains;
mod masque;
mod noms;
mod poses;
mod rejouer;

use super::membranes::Emport;
use super::Store;
use crate::types::{Annotation, Board, Id, Project};
use noms::Noms;
pub use poses::Poses;
use std::collections::HashSet;

/// Le tableau d'un petit document : toujours ce nom, celui du vrai compterait les autres.
pub const ICI: &str = "ici";

/// **Un accès** : où l'IA écrit, et ce qu'elle lit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Acces {
    /// Le tableau de sa membrane.
    pub tableau: Id,
    /// **La membrane où elle écrit**, et ce qu'elle porte.
    pub membrane: Id,
    /// Les autres membranes qu'elle lit, une à une ; sur le même tableau.
    pub lues: Vec<Id>,
    /// **La marque de l'accès** : quelques lettres et chiffres sans sens, devant le nom de chaque nœud
    /// qu'elle pose. Un nom qu'elle choisit ne se heurte ainsi à aucun nom caché ; elle ne la voit pas.
    pub marque: String,
    /// Le nom dont elle signe : ses nœuds à elle se lisent « toi ».
    pub signature: String,
}

/// **Un petit document**, et de quoi juger ce qu'on y aura fait.
#[derive(Debug, Clone)]
pub struct Petit {
    /// Ce sur quoi l'IA travaille.
    pub store: Store,
    /// Ce qu'il était.
    avant: Project,
    noms: Noms,
}

impl Petit {
    /// Le nom, dans le vrai document, d'un nœud qu'elle voit ; aucun s'il n'y est pas.
    pub fn vrai_nom(&self, vu: &str) -> Option<&str> {
        self.noms.vrai(vu).map(String::as_str)
    }
}

impl Store {
    /// **Toutes les membranes du document**, chacune avec son tableau : ce qu'on peut donner à une IA.
    pub fn toutes_les_membranes(&self) -> impl Iterator<Item = (&Id, &Annotation)> {
        let boards = self.project.boards.iter();
        boards.flat_map(|b| {
            let siennes = b
                .annotations
                .iter()
                .filter(|a| super::membranes::est_une_membrane(a));
            siennes.map(move |a| (&b.id, a))
        })
    }

    /// **Ce que ces membranes portent**, elles comprises, sur ce tableau : ce qu'un accès y lit, ou y écrit.
    /// Celles qui n'y sont plus ne portent rien.
    pub fn portes_par(&self, tableau: &str, membranes: &[Id]) -> HashSet<Id> {
        let Some(b) = self.project.boards.iter().find(|b| b.id == tableau) else {
            return HashSet::new();
        };
        let racines: Vec<Id> = (membranes.iter())
            .filter(|m| est_une_membrane(b, m))
            .cloned()
            .collect();
        Emport::de(b, &[], &racines).ids().cloned().collect()
    }

    /// **Le petit document de cet accès**, tel que le vrai est maintenant ; `None` si sa membrane n'est
    /// plus là.
    pub fn petit_document(&self, acces: &Acces) -> Option<Petit> {
        let (vrai, visibles) = ce_qu_elle_voit(&self.project, acces)?;
        let noms = Noms::donner(vrai, &visibles, &acces.marque);
        let mut store = Store::new("");
        store.revoir(masque::projet(&self.project, vrai, &noms, &acces.membrane));
        let avant = store.project.clone();
        store.selected_image_ids = noms.vus(&self.selected_image_ids).collect();
        store.selected_annotation_ids = noms.vus(&self.selected_annotation_ids).collect();
        store.hauteurs_montrees = (self.hauteurs_montrees.iter())
            .filter_map(|(id, h)| Some((noms.vu(id)?.to_string(), *h)))
            .collect();
        let ecrits = self.journal.provenances.get(&acces.tableau);
        store.journal.provenances = mains::sans_noms(ecrits, &noms, &acces.signature);
        Some(Petit { store, avant, noms })
    }
}

/// **Ce que cet accès montre** : ses membranes, ce qu'elles portent — l'appartenance écrite, celle que
/// la main déplace —, et les flèches dont chaque bout est montré. Une flèche qui mène à un autre tableau
/// ne l'est pas.
fn ce_qu_elle_voit<'a>(projet: &'a Project, acces: &Acces) -> Option<(&'a Board, HashSet<Id>)> {
    let vrai = projet.boards.iter().find(|b| b.id == acces.tableau)?;
    if !est_une_membrane(vrai, &acces.membrane) {
        return None;
    }
    let racines: Vec<Id> = (std::iter::once(&acces.membrane).chain(&acces.lues))
        .filter(|m| est_une_membrane(vrai, m))
        .cloned()
        .collect();
    let mut visibles: HashSet<Id> = Emport::de(vrai, &[], &racines).ids().cloned().collect();
    masque::cacher_les_fleches_du_dehors(vrai, &mut visibles);
    Some((vrai, visibles))
}

fn est_une_membrane(b: &Board, id: &str) -> bool {
    b.annotation(id)
        .is_some_and(super::membranes::est_une_membrane)
}

#[cfg(test)]
mod tests;
