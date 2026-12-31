//! **Le signe d'un texte qui défile** (🐞 192 A, fiche 438 ; le oui du 21/12 à 19 h 13,
//! à quatre conditions), selon `docs/style.md` : plat, net, un trait d'un pixel, la méta en
//! monospace, sans couleur ni fondu ni ombre.
//!
//! Au bord coupé, un trait fin ; dans la marge, une étiquette qui dit **combien de lignes sont
//! cachées** de ce côté — « ↓ 3 LIGNES » en bas, « ↑ 2 LIGNES » en haut une fois défilé. Le signe
//! a donc une signification, et il se touche : la bande qui le porte fait défiler d'une page dans
//! son sens (au doigt comme à la souris : le téléphone n'a pas de molette).
//!
//! Il paraît quand les lignes du texte se dessinent, et pas quand le texte est trop petit pour
//! être lu : aucun seuil de zoom à lui (`card::dessiner_le_contenu` le pose sous `draws_detail`).

use tiny_skia::{Color, FillRule, Paint, PathBuilder, PixmapMut, Rect, Transform};

use super::defile::Fenetre;
use super::CardLayout;
use crate::portee::Portee;
use crate::renderer::pass::Pass;
use crate::typography::{Face, TextStyle};

/// Une boîte `(x, y, largeur, hauteur)`.
type Boite = (f32, f32, f32, f32);

/// Le corps de l'étiquette, en part du corps du texte : 10,5 pixels à l'échelle 1, dans la marge.
pub(in crate::renderer) const CORPS: f32 = 0.75;

/// Le côté d'un texte où des lignes sont cachées.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cote {
    Haut,
    Bas,
}

impl Cote {
    /// Le sens où l'étiquette de ce côté fait défiler : vers le haut, vers le bas.
    pub(crate) fn sens(self) -> isize {
        match self {
            Self::Haut => -1,
            Self::Bas => 1,
        }
    }
}

/// **Ce que dit l'étiquette** : la flèche de son côté, le nombre de lignes cachées.
pub(crate) fn texte(cote: Cote, cachees: usize) -> String {
    let fleche = match cote {
        Cote::Haut => '↑',
        Cote::Bas => '↓',
    };
    let mot = if cachees == 1 { "LIGNE" } else { "LIGNES" };
    format!("{fleche} {cachees} {mot}")
}

/// **Les étiquettes d'une carte** : chaque côté où des lignes sont cachées, leur nombre, et la
/// bande qui les porte — la marge de ce côté, sur toute la largeur de la carte, en coordonnées de
/// `layout` depuis son coin (unités monde avant `scaled`, pixels après). Aucune sur un texte qui
/// tient. Le dessin et le toucher la lisent ici : ils ne peuvent pas diverger.
pub(crate) fn etiquettes(layout: &CardLayout) -> Vec<(Cote, usize, Boite)> {
    // Un texte qui tient n'a aucune ligne cachée : aucun côté ne passe le filtre.
    let f: Fenetre = layout.fenetre;
    let bas = layout.pad_y + f.visibles as f32 * layout.line_height;
    [
        (Cote::Haut, f.cachees_en_haut(), (0.0, layout.pad_y)),
        (Cote::Bas, f.cachees_en_bas(), (bas, layout.height - bas)),
    ]
    .into_iter()
    .filter(|(_, n, _)| *n > 0)
    .map(|(cote, n, (y, h))| (cote, n, (0.0, y, layout.width, h)))
    .collect()
}

/// **Ce que le signe peint**, sa carte à l'écran en `at` : chaque trait (un pixel, sur la grille)
/// et chaque étiquette (son coin haut gauche, ses mots, son style). Les deux voies le peignent
/// d'ici : les pixels ([`poser`]) et les formes ([`en_vecteurs`] : de près, et l'export SVG). `encre` :
/// la méta d'une carte, l'encre d'un post-it.
fn traits_et_mots(
    ctx: &Pass,
    at: (f32, f32),
    layout: &CardLayout,
    encre: Color,
) -> Vec<(Boite, (f32, f32), String, TextStyle)> {
    let corps = layout.font * CORPS;
    let style = TextStyle {
        size: corps,
        color: encre,
        face: Face::Mono,
    };
    let mut faits = Vec::new();
    for (cote, n, (_, y, l, h)) in etiquettes(layout) {
        // Le trait, au bord coupé : un pixel, à toute échelle.
        let bord = match cote {
            Cote::Haut => at.1 + y + h,
            Cote::Bas => at.1 + y,
        };
        let trait_ = (
            at.0 + layout.pad_x,
            bord.round(),
            l - 2.0 * layout.pad_x,
            1.0,
        );
        // L'étiquette, à droite, au milieu de sa marge.
        let mot = texte(cote, n);
        let (largeur, _) = ctx.typography.measure_text(&mot, corps, Face::Mono);
        let coin = (
            at.0 + l - layout.pad_x - largeur,
            at.1 + y + (h - corps) / 2.0,
        );
        faits.push((trait_, coin, mot, style));
    }
    faits
}

/// **Pose le signe** de la carte dont `layout` est à l'écran et le coin en `at`.
pub(in crate::renderer) fn poser(
    ctx: &Pass,
    pixmap: &mut PixmapMut,
    at: (f32, f32),
    layout: &CardLayout,
    encre: Color,
) {
    let mut peinture = Paint {
        anti_alias: false,
        ..Default::default()
    };
    peinture.set_color(encre);
    for ((x, y, l, h), coin, mot, style) in traits_et_mots(ctx, at, layout, encre) {
        if let Some(chemin) = Rect::from_xywh(x, y, l, h).map(PathBuilder::from_rect) {
            pixmap.remplir(&chemin, &peinture, FillRule::Winding, Transform::identity());
        }
        ctx.typography
            .draw_text(pixmap, &mot, coin.0, coin.1, style);
    }
}

/// **Le signe en formes** : les mêmes traits, les mêmes mots.
pub(in crate::renderer) fn en_vecteurs<V: crate::renderer::vectoriel::Vectoriel>(
    ctx: &Pass,
    v: &mut V,
    at: (f32, f32),
    layout: &CardLayout,
    encre: Color,
) {
    for (boite, coin, mot, style) in traits_et_mots(ctx, at, layout, encre) {
        v.rectangle_net(boite, style.color);
        v.texte(ctx.typography, coin, &mot, style);
    }
}
