//! **La lumière que la carte pose de loin** (fiche 675) : ce qu'elle dit à cette échelle, et les lignes qui éclairent.

use super::recolte;
use crate::params::ViewPass;
use crate::present::lumiere_gpu::{Encre, Lumiere, PORTEE};
use crate::renderer::composants::{hors_tuile, Pavage, Retard};
use crate::renderer::scale::WorldScale;
use crate::renderer::{PaintKit, TextEditSession};
use glucose_core::store::Store;

/// **La plus petite échelle où une lettre se reconnaît encore** : les cinq minutes d'arc d'une bonne vue, pour le corps d'un texte
/// à soixante centimètres d'un écran ordinaire (fiche 669, d'après Legge et Bigelow, 2011).
const PLUS_UNE_LETTRE: f32 = 0.43;

/// **Ce que la lumière dit à cette échelle**, de 0 à 1. Rien tant qu'une lettre se reconnaît : derrière des mots qu'on lit, elle
/// gênerait (fiche 682). Elle naît là, et dit tout où Glucose lui-même ne dessine plus de lettres (GRIS-2). Entre les deux, on voit
/// des mots sans pouvoir les lire : elle prend leur place à mesure. `lecture` : la part de la taille réelle (LIEN-1).
pub(super) fn parole(lecture: f32) -> f32 {
    if lecture <= 0.0 {
        return 0.0;
    }
    let part = |l: f32| (l / PLUS_UNE_LETTRE).ln();
    let t = (part(lecture) / part(WorldScale::SIMPLIFIED_BELOW)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// **La lumière de cette image** : les lignes des tuiles, et celles des textes qui n'y sont pas. Éteinte ou muette, rien n'est lu.
pub(super) fn lumiere_a_poser(
    pavage: &Pavage,
    (store, kit, pass): (&Store, PaintKit<'_>, ViewPass<'_>),
    lecture: (&[(String, f32)], Option<&TextEditSession>),
    (ecran, retard): ((f32, f32), Option<&Retard>),
) -> Lumiere {
    let parole = parole(pass.echelle().lecture());
    if !kit.theme.eclaire() || parole <= 0.0 {
        return Lumiere::default();
    }
    Lumiere {
        parole,
        densite: pass.densite,
        monde: pavage.encres(&pass.vp, ecran, PORTEE * pass.densite),
        encres: hors_des_tuiles(pavage, (store, kit, pass), lecture, retard),
    }
}

/// Les lignes des textes que les tuiles ne portent pas ; tous, pour une vue qui n'a pas de tuiles.
pub(super) fn hors_des_tuiles(
    pavage: &Pavage,
    (store, kit, pass): (&Store, PaintKit<'_>, ViewPass<'_>),
    (designees, edition): (&[(String, f32)], Option<&TextEditSession>),
    retard: Option<&Retard>,
) -> Vec<Encre> {
    let Some(board) = pass.board else {
        return Vec::new();
    };
    recolte::a_dessiner(board, pass, (edition, retard))
        .flat_map(|ann| hors_tuile(ann, (store, kit, pass), (designees, pavage)))
        .collect()
}

#[cfg(test)]
mod tests;
