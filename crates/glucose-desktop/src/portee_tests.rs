//! **🐞 180 — la porte de tiny-skia** (fiche 410) : à portée, rien ne change ; rabattu, un
//! chemin peint les mêmes pixels ; au-delà, il se peint au lieu de faire paniquer Glucose.

use super::*;
use tiny_skia::{Color, LineJoin};

const ECRAN: (u32, u32) = (640, 400);

fn peinture() -> Paint<'static> {
    let mut paint = Paint {
        anti_alias: true,
        ..Default::default()
    };
    paint.set_color(Color::from_rgba8(200, 60, 30, 255));
    paint
}

fn arrondi((x0, y0, x1, y1): (f32, f32, f32, f32), r: f32) -> Path {
    let mut pb = PathBuilder::new();
    crate::renderer::push_rounded_rect(&mut pb, x0, y0, x1 - x0, y1 - y0, r);
    pb.finish().expect("un chemin")
}

fn rond((cx, cy): (f32, f32), r: f32) -> Path {
    PathBuilder::from_circle(cx, cy, r).expect("un cercle")
}

fn trait_de(largeur: f32) -> Stroke {
    Stroke {
        width: largeur,
        line_join: LineJoin::Miter,
        ..Default::default()
    }
}

/// Peint `chemin` sous `ts`, rempli puis tracé, tel quel ou rabattu sur le champ de l'image.
fn image(chemin: &Path, ts: Transform, rabattu: bool) -> Pixmap {
    let mut pixmap = Pixmap::new(ECRAN.0, ECRAN.1).expect("pixmap");
    let trait_ = trait_de(3.0);
    let (w, h) = (f64::from(ECRAN.0), f64::from(ECRAN.1));
    let champ = |d: f32| {
        let d = f64::from(d) + 1.0;
        [-d, -d, w + d, h + d]
    };
    let mut ombre = pixmap.as_mut();
    if !rabattu {
        ombre.fill_path(chemin, &peinture(), FillRule::Winding, ts, None);
        ombre.stroke_path(chemin, &peinture(), &trait_, ts, None);
        return pixmap;
    }
    assert!(ts.is_identity(), "le champ se prend ici à l'écran");
    let plein = rabattre(chemin, &Rabat::nouveau(champ(0.0), ts, 1.0)).expect("rabattu");
    ombre.fill_path(&plein, &peinture(), FillRule::Winding, ts, None);
    let deborde = trait_.width * trait_.miter_limit / 2.0;
    let trace =
        rabattre(chemin, &Rabat::nouveau(champ(deborde), ts, deborde + 1.0)).expect("rabattu");
    ombre.stroke_path(&trace, &peinture(), &trait_, ts, None);
    pixmap
}

/// **À portée, le chemin passe tel quel** : la porte ne touche à rien de ce que tiny-skia sait
/// peindre.
#[test]
fn test_180_a_portee_le_chemin_passe_tel_quel() {
    let chemin = arrondi((-1e6, -1e6, 1e6, 1e6), 400.0);
    let passe = a_portee(&chemin, Transform::identity(), ECRAN, 3.0);
    assert!(matches!(passe, Some(Cow::Borrowed(_))), "{passe:?}");
}

/// **Rabattu, un chemin peint les mêmes pixels** : des formes bien plus grandes que l'image, que
/// tiny-skia sait encore peindre, rabattues sur son champ — un coin arrondi qui la traverse, un
/// grand cercle qui l'effleure, un rectangle dont un seul bord se voit. Leurs courbes tiennent :
/// elles restent entières, et seules leurs lignes se rabattent.
#[test]
fn test_180_rabattu_un_chemin_peint_les_memes_pixels() {
    let formes = [
        arrondi((-60_000.0, -60_000.0, 500.0, 300.0), 400.0),
        rond((320.0, 10_150.0), 10_000.0),
        arrondi((100.0, -50_000.0, 70_000.0, 50_000.0), 12.0),
    ];
    for (n, chemin) in formes.iter().enumerate() {
        let tel_quel = image(chemin, Transform::identity(), false);
        let rabattu = image(chemin, Transform::identity(), true);
        let peints = tel_quel.pixels().iter().filter(|p| p.alpha() > 0).count();
        assert!(
            peints > 1000,
            "forme {n} : l'épreuve doit voir la forme ({peints} pixels)"
        );
        let ecart = tel_quel
            .data()
            .iter()
            .zip(rabattu.data())
            .map(|(a, b)| a.abs_diff(*b))
            .max();
        assert_eq!(
            ecart,
            Some(0),
            "forme {n} : le chemin rabattu change l'image"
        );
    }
}

/// **Au-delà de la portée, le chemin se peint** (le monde à l'échelle 2⁸ : 2³³ pixels) : rempli,
/// son bord tracé, droit et penché. tiny-skia écrivait hors de son tampon.
#[test]
fn test_180_au_dela_de_la_portee_le_chemin_se_peint() {
    let loin = 2f32.powi(33);
    let chemin = arrondi((100.0, -loin, loin, loin), 1024.0);
    let penche = Transform::from_rotate_at(30.0, 320.0, 200.0);
    for ts in [Transform::identity(), penche] {
        let mut pixmap = Pixmap::new(ECRAN.0, ECRAN.1).expect("pixmap");
        pixmap.remplir(&chemin, &peinture(), FillRule::Winding, ts);
        let pris = |x: u32, y: u32, p: &Pixmap| p.pixel(x, y).expect("dans l'image").alpha();
        assert_eq!(
            pris(400, 200, &pixmap),
            255,
            "{ts:?} : le dedans se remplit"
        );
        assert_eq!(pris(10, 200, &pixmap), 0, "{ts:?} : le dehors reste vide");
    }
    let pris = |x: u32, y: u32, p: &Pixmap| p.pixel(x, y).expect("dans l'image").alpha();
    let mut bord = Pixmap::new(ECRAN.0, ECRAN.1).expect("pixmap");
    bord.tracer(&chemin, &peinture(), &trait_de(4.0), Transform::identity());
    assert_eq!(pris(100, 200, &bord), 255, "le bord se trace");
    assert_eq!(pris(400, 200, &bord), 0, "le trait ne déborde pas");
    // Le haut et le bas, rabattus sur le bord du champ, y sont tracés : hors de l'image.
    for x in [150, 400, 639] {
        assert_eq!(
            pris(x, 0, &bord).max(pris(x, 399, &bord)),
            0,
            "le rabat se voit en x = {x}"
        );
    }
}

/// Une petite image de quatre couleurs, à poser.
fn damier() -> Pixmap {
    let mut image = Pixmap::new(2, 2).expect("pixmap");
    for (i, c) in [(0, 255, 0), (0, 0, 255), (255, 0, 0), (90, 90, 90)]
        .iter()
        .enumerate()
    {
        let mut p = Paint::default();
        p.set_color(Color::from_rgba8(c.0, c.1, c.2, 255));
        let r = tiny_skia::Rect::from_xywh((i % 2) as f32, (i / 2) as f32, 1.0, 1.0).expect("rect");
        image.fill_rect(r, &p, Transform::identity(), None);
    }
    image
}

/// **Une image posée par la porte est celle de `draw_pixmap`** à portée, droite ou penchée ; et,
/// grandie 2³⁰ fois (au-delà de la portée), elle se pose au lieu de faire paniquer tiny-skia.
#[test]
fn test_180_une_image_se_pose_comme_draw_pixmap_et_au_dela() {
    let image = damier();
    let paint = tiny_skia::PixmapPaint::default();
    let poses = [
        Transform::from_scale(200.0, 150.0).post_translate(40.0, 30.0),
        Transform::from_scale(300.0, 300.0).post_rotate_at(20.0, 320.0, 200.0),
    ];
    for ts in poses {
        let mut tiny = Pixmap::new(ECRAN.0, ECRAN.1).expect("pixmap");
        tiny.draw_pixmap(0, 0, image.as_ref(), &paint, ts, None);
        let mut porte = Pixmap::new(ECRAN.0, ECRAN.1).expect("pixmap");
        porte.poser((0, 0), image.as_ref(), &paint, ts);
        assert!(
            tiny.data() == porte.data(),
            "{ts:?} : la porte change l'image"
        );
    }
    let loin = 2f32.powi(30);
    let ts = Transform::from_scale(loin, loin).post_translate(320.0 - loin, 200.0 - loin);
    let mut pixmap = Pixmap::new(ECRAN.0, ECRAN.1).expect("pixmap");
    pixmap.poser((0, 0), image.as_ref(), &paint, ts);
    let coin = |x, y| pixmap.pixel(x, y).expect("dans l'image");
    let rvb = |x, y| (coin(x, y).red(), coin(x, y).green(), coin(x, y).blue());
    assert_eq!(rvb(100, 100), (0, 255, 0), "le vert en haut à gauche");
    assert_eq!(rvb(500, 100), (0, 0, 255), "le bleu en haut à droite");
    assert_eq!(rvb(100, 300), (255, 0, 0), "le rouge en bas à gauche");
    assert_eq!(rvb(500, 300), (90, 90, 90), "le gris en bas à droite");
}
