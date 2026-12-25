//! **La largeur de chaque rideau, telle qu'on l'a tirée ici** : une façon de regarder, comme la caméra ([`super::vue`]).
//!
//! Elle suit le fichier, jamais la salle d'un canevas partagé : chacun la sienne. Son entrée est facultative (PERSIST-5) :
//! une version d'avant l'enjambe, ouvre le document, montre la largeur que dit la fiche du rideau, et la recopie quand elle
//! allège. Chaque entrée les dit toutes ; la dernière vaut. Un instantané ne les porte pas : elles se relisent où qu'elles soient.

use super::super::bytes::{Reader, Writer};
use crate::error::CoreResult;
use std::collections::BTreeMap;

/// Pour chaque membrane, par son identifiant : la part de l'écran que prennent ses rideaux. Celle d'une membrane effacée
/// reste : rendue, elle la retrouve.
pub type Largeurs = BTreeMap<String, f64>;

/// Le contenu d'une entrée de largeurs.
pub fn contenu_largeurs(largeurs: &Largeurs) -> Vec<u8> {
    let mut w = Writer::new();
    let toutes: Vec<_> = largeurs.iter().collect();
    w.seq(&toutes, |ww, (membrane, part)| {
        ww.text(membrane);
        ww.f64(**part);
    });
    w.into_bytes()
}

pub(super) fn lire(r: &mut Reader<'_>) -> CoreResult<Largeurs> {
    let toutes = r.seq(|rr| Ok((rr.text()?, rr.f64()?)))?;
    Ok(toutes.into_iter().collect())
}
