//! **Les points de la grille que les textes nus effacent** (fiche 676) : un bit par point de l'écran, le même tableau pour les deux
//! voies. Un point s'efface **en entier** dès que son disque touche la boîte d'un texte : coupé au bord, il y laisserait une rognure.
//!
//! Un bit par point, et non la liste des boîtes : la carte graphique lit un mot par pixel de point, qu'il y ait un texte ou mille.

use super::grid::{grid_params, phase};
use glucose_core::types::Viewport;

/// Ce que la carte graphique peut en tenir, en mots de 32 points : avec le réglage du fond, seize kibioctets, le plus petit
/// tampon qu'une carte garantisse. 130 560 points ; un écran 8K en montre au plus 34 000.
pub const MOTS: usize = 4080;

/// Les points effacés de cet écran.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PointsEffaces {
    /// Le nombre de points d'une rangée ; nul : rien n'est effacé, ou il n'y a pas de grille.
    colonnes: usize,
    rangees: usize,
    /// La place du premier point entièrement à l'écran, le pas, et ce dont un point déborde de son centre, en pixels.
    phase: (f64, f64),
    periode: f64,
    marge: f64,
    /// Un bit par point, rangée après rangée. Vide tant que rien n'est effacé.
    mots: Vec<u32>,
}

impl PointsEffaces {
    /// Aucun point effacé, sur la grille de cette vue.
    pub fn aucun(vp: &Viewport, (largeur, hauteur): (u32, u32)) -> Self {
        let Some((pas, rayon, _)) = grid_params(vp) else {
            return Self::default();
        };
        let periode = pas * vp.scale;
        // Un point de plus avant le bord, un de plus après : leur bord entre dans l'écran.
        let combien = |cote: u32| (f64::from(cote) / periode).ceil() as usize + 3;
        let (colonnes, rangees) = (combien(largeur), combien(hauteur));
        if (colonnes * rangees).div_ceil(32) > MOTS {
            return Self::default();
        }
        let en_x = phase(vp.x, pas, vp.scale);
        let en_y = phase(vp.y, pas, vp.scale);
        Self {
            colonnes,
            rangees,
            phase: (f64::from(en_x), f64::from(en_y)),
            periode,
            marge: f64::from(rayon) + 0.5,
            mots: Vec::new(),
        }
    }

    pub fn a_une_grille(&self) -> bool {
        self.colonnes > 0
    }

    /// Efface les points que touche cette boîte de l'écran.
    pub fn effacer(&mut self, coin: (f64, f64), fin: (f64, f64)) {
        let rangs = |debut: f64, fin: f64, phase: f64, combien: usize| {
            let premier = ((debut - self.marge - phase) / self.periode).ceil() + 1.0;
            let dernier = ((fin + self.marge - phase) / self.periode).floor() + 1.0;
            // Un `as` d'un flottant négatif donne zéro : `apres` est nul si tout est avant l'écran.
            let apres = ((dernier + 1.0) as usize).min(combien);
            (premier.max(0.0) as usize).min(apres)..apres
        };
        let en_x = rangs(coin.0, fin.0, self.phase.0, self.colonnes);
        let en_y = rangs(coin.1, fin.1, self.phase.1, self.rangees);
        if en_x.is_empty() || en_y.is_empty() {
            return;
        }
        let mots = (self.colonnes * self.rangees).div_ceil(32);
        self.mots.resize(mots, 0);
        for j in en_y {
            for i in en_x.clone() {
                let rang = j * self.colonnes + i;
                self.mots[rang / 32] |= 1 << (rang % 32);
            }
        }
    }

    /// Le point centré ici est-il effacé ?
    pub fn efface(&self, (x, y): (f64, f64)) -> bool {
        if self.mots.is_empty() {
            return false;
        }
        let rang = |v: f64, phase: f64| (((v - phase) / self.periode).round() + 1.0).max(0.0);
        let (i, j) = (rang(x, self.phase.0), rang(y, self.phase.1));
        let (i, j) = (i as usize, j as usize);
        let rang = j * self.colonnes + i;
        i < self.colonnes && j < self.rangees && (self.mots[rang / 32] >> (rang % 32)) & 1 == 1
    }

    /// Ce que la carte graphique en lit : le nombre de points d'une rangée — nul si rien n'est effacé —, et les bits.
    pub fn pour_la_carte(&self) -> (usize, &[u32]) {
        match self.mots.is_empty() {
            true => (0, &[]),
            false => (self.colonnes, &self.mots),
        }
    }
}

#[cfg(test)]
#[path = "points_effaces_tests.rs"]
mod tests;
