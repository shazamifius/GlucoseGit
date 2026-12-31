//! **La réserve d'un nœud, en octets** (RESERVE-1, schéma v17) : une longueur, puis ses champs. Un lecteur qui ne s'en sert pas
//! l'enjambe d'un pas. Vide, c'est une longueur nulle, et elle ne fait monter aucun schéma.

use super::bytes::{Reader, Writer};
use super::RESERVE_DEPUIS;
use crate::error::{CoreError, CoreResult};
use crate::types::{Inconnu, Reserve};

pub fn write_reserve(w: &mut Writer, reserve: &Reserve) {
    w.depuis(RESERVE_DEPUIS, !reserve.est_vide(), |w| {
        if reserve.est_vide() {
            return w.count(0);
        }
        let mut dedans = Writer::new();
        dedans.seq(reserve.champs(), |w, c| {
            let Inconnu { nom, garde, valeur } = c;
            w.text(nom);
            w.u8(*garde);
            w.blob(valeur);
        });
        w.blob(dedans.octets());
    });
}

pub fn read_reserve(r: &mut Reader<'_>, version: u16) -> CoreResult<Reserve> {
    if version < RESERVE_DEPUIS {
        return Ok(Reserve::default());
    }
    let longueur = r.count()?;
    if longueur == 0 {
        return Ok(Reserve::default());
    }
    let mut dedans = Reader::new(r.take(longueur)?);
    let champs = dedans.seq(|r| {
        Ok(Inconnu {
            nom: r.text()?,
            garde: r.u8()?,
            valeur: r.blob()?,
        })
    })?;
    dedans.finish()?;
    Reserve::lue(champs).ok_or_else(|| {
        CoreError::DeserializationError(
            "la réserve d'un nœud n'est pas rangée par nom : le document est corrompu".into(),
        )
    })
}

#[cfg(test)]
#[path = "reserve_tests.rs"]
mod tests;
