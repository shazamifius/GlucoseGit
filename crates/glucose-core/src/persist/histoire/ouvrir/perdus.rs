//! **Ce que revenir en arrière retirerait aux autres** (🐞 420, fiche 618) : « Restaurer cet état » défait tous les gestes qui ont
//! suivi, ceux de Bob compris, et l'écran doit pouvoir le dire avant le clic.
//!
//! Un geste est perdu si un nœud qu'il touche ne sera plus le même après : un bloc que Bob a posé puis retiré ne fait peur à
//! personne.

use super::parcourir::{nommer_depuis, GesteNomme};
use super::{Auteur, Ouvert};
use crate::store::Touches;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek};

/// **À qui est un geste qui n'est pas de moi**, par le nom qu'il se donne : revenu sous une autre marque, Bob est toujours Bob.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Qui {
    Personne(String),
    /// Une IA, la mienne comprise : rien ne la distingue de celle d'un autre qui porte le même nom.
    Ia(String),
    /// Quelqu'un qui n'a pas dit son nom. Il ne passe pas pour moi.
    Inconnu,
}

impl Qui {
    fn est(a: &Auteur) -> Self {
        match (a.nom.trim(), a.agent) {
            ("", _) => Self::Inconnu,
            (nom, true) => Self::Ia(nom.to_string()),
            (nom, false) => Self::Personne(nom.to_string()),
        }
    }
}

/// **Ce que les autres perdraient** : combien de gestes chacun, et les noms de ce qu'ils y avaient touché.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Perdus {
    pub gestes: BTreeMap<Qui, usize>,
    pub noeuds: BTreeSet<String>,
}

impl Perdus {
    pub fn aucun(&self) -> bool {
        self.gestes.is_empty()
    }

    /// **`dit` annonçait déjà tout cela** : personne de plus, et rien de plus qui change. Un geste de plus dans un bloc déjà
    /// annoncé n'apprend rien à qui a lu la ligne.
    pub fn annonces_par(&self, dit: &Self) -> bool {
        self.noeuds.is_subset(&dit.noeuds) && self.gestes.keys().all(|q| dit.gestes.contains_key(q))
    }
}

/// **Ce que les gestes d'après le `depuis`-ième perdraient aux autres**, si ce retour change `change`
/// ([`Store::ce_que_changerait`](crate::store::Store::ce_que_changerait)). Un auteur que rien ne déclare est la main de ce
/// fichier : la mienne. Rien si l'histoire ne se relit pas.
pub fn perdus_depuis<R: Read + Seek>(
    r: &mut R,
    o: &Ouvert,
    depuis: usize,
    change: &Touches,
) -> Option<Perdus> {
    let mut perdus = Perdus::default();
    let compter = |g: GesteNomme<'_>| {
        let mut touches = Touches::default();
        touches.apprendre(&g.geste);
        let mut communs = touches.communs(change).peekable();
        if let (Some(a), Some(_)) = (o.auteurs.get(&g.auteur), communs.peek()) {
            perdus.noeuds.extend(communs.cloned());
            *perdus.gestes.entry(Qui::est(a)).or_default() += 1;
        }
    };
    nommer_depuis(r, o, depuis, (|a| o.auteurs.contains_key(&a), compter))?;
    Some(perdus)
}

#[cfg(test)]
#[path = "perdus_tests.rs"]
mod tests;
