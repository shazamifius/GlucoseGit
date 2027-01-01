//! **Revenir en arrière dans l'histoire** : l'état d'alors, pour le montrer ; les gestes qui ont suivi, retournés, pour y revenir
//! (HISTOIRE-3).

use super::super::super::decode_document_v;
use super::super::{lire_geste_en_notant, lire_geste_tel_quel, lire_instantane};
use super::{enjamber, lire_la_tranche, Ouvert};
use crate::error::{CoreError, CoreResult};
use crate::monde::Ramenes;
use crate::persist::bytes::{Reader, Reste};
use crate::store::journal::Transaction;
use crate::types::Project;
use std::io::{Read, Seek};

/// **L'état du document après ses `k` premiers gestes** — ce que la Time Machine montre.
///
/// Il part du dernier instantané qui précède le geste `k` (ou de la base), et rejoue ce qui
/// sépare les deux : jamais plus que le poids d'un instantané, par la règle qui les pose.
/// Les vues ne sont pas rejouées : on regarde le passé depuis là où l'on est.
pub fn etat_au_geste<R: Read + Seek>(r: &mut R, o: &Ouvert, k: usize) -> CoreResult<Project> {
    let k = k.min(o.gestes.len());
    let depart = o.instantanes.iter().rev().find(|i| i.apres <= k);
    let (mut projet, premier) = match depart {
        Some(i) => (lire_instantane(&lire_la_tranche(r, i.tranche)?)?, i.apres),
        None => (
            decode_document_v(&lire_la_tranche(r, o.base)?, o.version_de_la_base)?,
            0,
        ),
    };
    let mut reste = Reste::entier();
    for (rang, repere) in o.gestes.iter().enumerate().take(k).skip(premier) {
        enjamber::abime(&o.abimees, rang)?;
        let contenu = lire_la_tranche(r, repere.tranche)?;
        let g = lire_geste_en_notant(&contenu, &mut projet.ramenes, &mut reste)?;
        if !g.transaction.apply(&mut projet) {
            return Err(CoreError::DeserializationError(
                "un geste de l'histoire ne se rejoue pas : ce point du passé est inaccessible"
                    .to_string(),
            ));
        }
    }
    Ok(projet)
}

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
        enjamber::abime(&o.abimees, rang)?;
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
