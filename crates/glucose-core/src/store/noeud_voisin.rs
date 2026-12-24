//! **LE NŒUD SUIVANT, LE NŒUD PRÉCÉDENT** (fiche 538) : dans l'ordre de l'arbre des membranes
//! ([`Store::suite_de_lecture`]) — de haut en bas, puis de gauche à droite, ce qu'une membrane
//! contient juste après elle. Au bout, on repart de l'autre bout. Une flèche n'est pas une étape :
//! elle se suit d'un nœud à l'autre (LIEN-2).
//!
//! **D'où l'on part** : du nœud choisi ; de plusieurs, le dernier pour « suivant », le premier pour
//! « précédent ». Rien de choisi — ou une flèche seule —, de ce qu'on regarde : le premier nœud que
//! l'écran montre, ou le dernier. Repartir du début du tableau emmènerait loin de ce qu'on lisait.
//!
//! **Entré dans une membrane** (FOCUS-1), on n'en sort pas : la suite est ce qu'elle contient.

use super::arbre::NoeudLu;
use super::{Store, Voisine};

impl Store {
    /// **Le nœud voisin** de celui qui est choisi, sur le tableau ouvert ; `None` s'il n'y a rien à
    /// lire. `se_voit` dit si l'écran montre un nœud : il n'est demandé que lorsque rien n'est choisi.
    pub fn noeud_voisin(
        &self,
        vers: Voisine,
        se_voit: impl Fn(&NoeudLu<'_>) -> bool,
    ) -> Option<NoeudLu<'_>> {
        let suite = self.suite_de_lecture(&self.project.active_board_id, self.focus.as_deref());
        let dernier = suite.len().checked_sub(1)?;
        let choisi = |n: &NoeudLu<'_>| self.est_choisi(n.id);
        let rang = match vers {
            Voisine::Suivante => match suite.iter().rposition(choisi) {
                Some(r) => (r + 1) % suite.len(),
                None => suite.iter().position(se_voit).unwrap_or(0),
            },
            Voisine::Precedente => match suite.iter().position(choisi) {
                Some(r) => r.checked_sub(1).unwrap_or(dernier),
                None => suite.iter().rposition(se_voit).unwrap_or(dernier),
            },
        };
        suite.get(rang).copied()
    }
}

#[cfg(test)]
mod tests;
