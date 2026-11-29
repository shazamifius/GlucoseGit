//! **Ce que les chemins d'une photo lisent** : sa pyramide, ou son niveau gris quand elle se
//! montre en niveaux de gris (fiche 215) — le report, le chemin exact et le rastériseur d'une
//! image penchée n'en savent rien.

use super::super::super::magasin::{Grises, Numero};
use super::super::super::photo::Pyramide;
use tiny_skia::PixmapRef;

pub(super) struct Source<'a> {
    pub pyramide: &'a Pyramide,
    /// Grise : le cache des niveaux gris, le fichier et la génération de sa pyramide.
    pub grises: Option<(&'a mut Grises, (Numero, u64))>,
}

impl Source<'_> {
    /// Le meilleur niveau tenu pour cette largeur à l'écran ([`Pyramide::meilleur_pour`]), gris
    /// si l'image l'est.
    pub fn meilleur_pour(&mut self, largeur_ecran: f32) -> Option<(u32, PixmapRef<'_>)> {
        let (facteur, niveau) = self.pyramide.meilleur_pour(largeur_ecran)?;
        match &mut self.grises {
            None => Some((facteur, niveau)),
            Some((grises, fichier)) => Some((facteur, grises.pour(*fichier, (facteur, niveau)))),
        }
    }
}
