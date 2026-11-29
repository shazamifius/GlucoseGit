//! **Une image tournée, retournée ou estompée** (MIROIR-1, ESTOMPE-1), par le rastériseur
//! général — sorti de [`super`] quand il a passé les six cents lignes (fiche 215).

use super::source::Source;
use super::{lisibles, mode_de_report};
use tiny_skia::{FilterQuality, PixmapMut, PixmapPaint, Transform};

/// Une boîte à l'écran : x, y, largeur, hauteur.
type Boite = (f32, f32, f32, f32);

/// **Ce que l'image fait à l'écran autour du centre `(cx, cy)` de sa boîte** : son miroir
/// d'abord, puis sa rotation — l'ordre du modèle (MIROIR-1, `BoardImage::retourner`).
fn pose_a_l_ecran(img: &glucose_core::types::BoardImage, (cx, cy): (f32, f32)) -> Transform {
    let miroir = if img.miroir { -1.0 } else { 1.0 };
    Transform::from_translate(-cx, -cy)
        .post_scale(miroir, 1.0)
        .post_translate(cx, cy)
        .post_concat(Transform::from_rotate_at(
            img.rotation.to_degrees() as f32,
            cx,
            cy,
        ))
}

/// Pose une image **tournée**, **retournée** ou **estompée** (ESTOMPE-1), par le rastériseur
/// général.
///
/// Sa boîte n'est plus ce qu'elle couvre : ses morceaux visibles ne sont pas des rectangles,
/// donc le report ne saurait pas les clipper, et elle ne peut rien cacher non plus. Elle
/// reste néanmoins soumise à l'occlusion, qui la saute quand elle est entièrement recouverte
/// — ce qui est le gain principal sur ce cas.
pub(super) fn poser_en_tournant(
    source_lue: &mut Source<'_>,
    pixmap: &mut PixmapMut,
    img: &glucose_core::types::BoardImage,
    (ecran, source): (Boite, Boite),
    (presence, net): (f32, bool),
) -> u64 {
    let pyramide = source_lue.pyramide;
    // Grossie en pixels nets (fiche 214) : le texel le plus proche.
    let qualite = if net {
        FilterQuality::Nearest
    } else {
        FilterQuality::Bilinear
    };
    let melange = mode_de_report(pyramide.opaque(), img.rotation, presence);
    let (sx, sy, sw, sh) = ecran;
    let (vx, vy, vw, vh) = source;
    let Some((facteur, loaded)) = source_lue.meilleur_pour(vw) else {
        return 0;
    };
    let rotation = pose_a_l_ecran(img, (sx + sw / 2.0, sy + sh / 2.0));
    // La source se pose a SA boite -- plus grande que celle du noeud si l'image est cadree --
    // et tourne autour du centre du noeud, comme le modele le definit.
    let pose_source =
        Transform::from_scale(vw / loaded.width() as f32, vh / loaded.height() as f32)
            .post_translate(vx, vy)
            .post_concat(rotation);
    if img.crop.est_entier() {
        let paint = PixmapPaint {
            quality: qualite,
            blend_mode: melange,
            opacity: presence,
        };
        pixmap.draw_pixmap(0, 0, loaded, &paint, pose_source, None);
        return (f64::from(sw) * f64::from(sh)) as u64;
    }
    // RECADRAGE-1 sur une image tournee : la boite du noeud, tournee, est le seul endroit ou
    // la source a le droit d'ecrire. Un rectangle rempli d'un MOTIF fait exactement cela sans
    // masque -- le motif est la source posee, le rectangle est la fenetre --, la ou un masque
    // couterait un ecran entier a chaque image.
    // Un CHEMIN et non `fill_rect` : la fenetre est tournee, donc rien ne l'aligne sur la
    // grille des pixels, et c'est le rasteriseur de chemins qui sait couvrir un bord oblique.
    let Some(fenetre) = tiny_skia::Rect::from_xywh(sx, sy, sw, sh) else {
        return 0;
    };
    let fenetre = tiny_skia::PathBuilder::from_rect(fenetre);
    // Le motif se donne dans le repere du rectangle : la pose de la source, SANS la rotation
    // que le remplissage applique deja a tout. Et il ne porte que la fenetre (BORDURES-4) :
    // `Pad` en prolonge alors les bords, au lieu de ramener ce que le recadrage retire. La
    // copie ne se paie que pour une image a la fois tournee et cadree.
    let [g, h, d, b] = lisibles(pyramide, img, facteur);
    let Some(dedans) =
        tiny_skia::IntRect::from_ltrb(g as i32, h as i32, d as i32 + 1, b as i32 + 1)
            .and_then(|r| loaded.clone_rect(r))
    else {
        return 0;
    };
    let paint = tiny_skia::Paint {
        blend_mode: melange,
        anti_alias: true,
        shader: tiny_skia::Pattern::new(
            dedans.as_ref(),
            tiny_skia::SpreadMode::Pad,
            qualite,
            presence,
            Transform::from_translate(g as f32, h as f32)
                .post_scale(vw / loaded.width() as f32, vh / loaded.height() as f32)
                .post_translate(vx, vy),
        ),
        ..tiny_skia::Paint::default()
    };
    pixmap.fill_path(
        &fenetre,
        &paint,
        tiny_skia::FillRule::Winding,
        rotation,
        None,
    );
    (f64::from(sw) * f64::from(sh)) as u64
}
