//! **Les domaines d'un document qu'on importe** (fiche 504) : lesquels sont déjà d'ici.
//!
//! La règle du 7/11/2026 (DOM-4, DOM-5, fiche 88), au moment où deux documents se rencontrent :
//!
//! * **la même identité de naissance** : le même sujet, réuni sans question, même renommé depuis ;
//! * **le même nom, deux naissances** : rien ne se réunit en silence. L'import est refusé en entier
//!   et rend ces noms ; qui l'a demandé, humain ou IA, répond pour chacun ([`Sujet`]) ;
//! * **sinon** il entre, avec son identité : le même document importé deux fois ne la double pas.
//!
//! Un domaine **sans naissance** (un canevas qu'un autre a écrit ne porte que des noms) naît ici.

use crate::error::CoreError;
use crate::store::domains::{cle_de_domaine, lignee_de, nom_propre, sans_naissance};
use crate::store::Store;
use crate::types::{Domain, DomainAssignment, Id};
use std::collections::HashMap;

/// **Ce qu'on a répondu d'un nom en double.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sujet {
    /// C'est le même sujet : ce qui le porte rejoint le domaine d'ici.
    LeMeme,
    /// C'en est un autre, sous ce nom précisé.
    Autre(String),
}

/// **Les réponses**, par identifiant du domaine dans le document importé ; et l'instant du geste, que
/// le noyau ne lit jamais lui-même : un domaine y naît, un nom précisé en prend la date.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reponses {
    pub instant: i64,
    pub sujets: HashMap<Id, Sujet>,
}

/// **Un nom qui attend une réponse** : le domaine du document importé, et pourquoi le nom précisé
/// qu'on lui a donné ne va pas, s'il y en a un.
#[derive(Debug, Clone, PartialEq)]
pub struct Homonyme {
    pub id: Id,
    pub nom: String,
    pub refus: Option<CoreError>,
}

/// Ce que devient un domaine du document importé.
#[derive(Debug, PartialEq)]
pub(in crate::store) enum Accueil {
    /// Il est déjà ici, sous cet identifiant.
    Rejoint(Id),
    Entre(Domain),
}

impl Store {
    /// **Les noms à régler avant d'importer ces domaines**, une fois ces réponses données.
    pub fn homonymes_a_l_import(&self, domaines: &[Domain], r: &Reponses) -> Vec<Homonyme> {
        self.accueillir(domaines, r).err().unwrap_or_default()
    }

    /// Le sort de chaque domaine, dans leur ordre — ou les noms qui attendent une réponse.
    pub(in crate::store) fn accueillir(
        &self,
        domaines: &[Domain],
        r: &Reponses,
    ) -> Result<Vec<Accueil>, Vec<Homonyme>> {
        let mut ici = self.project.domains.clone();
        let (mut sorts, mut attendent) = (Vec::new(), Vec::new());
        for d in domaines {
            let ne = !sans_naissance(d);
            let lignee = lignee_de(d);
            if let Some(meme) = ici.iter().find(|x| ne && lignee_de(x) == lignee) {
                sorts.push(Accueil::Rejoint(meme.id.clone()));
                continue;
            }
            let entrant = match (porteur(&ici, &d.name), r.sujets.get(&d.id)) {
                (None, _) => Ok(d.clone()),
                (Some(x), Some(Sujet::LeMeme)) => {
                    sorts.push(Accueil::Rejoint(x.id.clone()));
                    continue;
                }
                (Some(_), Some(Sujet::Autre(nom))) => {
                    let autres = domaines.iter().filter(|x| x.id != d.id);
                    precise(d, nom, ici.iter().chain(autres), r.instant).map_err(Some)
                }
                (Some(_), None) => Err(None),
            };
            match entrant {
                Ok(mut entrant) => {
                    entrant.id = match ne {
                        true => lignee,
                        false => naissance(&ici, &mut entrant, r.instant),
                    };
                    ici.push(entrant.clone());
                    sorts.push(Accueil::Entre(entrant));
                }
                Err(refus) => attendent.push(Homonyme {
                    id: d.id.clone(),
                    nom: d.name.clone(),
                    refus,
                }),
            }
        }
        match attendent.is_empty() {
            true => Ok(sorts),
            false => Err(attendent),
        }
    }
}

/// Celui de ces domaines qui porte déjà ce nom. Un domaine sans nom, d'un document ancien, n'est
/// l'homonyme de personne.
fn porteur<'a>(domaines: &'a [Domain], nom: &str) -> Option<&'a Domain> {
    let cle = cle_de_domaine(nom);
    let mut memes = domaines.iter().filter(|x| cle_de_domaine(&x.name) == cle);
    memes.next().filter(|_| !cle.is_empty())
}

/// Ce domaine sous le nom qu'on lui précise, si aucun de `pris` ne le porte.
fn precise<'a>(
    d: &Domain,
    nom: &str,
    mut pris: impl Iterator<Item = &'a Domain>,
    instant: i64,
) -> Result<Domain, CoreError> {
    let cle = cle_de_domaine(nom);
    if cle.is_empty() {
        return Err(CoreError::NomDeDomaineVide);
    }
    if let Some(x) = pris.find(|x| cle_de_domaine(&x.name) == cle) {
        return Err(CoreError::NomDeDomainePris(x.name.clone()));
    }
    Ok(Domain {
        name: nom_propre(nom),
        defini_a: instant,
        ..d.clone()
    })
}

/// **Il naît ici** : son nom et le premier instant libre (DOM-5).
fn naissance(ici: &[Domain], d: &mut Domain, instant: i64) -> Id {
    let cle = cle_de_domaine(&d.name);
    let libre = |i: &i64| !ici.iter().any(|x| x.id == format!("{cle}@{i}"));
    d.defini_a = (instant..).find(libre).unwrap_or(instant);
    format!("{cle}@{}", d.defini_a)
}

/// **Un nœud qui portait deux domaines devenus un seul le porte une fois**, au plus fort des deux
/// poids ; et chaque liste suit l'ordre du catalogue (DOM-2).
pub(in crate::store) fn ranger(portes: &mut Vec<DomainAssignment>, catalogue: &[Id]) {
    let rang = |d: &DomainAssignment| catalogue.iter().position(|id| *id == d.domain_id);
    portes.sort_by(|a, b| {
        let poids = b.weight.total_cmp(&a.weight);
        rang(a).cmp(&rang(b)).then(poids)
    });
    portes.dedup_by(|suivant, garde| suivant.domain_id == garde.domain_id);
}

#[cfg(test)]
mod tests;
