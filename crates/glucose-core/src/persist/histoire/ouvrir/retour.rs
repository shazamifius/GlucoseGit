//! **Revenir en arrière dans l'histoire** (HISTOIRE-3) : les gestes qui ont suivi, retournés.

use super::super::lire_geste_tel_quel;
use super::{enjamber, lire_la_tranche, Ouvert};
use crate::error::CoreResult;
use crate::monde::Ramenes;
use crate::persist::bytes::{Reader, Reste};
use crate::store::journal::Transaction;
use std::io::{Read, Seek};

/// **Le geste qui ramène l'état présent à celui d'après les `k` premiers gestes** : les gestes
/// qui ont suivi, chacun retourné, du plus récent au plus ancien. Rien n'est recalculé —
/// chaque geste porte son avant et son après, et c'est exactement ce qu'il faut pour
/// revenir. Rend aussi ce que la lecture a ramené dans le monde : l'appelant le dit
/// (`Store::laisser_a_dire`).
pub fn retour_au_geste<R: Read + Seek>(
    r: &mut R,
    o: &Ouvert,
    k: usize,
) -> CoreResult<(Transaction, Ramenes)> {
    let mut retour = Transaction::default();
    let mut reste = Reste::entier();
    for (rang, repere) in o.gestes.iter().enumerate().skip(k).rev() {
        enjamber::abime(o, rang)?;
        let contenu = lire_la_tranche(r, repere.tranche)?;
        let mut lecture = Reader::avec(&contenu, reste);
        let g = lire_geste_tel_quel(&mut lecture)?;
        reste = lecture.reste();
        retour.edits.extend(g.transaction.inverse().edits);
    }
    // Ramené une fois retourné : le dernier état lu est celui où l'on revient, et lui seul se dit.
    let mut notes = Ramenes::default();
    retour.ramener(&mut notes);
    Ok((retour, notes))
}
