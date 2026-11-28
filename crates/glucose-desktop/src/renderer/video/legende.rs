//! **La légende d'une affiche** (fiche 195) : une vidéo gardée à côté dont le fichier ne se lit
//! pas ici montre sa première image — et dit pourquoi elle ne joue pas, en bas de son nœud :
//! « Vidéo restée chez Alice », ou « Vidéo introuvable ici : v.mp4 ». Sans elle, l'affiche
//! cacherait ce que le cadre rouge d'ABSENT-1 disait.
//!
//! Elle se pose par-dessus, sur les deux voies, comme le ▶ ([`super::commandes`]), dans le repère
//! du nœud : tourné, elle tourne avec lui (fiche 198 § 6). Un nœud trop petit pour elle n'en porte
//! pas — le menu « Retrouver le fichier… » reste.
use crate::params::ViewPass;
use crate::renderer::magasin::Magasin;
use crate::typography::{Face, TextStyle, Typography};
use glucose_core::quadtree::Visibles;
use glucose_core::store::Store;
use tiny_skia::{Color, Paint, Pixmap, PixmapMut, PixmapPaint, Rect, Transform};

/// La taille de la légende, en pixels de l'écran, et la marge autour d'elle.
const TAILLE: f32 = 12.0;
const MARGE: f32 = 6.0;

/// **Pose la légende des affiches visibles.**
pub(crate) fn poser(
    pixmap: &mut PixmapMut,
    (store, pass): (&Store, ViewPass<'_>),
    magasin: &Magasin,
    typo: &Typography,
) {
    let Some(board) = store.active_board() else {
        return;
    };
    let images = Visibles::nouvelles(pass.visibles, board).images();
    for img in images.filter(|i| i.is_video) {
        let Some(texte) = magasin.legende_de_l_affiche(img) else {
            continue;
        };
        let (x, y) = crate::canvas::world_to_screen(
            img.x - img.width / 2.0,
            img.y - img.height / 2.0,
            &pass.vp,
        );
        let (l, h) = (
            (img.width * pass.vp.scale) as f32,
            (img.height * pass.vp.scale) as f32,
        );
        let (largeur, _) = typo.measure_text(&texte, TAILLE, Face::Regular);
        let bande = TAILLE + 2.0 * MARGE;
        if largeur + 2.0 * MARGE > l || 2.0 * bande > h {
            continue;
        }
        // Le repère du nœud : son coin en haut à gauche, tourné autour de son centre.
        let (x, y) = (x as f32, y as f32);
        let degres = img.rotation.to_degrees() as f32;
        let repere = Transform::from_rotate_at(degres, x + l / 2.0, y + h / 2.0)
            .pre_translate(x, y + h - bande);
        if let Some(fond) = Rect::from_xywh(0.0, 0.0, l, bande) {
            let mut p = Paint::default();
            p.set_color(Color::from_rgba8(0, 0, 0, 160));
            pixmap.fill_rect(fond, &p, repere, None);
        }
        poser_le_texte(pixmap, typo, &texte, (largeur, repere));
    }
}

/// **Le texte de la légende, dans le repère du nœud.** Sans rotation, il s'écrit droit sur
/// l'écran ; tourné, il s'écrit dans une petite image à sa taille, qui se pose tournée — les
/// glyphes ne savent pas tourner, une image si.
fn poser_le_texte(
    pixmap: &mut PixmapMut,
    typo: &Typography,
    texte: &str,
    (largeur, repere): (f32, Transform),
) {
    let style = TextStyle {
        size: TAILLE,
        color: Color::from_rgba8(255, 255, 255, 235),
        face: Face::Regular,
    };
    if repere.is_translate() {
        typo.draw_text(pixmap, texte, repere.tx + MARGE, repere.ty + MARGE, style);
        return;
    }
    let taille = (
        (largeur + 2.0 * MARGE).ceil(),
        (TAILLE + 2.0 * MARGE).ceil(),
    );
    let Some(mut etiquette) = Pixmap::new(taille.0 as u32, taille.1 as u32) else {
        return;
    };
    typo.draw_text(&mut etiquette.as_mut(), texte, MARGE, MARGE, style);
    pixmap.draw_pixmap(
        0,
        0,
        etiquette.as_ref(),
        &PixmapPaint::default(),
        repere,
        None,
    );
}

/// **Tourné, le nœud garde sa légende** (fiche 198 § 6) : rendue comme l'application la rend,
/// elle paraît le long du bord qui était le bas — à gauche, tourné d'un quart —, et plus du tout
/// en bas.
#[cfg(test)]
#[test]
fn legende_198_un_noeud_tourne_garde_sa_legende() {
    use crate::canvas::world_to_screen;
    let src = "/sur/un/autre/pc/v.mp4".to_string();
    let mut store = Store::new("v");
    let board = store.project.active_board_id.clone();
    let mut img = glucose_core::types::BoardImage::new("v", 400.0, 300.0, 400.0, 300.0);
    (img.src, img.is_video, img.video.a_cote) = (Some(src.clone()), true, true);
    (img.affiche, img.rotation) = (Some("affiche:1:v".into()), std::f64::consts::FRAC_PI_2);
    store.add_image(&board, img);
    store.selected_image_ids = Vec::<String>::new().into();
    let mut renderer = crate::renderer::Renderer::new();
    renderer.magasin.echecs.insert(src);
    let mut ui = crate::ui::UiState::new();
    let pixmap = crate::bench::render_frame(&mut renderer, &mut ui, &store, 800, 600);
    let (cx, cy) = world_to_screen(400.0, 300.0, &store.viewport());
    let (cx, cy) = (cx as u32, cy as u32);
    let bande = (TAILLE + 2.0 * MARGE) as u32;
    let blanc = |xs: std::ops::Range<u32>, ys: std::ops::Range<u32>| {
        xs.into_iter().any(|x| {
            ys.clone().any(|y| {
                (pixmap.pixel(x, y))
                    .is_some_and(|p| p.red() > 200 && p.green() > 200 && p.blue() > 200)
            })
        })
    };
    let a_gauche = blanc(cx - 150..cx - 150 + bande, cy - 200..cy + 200);
    let en_bas = blanc(cx - 200..cx + 200, cy + 150 - bande..cy + 150);
    assert!(a_gauche, "la légende tourne avec son nœud");
    assert!(!en_bas, "elle ne reste pas en bas, droite");
}
