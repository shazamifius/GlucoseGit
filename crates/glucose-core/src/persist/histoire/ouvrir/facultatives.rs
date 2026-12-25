//! **Les entrées facultatives** (PERSIST-5) : aucune ne change le document. Qui a fait un geste, ce qu'on en a écrit, la
//! largeur qu'on donne à un rideau, le nom d'une photo, d'où viennent des mots collés, le jour où l'on est arrivé.

use super::super::{
    arrivee, largeurs, lire_auteur, lire_note, lire_retrait, nature, noms, origines,
};
use super::Ouvert;
use crate::error::CoreResult;
use crate::persist::bytes::Reader;

/// Range une entrée facultative. Celle qu'on ne connaît pas s'enjambe : sa chaîne est vérifiée, et ce qu'elle dit ne change
/// pas le document.
pub(super) fn ranger(o: &mut Ouvert, n: u8, contenu: &[u8]) -> CoreResult<()> {
    let r = &mut Reader::new(contenu);
    match n {
        nature::AUTEUR => {
            let auteur = lire_auteur(r)?;
            o.auteurs.insert(auteur.id, auteur);
        }
        nature::NOTE => o.notes.push(lire_note(r)?),
        nature::RETRAIT => {
            let retrait = lire_retrait(r)?;
            if retrait.retire {
                o.retires.insert(retrait.note);
            } else {
                o.retires.remove(&retrait.note);
            }
        }
        nature::LARGEURS => o.largeurs = largeurs::lire(r)?,
        nature::NOM => {
            let (cle, nom) = noms::lire(r)?;
            o.noms.retenir(&cle, &nom);
        }
        nature::ORIGINE => o.provenances.apprendre(origines::lire(r)?),
        // On n'arrive qu'une fois : la première vaut.
        nature::ARRIVEE => {
            let instant = arrivee::lire(r)?;
            o.arrivee.get_or_insert(instant);
        }
        _ => {}
    }
    Ok(())
}
