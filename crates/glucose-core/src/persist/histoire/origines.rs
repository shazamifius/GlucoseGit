//! **D'où viennent des mots collés** (fiche 561 § 2) : « ces mots-là sont de Claude (claude.ai) ».
//!
//! Une copie se reconnaît à ses mots exacts, mais seulement là où l'original a été écrit. Collé dans un autre document, un
//! texte y arrivait par la main de qui colle, et ses mots passaient pour les siens. Cette entrée les suit : elle s'écrit
//! avant le geste qui colle, et le lot copié la porte aussi.
//!
//! Facultative (PERSIST-5) : une version d'avant l'enjambe, ne marque rien, et la recopie quand elle allège. Elle ne garde
//! pas les mots, seulement leur empreinte ; ils sont dans le geste.

use super::super::bytes::{Reader, Writer};
use super::{contenu_auteur, lire_auteur};
use crate::error::CoreResult;
use crate::store::journal::Origine;

/// Le contenu d'une entrée : l'empreinte des mots, puis la main qui les a écrits.
pub fn contenu_origine(o: &Origine) -> Vec<u8> {
    let mut w = Writer::new();
    w.u64(o.mots);
    w.raw(&contenu_auteur(&o.auteur));
    w.into_bytes()
}

pub(super) fn lire(r: &mut Reader<'_>) -> CoreResult<Origine> {
    Ok(Origine {
        mots: r.u64()?,
        auteur: lire_auteur(r)?,
    })
}
