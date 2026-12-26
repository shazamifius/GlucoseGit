//! **L'histoire rejouée d'un bout à l'autre**, geste après geste : ce qu'un seul instant du document ne dit pas (qui a poussé
//! qui) s'en tire. Un geste abîmé, ou qui ne se rejoue pas, ne l'arrête pas : elle reprend à l'instantané suivant.

use super::super::{lire_geste_en_notant, lire_instantane};
use super::{enjamber, lire_la_tranche, Ouvert};
use crate::error::CoreResult;
use crate::persist::bytes::Reste;
use crate::store::journal::Edit;
use crate::types::Project;
use std::io::{Read, Seek};

/// Un pas de l'histoire.
pub enum Pas<'a> {
    /// Ces éditions ont mené le document à cet état.
    Geste(&'a Project, &'a [Edit]),
    /// Des gestes manquent : ce qu'on savait d'avant ne se suit plus.
    Trou,
}

/// **Rejoue les `jusqu_a` premiers gestes** de ce fichier, et dit chacun.
pub fn parcourir<R: Read + Seek>(
    r: &mut R,
    o: &Ouvert,
    jusqu_a: usize,
    mut dire: impl FnMut(Pas<'_>),
) -> CoreResult<()> {
    let base = lire_la_tranche(r, o.base)?;
    let mut projet = crate::persist::decode_document_v(&base, o.version_de_la_base)?;
    let (mut reste, mut rang) = (Reste::entier(), 0);
    let fin = jusqu_a.min(o.gestes.len());
    while rang < fin {
        if un_geste(r, o, rang, (&mut projet, &mut reste), &mut dire).is_some() {
            rang += 1;
            continue;
        }
        dire(Pas::Trou);
        let Some(i) = (o.instantanes.iter()).find(|i| i.apres > rang && i.apres <= fin) else {
            break;
        };
        projet = lire_instantane(&lire_la_tranche(r, i.tranche)?)?;
        rang = i.apres;
    }
    Ok(())
}

fn un_geste<R: Read + Seek>(
    r: &mut R,
    o: &Ouvert,
    rang: usize,
    (projet, reste): (&mut Project, &mut Reste),
    dire: &mut impl FnMut(Pas<'_>),
) -> Option<()> {
    enjamber::abime(o, rang).ok()?;
    let contenu = lire_la_tranche(r, o.gestes[rang].tranche).ok()?;
    let g = lire_geste_en_notant(&contenu, &mut projet.ramenes, reste).ok()?;
    g.transaction.apply(projet).then_some(())?;
    dire(Pas::Geste(projet, &g.transaction.edits));
    Some(())
}
