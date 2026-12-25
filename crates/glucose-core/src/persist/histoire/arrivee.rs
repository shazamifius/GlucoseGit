//! **Quand on est arrivé dans le canevas d'un autre.** Son passé s'est rejoué ici d'un coup : chaque geste d'avant porte l'heure
//! où il s'est écrit dans ce fichier, et non celle où il s'est fait. Tous sont datés de cet instant au plus tard : il suffit à
//! les reconnaître, sans compter les gestes, dont le nombre changerait si le fichier se récrivait un jour autrement.
//!
//! L'entrée s'écrit une fois, quand la salle a tout donné. Elle est facultative (PERSIST-5) : une version d'avant l'enjambe,
//! et la recopie quand elle allège.

use super::super::bytes::{Reader, Writer};
use crate::error::CoreResult;

/// Le contenu d'une entrée d'arrivée : son instant, en millisecondes Unix.
pub fn contenu_arrivee(instant: i64) -> Vec<u8> {
    let mut w = Writer::new();
    w.i64(instant);
    w.into_bytes()
}

pub(super) fn lire(r: &mut Reader<'_>) -> CoreResult<i64> {
    r.i64()
}
