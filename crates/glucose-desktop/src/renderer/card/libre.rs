//! **TEXT-FIT-3 — un texte libre s'élargit en écrivant** (fiche 197) : sa largeur est celle de sa
//! plus longue ligne, jusqu'à [`LARGEUR_LIBRE`] ; au-delà, il passe à la ligne. Tirer son bord le
//! fixe (`Annotation::Text::libre`), comme l'`autoResize` d'Excalidraw et l'`autoSize` de tldraw.

use super::{MisesEnPage, BULLET_INDENT, PAD_X};
use crate::renderer::math::MathRenderer;
use crate::renderer::richtext::{indent_of, TextMode};
use crate::typography::Typography;

/// **Jusqu'où un texte libre s'élargit** : la largeur que la référence lui donnait (fiche 06
/// § 5.1, « libre jusqu'à 600 px ») — au corps 14, quelque 75 signes, le haut de la mesure qui se
/// lit sans fatigue (45 à 75 signes, Bringhurst).
pub const LARGEUR_LIBRE: f32 = 600.0;

/// **La largeur d'un texte libre** : sa plus longue ligne mise en page à [`LARGEUR_LIBRE`], son
/// retrait compris (une puce, une citation), plus ses deux marges ; arrondie au-dessus, pour que
/// la mise en page à cette largeur coupe aux mêmes endroits.
pub(crate) fn largeur_libre(
    polices: (&Typography, &MathRenderer, &MisesEnPage),
    texte: &str,
    mode: TextMode,
) -> f64 {
    largeur_jusqu_a(polices, texte, mode, LARGEUR_LIBRE)
}

/// La même, jusqu'à une autre borne : la ligne d'un dessin importé peut être plus longue.
pub(crate) fn largeur_jusqu_a(
    (typographie, math, mises_en_page): (&Typography, &MathRenderer, &MisesEnPage),
    texte: &str,
    mode: TextMode,
    borne: f32,
) -> f64 {
    let page = mises_en_page.de((typographie, math), texte, borne, mode);
    let ligne = (page.lines.iter())
        .map(|l| l.largeur + indent_of(l.kind, BULLET_INDENT))
        .fold(0.0, f32::max);
    f64::from((ligne + 2.0 * PAD_X).ceil().min(borne))
}
