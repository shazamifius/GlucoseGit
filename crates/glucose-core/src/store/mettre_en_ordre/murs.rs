//! **Ce qui est verrouillé ne bouge pas, et le reste s'en arrange** (ORDRE-3, fiche 596).
//!
//! **Chaque photo verrouillée est un mur à elle seule.** Elles n'en faisaient qu'un, grand comme la boîte qui les entourait
//! toutes : deux photos aux deux bouts d'un tableau empêchaient tout de se ranger entre elles.
//!
//! * Ce qui est posé sur elle, sa légende, ou relié à elle par un schéma reste avec elle.
//! * Un fil qui en tient une se met en colonne autour d'elle, à sa hauteur. Il reste comme il est s'il en tient deux que la même
//!   colonne ne peut pas aligner, ou si sa colonne en couvrirait une autre.
//! * Le plus grand mur sert de repère, comme le plus grand bloc quand rien n'est verrouillé. Les autres se contournent.
//!
//! Une membrane qui porte une photo verrouillée reste comme elle est, tout entière.

use super::arbre::Arbre;
use super::plan::{Bloc, Plan};
use crate::geometry::{Rect, RIEN};
use crate::membrane_space::MARGE_DE_MEMBRANE as MARGE;
use std::collections::HashSet;

/// Des nœuds qui ne se rangent pas : chacun, et sa boîte.
type Groupe = Vec<(usize, Rect)>;

/// **Le tableau autour de ce qui est verrouillé.**
pub(super) struct Murs {
    /// Ce qui se place.
    pub(super) libres: Vec<Bloc>,
    /// Ce qui reste exactement où il est.
    pub(super) fixes: Vec<Groupe>,
    /// Les fils en colonne autour de leur photo, à leur place neuve.
    pub(super) colonnes: Vec<Groupe>,
}

impl Murs {
    pub(super) fn retenus(&self) -> HashSet<usize> {
        self.fixes.iter().flatten().map(|m| m.0).collect()
    }
}

/// Où un fil se met en colonne pour que ses photos verrouillées restent où elles sont ; rien si elles ne s'y alignent pas.
pub(super) fn colonne_tenue(arbre: &Arbre<'_>, bloc: &Bloc) -> Option<Groupe> {
    let mut coins = (bloc.membres.iter())
        .filter(|(i, _)| arbre.noeuds[*i].mur)
        .map(|(i, (dx, dy))| {
            let b = arbre.noeuds[*i].boite;
            (b.left - dx, b.top - dy)
        });
    let (x, y) = coins.next()?;
    if coins.any(|c| (c.0 - x).abs() > RIEN || (c.1 - y).abs() > RIEN) {
        return None;
    }
    let place = |(i, (dx, dy)): &(usize, (f64, f64))| {
        let b = arbre.noeuds[*i].boite;
        (*i, Rect::new(x + dx, y + dy, b.width, b.height))
    };
    Some(bloc.membres.iter().map(place).collect())
}

impl Plan<'_> {
    /// **Qui reste, qui se place.** `colonnes` : les fils qui tiendraient autour de leur photo. L'un d'eux couvrirait un mur :
    /// son rang, et il faut recommencer sans lui.
    pub(super) fn autour_des_murs(
        &self,
        blocs: Vec<Bloc>,
        colonnes: Vec<Groupe>,
    ) -> Result<Murs, usize> {
        let mur = |i: usize| self.arbre.noeuds[i].mur;
        let en_place = |b: &Bloc| -> Groupe {
            (b.membres
                .iter()
                .map(|(i, _)| (*i, self.arbre.noeuds[*i].boite)))
            .collect()
        };
        let (tiennent, mut libres): (Vec<Bloc>, Vec<Bloc>) =
            (blocs.into_iter()).partition(|b| b.membres.iter().any(|(i, _)| mur(*i)));
        let mut fixes: Vec<Groupe> = tiennent.iter().map(en_place).collect();
        // Ce qui est posé sur un nœud qui ne bouge pas ne bouge pas non plus : l'en ôter le découvrirait.
        let photos = (colonnes.iter().flatten()).filter(|(i, _)| mur(*i));
        let mut immobiles: Vec<Rect> = (fixes.iter().flatten().chain(photos))
            .map(|(i, _)| self.arbre.encre(*i))
            .collect();
        loop {
            let dessus = |b: &Bloc| {
                let mut encres = b.membres.iter().map(|(i, _)| self.arbre.encre(*i));
                encres.any(|e| immobiles.iter().any(|r| r.overlaps(e)))
            };
            let (poses, autres): (Vec<Bloc>, Vec<Bloc>) = libres.into_iter().partition(dessus);
            libres = autres;
            if poses.is_empty() {
                break;
            }
            let groupes: Vec<Groupe> = poses.iter().map(en_place).collect();
            // Seuls les derniers arrivés peuvent en retenir d'autres.
            immobiles = (groupes.iter().flatten())
                .map(|(i, _)| self.arbre.encre(*i))
                .collect();
            fixes.extend(groupes);
        }
        let fixees: Vec<Rect> = (fixes.iter().flatten())
            .map(|(i, _)| self.arbre.encre(*i))
            .collect();
        for (k, c) in colonnes.iter().enumerate() {
            let avant = colonnes[..k].iter().flatten().map(|m| m.1);
            let mut autres = fixees.iter().copied().chain(avant);
            if autres.any(|r| c.iter().any(|(_, b)| b.overlaps(r))) {
                return Err(k);
            }
        }
        Ok(Murs {
            libres,
            fixes,
            colonnes,
        })
    }

    /// Ce que les blocs contournent : chaque nœud qui ne bouge pas, et l'air qu'il demande.
    pub(super) fn a_contourner(&self, fixes: &[Groupe], colonnes: &[Groupe]) -> Vec<(Rect, f64)> {
        let fixes = (fixes.iter().flatten()).map(|(i, _)| (self.arbre.encre(*i), MARGE));
        // Deux fils côte à côte ne se lisent pas comme un seul.
        let colonnes = (colonnes.iter().flatten()).map(|(_, b)| (*b, 2.0 * MARGE));
        fixes.chain(colonnes).collect()
    }
}

#[cfg(test)]
#[path = "murs_tests.rs"]
mod tests;
