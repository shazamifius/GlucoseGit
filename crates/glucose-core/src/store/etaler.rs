//! **Une minimisée qu'on retire s'étale d'abord** (🐞 369) : ce qu'elle portait reste où on le voyait, et rien ne se recouvre.
//!
//! Son contenu se montrait en petit ; elle partie, il reprend sa vraie taille. À sa place vraie, il réapparaissait ailleurs, sur
//! les voisins. Désormais, avant de partir : **le coin de son contenu va là où il se voyait**, elle devient étirée, et sa
//! croissance écarte ses voisins par la loi de toujours ([`Store::etirer_pour_contenir`]). Puis son cadre s'en va. Le tout dans
//! le geste qui la retire : un seul `Ctrl+Z`.
//!
//! Les nœuds gardent leur disposition, leur taille et leurs mots.

use super::cadre::encre_de;
use super::journal::{Edit, Slot};
use super::Store;
use crate::geometry::Rect;
use crate::membrane_reduite::carte_des_reductions;
use crate::types::{Annotation, Board, MembraneMode};

impl Store {
    /// **Retire ces annotations, ce qu'une minimisée portait restant sous les yeux**, en un geste.
    pub(super) fn retirer_en_etalant(&mut self, partent: &[&str]) {
        let minimisees = self.a_etaler(partent);
        if minimisees.is_empty() {
            return self.retirer_les_annotations(partent);
        }
        let ouvert = self.in_live_edit();
        if !ouvert {
            self.begin_live_edit();
        }
        for (tableau, membrane) in minimisees {
            self.etaler(&tableau, &membrane);
        }
        self.retirer_les_annotations(partent);
        if !ouvert {
            self.end_live_edit();
        }
    }

    /// Les minimisées qui partent, celles qui en portent d'autres d'abord. Aucune si le retrait serait refusé : derrière le
    /// rideau d'un autre, rien ne doit bouger.
    fn a_etaler(&self, partent: &[&str]) -> Vec<(String, String)> {
        let mut trouvees = Vec::new();
        for b in &self.project.boards {
            let minimisee = |a: &Annotation| {
                matches!(a, Annotation::Membrane { mode, .. } if *mode == MembraneMode::Minimized)
                    && partent.contains(&a.id())
            };
            let celles_ci = b.annotations.iter().enumerate();
            for (rang, a) in celles_ci.filter(|(_, a)| minimisee(a)) {
                let retrait = Edit::Annotation {
                    board: b.id.clone(),
                    slot: Slot::removed(rang, a.clone()),
                };
                if !self.serait_refuse(std::slice::from_ref(&retrait)) {
                    trouvees.push((b.id.clone(), a.id().to_string()));
                }
            }
        }
        let profondeur = |(tableau, m): &(String, String)| {
            let b = self.board(tableau);
            let porteuse = |m: &str| b?.annotation(m)?.membrane_id();
            // Une boucle de membranes ne se suit pas sans fin.
            std::iter::successors(porteuse(m), |p| porteuse(p))
                .take(trouvees.len() + 1)
                .count()
        };
        let mut rangees: Vec<(usize, (String, String))> = trouvees
            .iter()
            .map(|t| (profondeur(t), t.clone()))
            .collect();
        rangees.sort_by_key(|r| r.0);
        rangees.into_iter().map(|r| r.1).collect()
    }

    fn etaler(&mut self, tableau: &str, membrane: &str) {
        let Some((membres, pas)) = (self.board(tableau))
            .and_then(|b| vers_la_place_vue(b, membrane, self.focus.as_deref()))
        else {
            return;
        };
        if self
            .changer_le_mode(membrane, MembraneMode::Stretched)
            .is_err()
        {
            return;
        }
        if pas != (0.0, 0.0) {
            self.translater_ensemble(tableau, &membres, pas);
        }
        self.etirer_pour_contenir(tableau, membrane, &mut Vec::new());
    }
}

/// Ce que porte cette minimisée, et le pas qui met le coin de l'ensemble là où il se voit. Rien si elle est vide, ou montre
/// déjà tout à sa taille. **Entré dedans** (`focus`), on voit son contenu à sa place vraie : le pas est nul, et sa croissance
/// écarte quand même les voisins.
fn vers_la_place_vue(
    b: &Board,
    membrane: &str,
    focus: Option<&str>,
) -> Option<(Vec<String>, (f64, f64))> {
    let notes = (b.annotations.iter())
        .filter(|a| a.membrane_id() == Some(membrane))
        .filter_map(|a| Some((a.id(), encre_de(a.rect()?, a.titre_de_membrane()))));
    let photos = (b.images.iter())
        .filter(|i| i.membrane_id.as_deref() == Some(membrane))
        .map(|i| (i.id.as_str(), i.bounds()));
    let portes: Vec<(&str, Rect)> = notes.chain(photos).collect();
    let ensemble = portes.iter().map(|p| p.1).reduce(|a, b| a.union(b))?;
    carte_des_reductions(b, None)?.de(portes[0].0)?;
    let carte = carte_des_reductions(b, focus);
    let de = |id: &str| carte.as_ref().and_then(|c| c.de(id));
    let coin = (ensemble.left, ensemble.top);
    let vu = de(portes[0].0).map_or(coin, |r| r.vers_le_monde(coin));
    // Elle-même dans une autre minimisée : le pas se dit à l'échelle de celle-là.
    let ici = de(membrane).map_or(vu, |r| r.depuis_le_monde(vu));
    let membres = portes.iter().map(|p| p.0.to_string()).collect();
    Some((membres, (ici.0 - ensemble.left, ici.1 - ensemble.top)))
}

#[cfg(test)]
#[path = "etaler_tests.rs"]
mod tests;
