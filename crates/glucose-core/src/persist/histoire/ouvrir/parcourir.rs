//! **L'histoire rejouée d'un bout à l'autre**, geste après geste : ce qu'un seul instant du document ne dit pas (qui a poussé
//! qui) s'en tire. Un geste abîmé, ou qui ne se rejoue pas, ne l'arrête pas : elle reprend à l'instantané suivant.

use super::super::{lire_geste_en_notant, lire_instantane};
use super::{enjamber, lire_la_tranche, Abimee, Instantane, Ouvert, Repere, Tranche};
use crate::error::CoreResult;
use crate::persist::bytes::Reste;
use crate::store::journal::partage::GestePartage;
use crate::store::journal::{Edit, Transaction};
use crate::store::Touches;
use crate::types::Project;
use std::io::{Read, Seek};

/// **De quoi rejouer l'histoire sans rouvrir le fichier** : où est chaque geste, et d'où partir. Un document déjà lu n'a pas à se
/// relire en entier pour cela (fiche 720).
#[derive(Debug, Clone)]
pub struct Reperes {
    gestes: Vec<Repere>,
    instantanes: Vec<Instantane>,
    abimees: Vec<Abimee>,
    base: Tranche,
    version_de_la_base: u16,
}

impl From<&Ouvert> for Reperes {
    fn from(o: &Ouvert) -> Self {
        Self {
            gestes: o.gestes.clone(),
            instantanes: o.instantanes.clone(),
            abimees: o.abimees.clone(),
            base: o.base,
            version_de_la_base: o.version_de_la_base,
        }
    }
}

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
    o: &Reperes,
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
    o: &Reperes,
    rang: usize,
    (projet, reste): (&mut Project, &mut Reste),
    dire: &mut impl FnMut(Pas<'_>),
) -> Option<()> {
    enjamber::abime(&o.abimees, rang).ok()?;
    let contenu = lire_la_tranche(r, o.gestes[rang].tranche).ok()?;
    let g = lire_geste_en_notant(&contenu, &mut projet.ramenes, reste).ok()?;
    g.transaction.apply(projet).then_some(())?;
    dire(Pas::Geste(projet, &g.transaction.edits));
    Some(())
}

/// **Ce que les gestes d'après le `depuis`-ième ont touché** (🐞 417). Rien si l'un d'eux ne se lit pas, ou déplace des nœuds
/// qu'on ne sait plus nommer : au retour, tout ce qui diffère passe alors pour un travail.
///
/// Un déplacement ne garde que des rangs, ceux du document où il s'est fait. Un instantané dit ce qu'était ce document, même
/// quand aucun geste n'y mène : on repart de lui.
pub fn touches_depuis<R: Read + Seek>(r: &mut R, o: &Ouvert, depuis: usize) -> Option<Touches> {
    let mut touches = Touches::default();
    nommer_depuis(r, o, depuis, (|_| true, |g| touches.apprendre(&g.geste)))?;
    Some(touches)
}

/// Un geste, nommé comme il partirait, et l'état du document après lui, s'il se rejoue.
pub(super) struct GesteNomme<'a> {
    pub rang: usize,
    pub auteur: u64,
    pub geste: GestePartage,
    pub projet: Option<&'a Project>,
}

/// **Les gestes d'après le `depuis`-ième, nommés un par un** : ceux dont l'auteur est `voulu` se disent. Rien si l'un
/// d'eux ne se lit pas ou ne se nomme pas.
pub(super) fn nommer_depuis<R: Read + Seek>(
    r: &mut R,
    o: &Ouvert,
    depuis: usize,
    (voulu, mut dire): (impl Fn(u64) -> bool, impl FnMut(GesteNomme<'_>)),
) -> Option<()> {
    if depuis >= o.gestes.len() {
        return (depuis == o.gestes.len()).then_some(());
    }
    let mut projet = super::etat_au_geste(r, o, depuis).ok();
    let mut reste = Reste::entier();
    for rang in depuis..o.gestes.len() {
        if let Some(i) = o.instantanes.iter().rev().find(|i| i.apres == rang) {
            let lu = lire_la_tranche(r, i.tranche).and_then(|c| lire_instantane(&c));
            projet = lu.ok();
        }
        enjamber::abime(&o.abimees, rang).ok()?;
        let contenu = lire_la_tranche(r, o.gestes[rang].tranche).ok()?;
        let mut ramenes = Default::default();
        let transaction: Transaction = lire_geste_en_notant(&contenu, &mut ramenes, &mut reste)
            .ok()?
            .transaction;
        projet = projet.and_then(|mut p| transaction.apply(&mut p).then_some(p));
        let auteur = o.gestes[rang].auteur;
        if !voulu(auteur) {
            continue;
        }
        let geste = match &projet {
            Some(p) => transaction.a_partager(p),
            None if transaction.deplace() => return None,
            None => transaction.a_partager(&Project::new("")),
        };
        dire(GesteNomme {
            rang,
            auteur,
            geste,
            projet: projet.as_ref(),
        });
    }
    Some(())
}
