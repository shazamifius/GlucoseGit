//! **🐞 140 — chaque flèche sur sa voie** (fiche 381) : deux flèches qui contournent les mêmes
//! blocs ne se montrent plus l'une sous l'autre.
//!
//! Le noyau écarte les tronçons communs ([`glucose_core::arrow::contour::voies`]) ; il lui faut
//! **tous** les chemins à la fois. Ce lieu est la mémoire des itinéraires, qui les tient tous,
//! cadre par cadre (ITINERAIRE-3). La répartition se refait quand un itinéraire a changé :
//!
//! * **au plus une fois par image** quand l'image a une tranche (ITINERAIRE-2) — sur la carte de
//!   Wikipédia, chaque itinéraire cherché pendant l'image la referait sinon ; ceux qu'elle cherche
//!   après se montrent sans écart, et la répartition devient due ;
//! * **due, elle est rattrapée hors d'une image**, comme les dettes : une image de plus montre
//!   le tout ([`crate::renderer::Renderer::rattraper_les_itineraires`]) ;
//! * sans tranche, à chaque lecture qui la trouve due : les épreuves restent déterministes.
//!
//! Une étape écartée ne se montre que pour les étapes mêmes qu'elle a écartées : un chemin
//! cherché à neuf se montre tel quel jusqu'à la répartition suivante, jamais avec l'écart d'un
//! autre chemin. Une flèche courbe ne s'écarte pas : son trait n'est pas sa ligne brisée.

use super::{Itineraires, Point};
use glucose_core::arrow::contour::voies::{repartir, Repartition, Retenu};
use std::collections::HashMap;

/// Par cadre, par flèche : les étapes cherchées, et les mêmes écartées de leurs voisines.
pub(super) type Voies = HashMap<Option<u32>, Repartition>;

impl Itineraires {
    /// **Les étapes telles qu'elles se montrent** : écartées, si la dernière répartition les a
    /// vues telles quelles.
    pub(super) fn sur_sa_voie(
        &self,
        cadre: Option<u32>,
        fleche: &str,
        etapes: Vec<Point>,
    ) -> Vec<Point> {
        let une_par_image = self.tranche.get().is_some() && self.voies_de_l_image.get();
        if self.voies_a_refaire.get() && !une_par_image {
            self.refaire_les_voies();
        }
        let voies = self.voies.borrow();
        match voies.get(&cadre).and_then(|v| v.get(fleche)) {
            Some((cherchees, ecartees)) if *cherchees == etapes => ecartees.clone(),
            _ => etapes,
        }
    }

    /// **La répartition est-elle due ?** Un itinéraire a changé depuis la dernière.
    pub(crate) fn voies_dues(&self) -> bool {
        self.voies_a_refaire.get()
    }

    /// **Répartit les voies** de tous les itinéraires retenus, cadre par cadre — par le calcul
    /// du noyau, le même que celui du contrôleur des agents (🐞 146).
    pub(crate) fn refaire_les_voies(&self) {
        self.repartitions.set(self.repartitions.get() + 1);
        self.voies_a_refaire.set(false);
        self.voies_de_l_image.set(true);
        let table = self.table.borrow();
        let mut par_cadre: HashMap<Option<u32>, Vec<Retenu<'_>>> = HashMap::new();
        for (id, entrees) in table.iter() {
            for e in entrees {
                par_cadre.entry(e.cadre).or_default().push(Retenu {
                    fleche: id,
                    depart: e.bouts.0.point,
                    etapes: &e.etapes,
                    arrivee: e.bouts.1.point,
                    coudes: &e.coudes,
                    courbe: e.bouts.2,
                });
            }
        }
        let voies: Voies = (par_cadre.into_iter())
            .map(|(cadre, retenus)| (cadre, repartir(retenus)))
            .collect();
        drop(table);
        *self.voies.borrow_mut() = voies;
    }
}
