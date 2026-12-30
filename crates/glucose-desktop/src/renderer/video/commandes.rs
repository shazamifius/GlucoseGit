//! **Les commandes d'une vidéo sur son nœud** (VIDEO-1, fiche 169) : ▶ au milieu tant qu'elle ne
//! joue pas, et l'icône du son en bas à gauche dès qu'elle est lancée — coupé par défaut, barré
//! (demande du 25/11). Une seule géométrie pour les dessiner et pour les prendre : ce qu'on voit
//! est ce qu'on touche.
//!
//! Elles se posent par-dessus tout, sur les deux voies, comme les ornements des photos
//! (ORNEMENTS-1) ; un nœud trop petit à l'écran n'en porte pas.
use crate::params::ViewPass;
use crate::portee::Portee;
use crate::renderer::magasin::Magasin;
use glucose_core::store::Store;
use glucose_core::types::{BoardImage, Viewport};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, PixmapMut, Stroke, Transform};

/// Sous ce côté (en pixels d'écran), un nœud vidéo ne porte aucune commande : elles le
/// couvriraient.
const COTE_MIN: f32 = 48.0;

/// Ce qu'un clic touche sur un nœud vidéo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Touche {
    Lecture,
    Son,
}

/// **Où sont les commandes** d'un nœud dont la boîte à l'écran est `(x, y, l, h)`, non tournée.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Commandes {
    centre: (f32, f32),
    rayon: f32,
    /// Le carré du son : son coin haut gauche et son côté.
    son: (f32, f32, f32),
}

impl Commandes {
    pub(crate) fn de((x, y, l, h): (f32, f32, f32, f32)) -> Option<Self> {
        let cote = l.min(h);
        if cote < COTE_MIN {
            return None;
        }
        let rayon = (cote * 0.12).clamp(14.0, 36.0);
        let s = (cote * 0.1).clamp(18.0, 30.0);
        let marge = s / 3.0;
        Some(Self {
            centre: (x + l / 2.0, y + h / 2.0),
            rayon,
            son: (x + marge, y + h - marge - s, s),
        })
    }

    /// Ce que touche ce point de l'écran (dans le repère du nœud non tourné), si elle est lancée.
    pub(crate) fn touche(&self, (px, py): (f32, f32), lancee: bool) -> Option<Touche> {
        let (sx, sy, s) = self.son;
        if lancee && px >= sx && px <= sx + s && py >= sy && py <= sy + s {
            return Some(Touche::Son);
        }
        let (dx, dy) = (px - self.centre.0, py - self.centre.1);
        (dx * dx + dy * dy <= self.rayon * self.rayon).then_some(Touche::Lecture)
    }
}

/// La boîte d'une image à l'écran (non tournée), et la rotation qui la tourne autour de son centre.
fn boite_a_l_ecran(img: &BoardImage, vp: &Viewport) -> (f32, f32, f32, f32) {
    let (x, y) = vp.vers_l_ecran((img.x - img.width / 2.0, img.y - img.height / 2.0));
    let (l, h) = (img.width * vp.scale, img.height * vp.scale);
    (x as f32, y as f32, l as f32, h as f32)
}

/// **Ce qu'un clic à ce point de l'écran touche sur ce nœud vidéo.** Le point est ramené dans le
/// repère du nœud : un nœud tourné se touche là où il se voit.
pub(crate) fn touche(
    img: &BoardImage,
    (px, py): (f64, f64),
    vp: &Viewport,
    lancee: bool,
) -> Option<Touche> {
    let boite = boite_a_l_ecran(img, vp);
    let commandes = Commandes::de(boite)?;
    let (cx, cy) = (boite.0 + boite.2 / 2.0, boite.1 + boite.3 / 2.0);
    let (s, c) = (-img.rotation).sin_cos();
    let (dx, dy) = (px - f64::from(cx), py - f64::from(cy));
    let local = (
        dx * c - dy * s + f64::from(cx),
        dx * s + dy * c + f64::from(cy),
    );
    commandes.touche((local.0 as f32, local.1 as f32), lancee)
}

/// **Pose les commandes des vidéos visibles.**
pub(crate) fn poser(pixmap: &mut PixmapMut, (_, pass): (&Store, ViewPass<'_>), magasin: &Magasin) {
    let Some(board) = pass.board else {
        return;
    };
    let images = pass.visibles_de(board).images();
    // Une vidéo en échec — introuvable, illisible — ne joue pas : son ▶ mentirait (ABSENT-1).
    let jouable = |i: &&BoardImage| (i.src.as_deref()).is_some_and(|s| !magasin.echecs.contains(s));
    for img in images.filter(|i| i.is_video).filter(jouable) {
        let etat = img.src.as_deref().and_then(|s| magasin.etat_video(s));
        let boite = boite_a_l_ecran(img, &pass.vp);
        let Some(commandes) = Commandes::de(boite) else {
            continue;
        };
        let (cx, cy) = (boite.0 + boite.2 / 2.0, boite.1 + boite.3 / 2.0);
        let tourner = Transform::from_rotate_at(img.rotation.to_degrees() as f32, cx, cy);
        // Une commande que recouvre un autre nœud ne se dessine pas : elle ne se prend pas non
        // plus (le clic va au nœud du dessus).
        let libre = |(x, y): (f32, f32)| {
            let mut p = tiny_skia::Point::from_xy(x, y);
            tourner.map_points(std::slice::from_mut(&mut p));
            let monde = pass.vp.vers_le_monde((f64::from(p.x), f64::from(p.y)));
            !board.couvre(
                &img.id,
                glucose_core::geometry::Point::new(monde.0, monde.1),
            )
        };
        if !etat.is_some_and(|e| e.joue) && libre(commandes.centre) {
            poser_le_bouton(pixmap, &commandes, tourner);
        }
        let (sx, sy, s) = commandes.son;
        if let Some(e) = etat.filter(|_| libre((sx + s / 2.0, sy + s / 2.0))) {
            poser_le_son(pixmap, &commandes, e.son, tourner);
        }
    }
}

fn peinture(r: u8, g: u8, b: u8, a: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(Color::from_rgba8(r, g, b, a));
    p.anti_alias = true;
    p
}

/// ▶ : un disque sombre, un triangle blanc — lisible sur n'importe quelle image.
fn poser_le_bouton(pixmap: &mut PixmapMut, c: &Commandes, tourner: Transform) {
    let ((x, y), r) = (c.centre, c.rayon);
    if let Some(disque) = PathBuilder::from_circle(x, y, r) {
        pixmap.remplir(&disque, &peinture(0, 0, 0, 150), FillRule::Winding, tourner);
    }
    let mut t = PathBuilder::new();
    t.move_to(x - r * 0.32, y - r * 0.48);
    t.line_to(x - r * 0.32, y + r * 0.48);
    t.line_to(x + r * 0.52, y);
    t.close();
    if let Some(t) = t.finish() {
        pixmap.remplir(
            &t,
            &peinture(255, 255, 255, 235),
            FillRule::Winding,
            tourner,
        );
    }
}

/// Le haut-parleur : deux ondes quand le son joue, une croix quand il est coupé.
fn poser_le_son(pixmap: &mut PixmapMut, c: &Commandes, son: bool, tourner: Transform) {
    let (x, y, s) = c.son;
    if let Some(fond) = tiny_skia::Rect::from_xywh(x, y, s, s).map(PathBuilder::from_rect) {
        pixmap.remplir(&fond, &peinture(0, 0, 0, 150), FillRule::Winding, tourner);
    }
    let blanc = peinture(255, 255, 255, 235);
    let mut hp = PathBuilder::new();
    hp.move_to(x + 0.18 * s, y + 0.4 * s);
    hp.line_to(x + 0.34 * s, y + 0.4 * s);
    hp.line_to(x + 0.54 * s, y + 0.22 * s);
    hp.line_to(x + 0.54 * s, y + 0.78 * s);
    hp.line_to(x + 0.34 * s, y + 0.6 * s);
    hp.line_to(x + 0.18 * s, y + 0.6 * s);
    hp.close();
    if let Some(hp) = hp.finish() {
        pixmap.remplir(&hp, &blanc, FillRule::Winding, tourner);
    }
    let trait_ = Stroke {
        width: (s * 0.08).max(1.5),
        line_cap: tiny_skia::LineCap::Round,
        ..Stroke::default()
    };
    let mut marque = PathBuilder::new();
    if son {
        for (r, h) in [(0.12, 0.14), (0.22, 0.24)] {
            marque.move_to(x + (0.6 + r * 0.4) * s, y + (0.5 - h) * s);
            marque.quad_to(
                x + (0.6 + r) * s,
                y + 0.5 * s,
                x + (0.6 + r * 0.4) * s,
                y + (0.5 + h) * s,
            );
        }
    } else {
        marque.move_to(x + 0.64 * s, y + 0.38 * s);
        marque.line_to(x + 0.86 * s, y + 0.62 * s);
        marque.move_to(x + 0.86 * s, y + 0.38 * s);
        marque.line_to(x + 0.64 * s, y + 0.62 * s);
    }
    if let Some(m) = marque.finish() {
        pixmap.tracer(&m, &blanc, &trait_, tourner);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_1_le_bouton_au_milieu_le_son_en_bas_a_gauche_une_fois_lancee() {
        let c = Commandes::de((100.0, 100.0, 400.0, 300.0)).expect("assez grand");
        assert_eq!(c.touche((300.0, 250.0), false), Some(Touche::Lecture));
        assert_eq!(c.touche((300.0, 250.0), true), Some(Touche::Lecture));
        assert_eq!(
            c.touche((120.0, 380.0), false),
            None,
            "pas lancée : pas de son"
        );
        assert_eq!(c.touche((120.0, 380.0), true), Some(Touche::Son));
        assert_eq!(c.touche((480.0, 120.0), true), None, "le reste est au nœud");
        assert!(
            Commandes::de((0.0, 0.0, 40.0, 300.0)).is_none(),
            "trop petit"
        );
    }

    #[test]
    fn video_1_un_noeud_tourne_se_touche_la_ou_il_se_voit() {
        let mut img = BoardImage::new("v", 0.0, 0.0, 400.0, 200.0);
        img.is_video = true;
        img.rotation = std::f64::consts::FRAC_PI_2;
        let vp = Viewport {
            x: 400.0,
            y: 300.0,
            scale: 1.0,
        };
        // Le centre de l'écran est celui du nœud : ▶ y reste.
        assert_eq!(
            touche(&img, (400.0, 300.0), &vp, true),
            Some(Touche::Lecture)
        );
        // Tourné d'un quart, son coin bas gauche passe en haut à gauche de l'écran.
        assert_eq!(touche(&img, (310.0, 115.0), &vp, true), Some(Touche::Son));
        assert_eq!(touche(&img, (215.0, 390.0), &vp, true), None);
    }
}

/// **Une poignée ne couvre jamais ▶** (🐞 443) : elles se posent devant les commandes, sur le bord et ses milieux. De la plus
/// petite vidéo qui porte des commandes à la plus grande, à toutes les échelles d'écran, il reste du jour entre les deux.
#[cfg(test)]
#[test]
fn cadre_443_une_poignee_laisse_le_bouton_libre() {
    for densite in [1.0, 1.5, 2.0, 2.75, 3.0] {
        for cote in 1..2000 {
            let commandes = Commandes::de((0.0, 0.0, cote as f32, cote as f32));
            let Some(c) = commandes else { continue };
            let prise = glucose_core::hit_priority::handle_side_px(f64::from(cote) / densite);
            let Some(prise) = prise else { continue };
            // Le carré déborde de son liseré, et se pose sur la grille : un point de plus au pire.
            let lisere = f64::from(crate::renderer::handles::HANDLE_OUTLINE);
            let demi = (prise + lisere) * densite / 2.0 + 1.0;
            let jour = f64::from(c.centre.0 - c.rayon) - demi;
            assert!(jour > 0.0, "{cote} points à {densite} : {jour}");
        }
    }
}

/// **ABSENT-1 — une vidéo en échec n'a pas de ▶** : rendue comme l'application la rend, le blanc
/// du triangle paraît au milieu du nœud tant qu'elle peut jouer, plus du tout en échec. Son image
/// fixe est une photo bleue (comme `video_partie` du magasin) : elle se décode sans lecteur de
/// vidéo, et rien n'y est blanc que le ▶. Un fichier qui n'existe pas n'irait pas : le magasin le
/// découvrirait introuvable, et le cas « jouable » serait lui-même en échec.
#[cfg(test)]
#[test]
fn absent_1_une_video_en_echec_n_a_pas_de_bouton() {
    let chemin = std::env::temp_dir().join(format!("glucose-absent-1-{}.mp4", std::process::id()));
    (image::RgbaImage::from_pixel(8, 6, image::Rgba([40, 90, 160, 255])))
        .save_with_format(&chemin, image::ImageFormat::Png)
        .expect("l'image fixe");
    let src = chemin.to_string_lossy().to_string();
    let mut store = Store::new("v");
    let board = store.project.active_board_id.clone();
    let mut img = BoardImage::new("v", 400.0, 300.0, 400.0, 300.0);
    (img.src, img.is_video) = (Some(src.clone()), true);
    store.add_image(&board, img);
    store.selected_image_ids = Vec::<String>::new().into();
    let blanc_au_milieu = |echec: bool| {
        let mut renderer = crate::renderer::Renderer::new();
        if echec {
            renderer.magasin.echecs.insert(src.clone());
        }
        let mut ui = crate::ui::UiState::new();
        let pixmap = crate::bench::render_frame(&mut renderer, &mut ui, &store, 800, 600);
        assert_eq!(renderer.magasin.echecs.contains(&src), echec);
        let (cx, cy) = store.viewport().vers_l_ecran((400.0, 300.0));
        let (cx, cy) = (cx as u32, cy as u32);
        (cx - 12..cx + 12).any(|x| {
            (cy - 12..cy + 12).any(|y| {
                pixmap
                    .pixel(x, y)
                    .is_some_and(|p| p.red() > 230 && p.green() > 230 && p.blue() > 230)
            })
        })
    };
    let (jouable, en_echec) = (blanc_au_milieu(false), blanc_au_milieu(true));
    let _ = std::fs::remove_file(&chemin);
    assert!(jouable, "une vidéo qui peut jouer a son ▶");
    assert!(!en_echec, "en échec, pas de ▶");
}
