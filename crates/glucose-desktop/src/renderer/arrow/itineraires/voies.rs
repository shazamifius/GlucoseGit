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
use glucose_core::arrow::contour::voies::{ecarter, Chemin};
use std::collections::HashMap;

/// Par cadre, par flèche : les étapes cherchées, et les mêmes écartées de leurs voisines.
pub(super) type Voies = HashMap<Option<u32>, HashMap<String, (Vec<Point>, Vec<Point>)>>;

/// Un chemin à répartir : sa flèche, tous ses points, les coudes de la main.
type ARepartir<'t> = (&'t str, Vec<Point>, &'t [Point]);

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

    /// **Répartit les voies** de tous les itinéraires retenus, cadre par cadre.
    pub(crate) fn refaire_les_voies(&self) {
        self.voies_a_refaire.set(false);
        self.voies_de_l_image.set(true);
        let table = self.table.borrow();
        let mut par_cadre: HashMap<Option<u32>, Vec<ARepartir<'_>>> = HashMap::new();
        for (id, entrees) in table.iter() {
            for e in entrees
                .iter()
                .filter(|e| !e.bouts.2 && !e.etapes.is_empty())
            {
                let mut points = Vec::with_capacity(e.etapes.len() + 2);
                points.push(e.bouts.0.point);
                points.extend(&e.etapes);
                points.push(e.bouts.1.point);
                let chemins = par_cadre.entry(e.cadre).or_default();
                chemins.push((id.as_str(), points, &e.coudes));
            }
        }
        let mut voies = Voies::new();
        for (cadre, mut chemins) in par_cadre {
            // L'ordre des chemins départage deux voies que rien d'autre ne range : celui des
            // identifiants, jamais celui d'une table de hachage.
            chemins.sort_unstable_by(|a, b| a.0.cmp(b.0));
            let entree: Vec<Chemin<'_>> = (chemins.iter())
                .map(|c| Chemin {
                    points: &c.1,
                    coudes: c.2,
                })
                .collect();
            let ici = voies.entry(cadre).or_default();
            for (c, ecartes) in chemins.iter().zip(ecarter(&entree)) {
                if let Some(p) = ecartes {
                    let dedans = |v: &[Point]| v[1..v.len() - 1].to_vec();
                    ici.insert(c.0.to_string(), (dedans(&c.1), dedans(&p)));
                }
            }
        }
        drop(table);
        *self.voies.borrow_mut() = voies;
    }
}
