//! **LENTILLE-1 — ce que les lentilles laissent voir d'un nœud** (fiche 115).
//!
//! Une lentille change ce qu'on regarde, jamais le document ni le journal — comme la caméra :
//! la **frise chronologique** garde une période (`timeline::presence`, ESTOMPE-1), **le domaine
//! regardé** garde ce qui lui appartient (DOMAINE-1). Ce qu'une lentille écarte ne se cache pas, il
//! pâlit — jusqu'à [`ESTOMPE`] et jamais en dessous (VISION § 2, *rien ne se cache* ; la « vitrine »
//! de Kumu fait de même : ce qui n'est pas choisi s'estompe au lieu de disparaître).
//!
//! * **Le domaine regardé est gradué par l'appartenance** : un nœud porte chaque domaine avec un
//!   poids, de 0 à 1 ; sa présence va de [`ESTOMPE`] (il ne le porte pas) à 1 (il le porte
//!   pleinement), en ligne droite. C'est une demande du 9/11 sur les membranes — *l'opacité dit
//!   l'appartenance* : un sujet qui entre pile dans sa matière est opaque, un sujet qui en dérive
//!   plus transparent. Aucun seuil : Tauri ne comptait un domaine qu'au-delà d'un poids de 0,1.
//! * **Un domaine posé sur une membrane vaut pour tout ce qu'elle contient** (DOM-6, 🐞 544), ici comme
//!   dans ce qu'une IA lit : un nœud qui ne le porte pas prend le poids que lui donne sa membrane, la
//!   plus proche d'abord ([`Donne`]).
//! * **Un mot allumé garde les nœuds qui le portent** (ALLUME-1, fiche 714) : eux entiers, les autres à
//!   [`PALI`]. Un mot y est ou n'y est pas : rien entre les deux.
//! * **Deux lentilles se combinent par le minimum** — le « et » de la logique floue. Un nœud que
//!   les deux écartent reste à [`ESTOMPE`] ; leur produit l'aurait mis à 1,4 % : caché.
//! * **Une relation** — une flèche — suit ce qui lui appartient en propre (sa date, le domaine
//!   regardé si elle le porte), sinon ce qu'elle relie : le moins présent de ses deux bouts
//!   (ESTOMPE-2). Un bout libre ne retire rien.

use crate::membrane_space::meres_d_abord;
use crate::timeline::{self, TemporalFilter, ESTOMPE};
use crate::types::{Annotation, Board, BoardImage, DomainAssignment, Id, TemporalAnchor};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// **Les lentilles posées** : la période que la frise garde, le domaine regardé.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lentilles<'a> {
    pub periode: Option<TemporalFilter>,
    pub domaine: Option<Domaine<'a>>,
    pub allumes: Option<&'a Allumes>,
}

/// **Ce qu'un mot allumé laisse à ce qui ne le porte pas** : plus que l'[`ESTOMPE`] de la frise, parce que
/// trois textes sur quatre cents doivent se voir au milieu des autres, et pas au milieu du vide. Un nombre
/// de ressenti (fiche 707) : à juger à l'écran.
pub const PALI: f32 = 0.38;

/// **Les nœuds qu'un mot allume**, et leur numéro : deux allumages n'ont jamais le même, et ce qui garde
/// une image du tableau se règle sur lui sans comparer les listes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Allumes {
    numero: u64,
    noeuds: HashSet<Id>,
}

impl Allumes {
    pub(crate) fn nouveaux(numero: u64, noeuds: HashSet<Id>) -> Self {
        Self { numero, noeuds }
    }

    pub fn numero(&self) -> u64 {
        self.numero
    }

    /// Combien, dans tout le document.
    pub fn nombre(&self) -> usize {
        self.noeuds.len()
    }

    /// Ce nœud porte-t-il le mot ?
    pub fn porte(&self, id: &str) -> bool {
        self.noeuds.contains(id)
    }

    fn presence(&self, id: &str) -> f32 {
        if self.porte(id) {
            1.0
        } else {
            PALI
        }
    }
}

/// **Le domaine regardé**, et ce que les membranes en donnent.
#[derive(Debug, Clone, PartialEq)]
pub struct Domaine<'a> {
    pub id: &'a str,
    pub donne: Arc<Donne>,
}

/// **Ce que chaque membrane donne d'un domaine à ce qu'elle contient** (DOM-6) : le poids qu'elle porte,
/// sinon celui que lui donne la sienne. Celles qui n'en donnent rien n'y sont pas.
pub type Donne = HashMap<Id, f64>;

/// Ce que les membranes donnent du domaine regardé, gardé d'une image à l'autre tant que ni lui ni le
/// document ne changent.
#[derive(Debug, Clone, Default)]
pub(crate) struct Gardee {
    version: u64,
    de: Id,
    donne: Arc<Donne>,
}

impl Gardee {
    /// Ce que les membranes de ces tableaux donnent de ce domaine, à cette version du document.
    pub(crate) fn pour(&mut self, boards: &[Board], version: u64, domaine: &str) -> Arc<Donne> {
        if (self.version, self.de.as_str()) != (version, domaine) {
            *self = Self {
                version,
                de: domaine.to_string(),
                donne: Arc::new(ce_que_les_membranes_donnent(boards, domaine)),
            };
        }
        Arc::clone(&self.donne)
    }
}

/// Chaque membrane après la sienne : ce que celle-ci donne est déjà su.
fn ce_que_les_membranes_donnent(boards: &[Board], domaine: &str) -> Donne {
    let mut donne = Donne::new();
    for board in boards {
        let membranes: Vec<&Annotation> = (board.annotations.iter())
            .filter(|a| matches!(a, Annotation::Membrane { .. }))
            .collect();
        let rang: HashMap<&str, usize> = (membranes.iter().enumerate())
            .map(|(i, m)| (m.id(), i))
            .collect();
        let meres: Vec<Option<usize>> = (membranes.iter())
            .map(|m| rang.get(m.membrane_id()?).copied())
            .collect();
        for m in meres_d_abord(&meres).into_iter().map(|i| membranes[i]) {
            let herite = || donne.get(m.membrane_id()?).copied();
            if let Some(poids) = porte(m.domains(), domaine).or_else(herite) {
                donne.insert(m.id().to_string(), poids);
            }
        }
    }
    donne
}

/// Le poids que ces assignations donnent à ce domaine, si elles le portent.
fn porte(domaines: &[DomainAssignment], domaine: &str) -> Option<f64> {
    (domaines.iter())
        .filter(|a| a.domain_id == domaine)
        .map(|a| a.weight)
        .reduce(f64::max)
}

/// **Ce qu'un nœud montre aux lentilles** : son nom, sa date, ses domaines, et la membrane dont il en hérite.
#[derive(Debug, Clone, Copy)]
pub struct Regard<'a> {
    pub id: &'a str,
    pub date: Option<&'a TemporalAnchor>,
    pub domaines: &'a [DomainAssignment],
    pub membrane: Option<&'a str>,
}

impl Annotation {
    /// Ce que ce nœud montre aux lentilles.
    pub fn regard(&self) -> Regard<'_> {
        Regard {
            id: self.id(),
            date: self.temporal_anchor(),
            domaines: self.domains(),
            membrane: self.membrane_id(),
        }
    }
}

impl BoardImage {
    /// Ce que cette photo montre aux lentilles.
    pub fn regard(&self) -> Regard<'_> {
        Regard {
            id: &self.id,
            date: self.temporal_anchor.as_ref(),
            domaines: &self.domains,
            membrane: self.membrane_id.as_deref(),
        }
    }
}

/// **La présence de ce nœud sous le domaine regardé** : entière sans lentille ; sinon de [`ESTOMPE`] à
/// 1, selon le poids qu'il lui donne — le sien s'il le porte, sinon celui que sa membrane lui donne.
pub fn dans_un_domaine(n: Regard<'_>, regarde: Option<&Domaine<'_>>) -> f32 {
    let Some(regarde) = regarde else {
        return 1.0;
    };
    let herite = || regarde.donne.get(n.membrane?).copied();
    let poids = porte(n.domaines, regarde.id)
        .or_else(herite)
        .unwrap_or(0.0)
        .clamp(0.0, 1.0) as f32;
    ESTOMPE + (1.0 - ESTOMPE) * poids
}

impl Lentilles<'_> {
    /// **La présence de ce nœud** : le minimum de ce que chaque lentille lui laisse.
    pub fn presence(&self, n: Regard<'_>) -> f32 {
        let mot = self.allumes.map_or(1.0, |a| a.presence(n.id));
        let domaine = dans_un_domaine(n, self.domaine.as_ref()).min(mot);
        timeline::presence(n.date, self.periode).min(domaine)
    }

    /// **La présence d'une relation** : pour chaque lentille, ce qui lui appartient en propre,
    /// sinon le moins présent de ses bouts (un bout libre : `None`) ; puis le minimum des deux.
    pub fn presence_d_une_relation(
        &self,
        propre: Regard<'_>,
        bouts: [Option<Regard<'_>>; 2],
    ) -> f32 {
        let temps = timeline::presence_d_une_relation(
            propre.date,
            bouts.map(|b| b.and_then(|b| b.date)),
            self.periode,
        );
        let domaine = match &self.domaine {
            None => 1.0,
            Some(d) if porte(propre.domaines, d.id).is_some() => dans_un_domaine(propre, Some(d)),
            Some(d) => bouts
                .iter()
                .map(|b| b.map_or(1.0, |b| dans_un_domaine(b, Some(d))))
                .fold(1.0, f32::min),
        };
        // Le mot est sur elle, ou sur tout ce qu'elle relie.
        let sans = |b: &Regard<'_>| self.allumes.is_some_and(|a| !a.porte(b.id));
        let palie = sans(&propre) && bouts.iter().flatten().any(sans);
        temps.min(domaine).min(if palie { PALI } else { 1.0 })
    }
}

#[cfg(test)]
mod tests;
