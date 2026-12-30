//! **Le travail d'une IA ne prend jamais plus que le temps libre d'une image** (🐞 481) : 75 longs
//! textes élargis d'un appel se mesuraient sur le fil de l'image, qui se figeait une demi-seconde.
//!
//! Un appel se joue d'abord sans rien mesurer. Chaque texte dont la hauteur n'est pas connue
//! s'inscrit ([`MisesEnPage::hauteur`] rend `None`), et l'appel s'arrête avant d'avoir rien écrit :
//! un outil mesure avant son geste, ou dans un geste que son refus défait. Un fil mesure la liste, puis
//! le même appel se rejoue, et trouve tout. Personne ne dit d'avance ce que mesure chaque outil : c'est
//! l'appel qui le dit.
//!
//! Il le dit en deux fois au plus : ce que montre son tableau, puis ce qu'il va écrire. Ce qui manque
//! encore au troisième tour a changé pendant les deux premiers, sous une main qui travaille : c'est peu,
//! et cela se mesure sur place, sans quoi un geste qui dure ferait attendre l'appel aussi longtemps.

use super::{cle_de, Cle, MisesEnPage};
use crate::renderer::math::MathRenderer;
use crate::renderer::polices::PolicesDuRendu;
use crate::typography::Typography;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

/// Un texte à mesurer, et sa largeur.
pub struct AMesurer {
    texte: String,
    largeur: f64,
}

/// Ce qu'un fil a mesuré : quel texte à quelle largeur, et sa hauteur.
pub struct Mesuree(Cle, f64);

#[derive(Default)]
pub(super) struct APart {
    /// L'appel en cours inscrit ce qu'il ne sait pas, au lieu de le mesurer.
    inscrit: Cell<bool>,
    /// Il se rejoue : ce qu'un fil vient de mesurer est pour lui.
    rejoue: Cell<bool>,
    manques: RefCell<HashMap<Cle, AMesurer>>,
    apprises: RefCell<HashMap<Cle, f64>>,
}

impl PolicesDuRendu {
    /// **Mesure ces textes**, sur le fil qui l'appelle.
    pub(crate) fn mesurer(self, textes: &[AMesurer]) -> Vec<Mesuree> {
        let (typographie, math) = self.de_quoi_mesurer();
        (textes.iter())
            .map(|t| {
                let h = crate::renderer::card::text_card_fit_height(
                    &typographie,
                    &math,
                    &t.texte,
                    t.largeur,
                );
                Mesuree(cle_de(&t.texte, t.largeur), h)
            })
            .collect()
    }
}

impl MisesEnPage {
    /// **La hauteur que ce texte demande à cette largeur**, pour un outil qui va l'écrire. `None` :
    /// il reste à la mesurer, et l'outil s'arrête là.
    pub fn hauteur(
        &self,
        polices: (&Typography, &MathRenderer),
        texte: &str,
        largeur: f64,
    ) -> Option<f64> {
        let cle = cle_de(texte, largeur);
        let hauteur = self.apprise_ou_mesuree(polices, cle, texte, largeur)?;
        // Le nœud qui la prend la redemandera à l'appel suivant.
        self.a_part.apprises.borrow_mut().insert(cle, hauteur);
        Some(hauteur)
    }

    pub(super) fn apprise_ou_mesuree(
        &self,
        (typographie, math): (&Typography, &MathRenderer),
        cle: Cle,
        texte: &str,
        largeur: f64,
    ) -> Option<f64> {
        if let Some(h) = self.a_part.apprises.borrow().get(&cle) {
            return Some(*h);
        }
        if self.a_part.inscrit.get() {
            let texte = texte.to_string();
            let manque = AMesurer { texte, largeur };
            self.a_part.manques.borrow_mut().insert(cle, manque);
            return None;
        }
        #[cfg(test)]
        self.mesures.set(self.mesures.get() + 1);
        Some(crate::renderer::card::text_card_fit_height(
            typographie,
            math,
            texte,
            largeur,
        ))
    }

    /// Un appel se joue pour la `tour`-ième fois, depuis zéro : ce qu'il ne sait pas s'inscrit.
    pub(crate) fn un_appel_commence(&self, tour: u8) {
        self.a_part.inscrit.set(tour < 2);
        self.a_part.rejoue.set(tour > 0);
    }

    /// Manque-t-il une mesure à l'appel en cours ? Il s'arrête alors sans rien écrire.
    pub(crate) fn il_en_manque(&self) -> bool {
        !self.a_part.manques.borrow().is_empty()
    }

    /// **L'appel est fini** : ce qu'il lui reste à savoir, à mesurer ailleurs.
    pub(crate) fn un_appel_finit(&self) -> Vec<AMesurer> {
        self.a_part.inscrit.set(false);
        self.a_part.rejoue.set(false);
        self.a_part.manques.take().into_values().collect()
    }

    /// Ce qu'un fil a mesuré.
    pub(crate) fn apprendre(&self, mesurees: Vec<Mesuree>) {
        let mut apprises = self.a_part.apprises.borrow_mut();
        apprises.extend(mesurees.into_iter().map(|Mesuree(cle, h)| (cle, h)));
    }

    /// Les nœuds ont pris les hauteurs que l'appel d'avant a écrites ([`Self::besoin`]) : ce qu'aucun
    /// n'a pris s'oublie. Celles d'un appel qui se rejoue l'attendent encore.
    pub(crate) fn les_noeuds_ont_pris_les_leurs(&self) {
        if !self.a_part.rejoue.get() {
            self.a_part.apprises.borrow_mut().clear();
        }
    }
}
