//! **🐞 181 — un tireté coupé au champ, sa phase gardée** (fiche 417) : un tireté trop long pour
//! tiny-skia se peint, et exactement comme sa part visible le voulait.

use super::super::Portee;
use super::*;
use tiny_skia::{Color, Paint, Pixmap, Stroke, Transform};

const ECRAN: (u32, u32) = (400, 300);
const TIRETS: (f32, f32) = (4.0, 3.0);

/// Le chemin peint en tireté, par la porte — ou, `directement`, par tiny-skia seul : la
/// référence ne doit rien devoir à ce qu'on éprouve.
fn peindre(chemin: &Path, directement: bool) -> Pixmap {
    let mut pixmap = Pixmap::new(ECRAN.0, ECRAN.1).expect("une image");
    let mut paint = Paint {
        anti_alias: true,
        ..Default::default()
    };
    paint.set_color(Color::from_rgba8(220, 40, 40, 255));
    let mut trait_ = Stroke {
        width: 1.0,
        ..Default::default()
    };
    let ts = Transform::identity();
    if directement {
        trait_.dash = tiny_skia::StrokeDash::new(vec![TIRETS.0, TIRETS.1], 0.0);
        pixmap.stroke_path(chemin, &paint, &trait_, ts, None);
    } else {
        pixmap.tracer_tirets(chemin, &paint, &trait_, TIRETS, ts);
    }
    pixmap
}

fn ligne(x0: f32, x1: f32, y: f32) -> Path {
    let mut pb = PathBuilder::new();
    pb.move_to(x0, y);
    pb.line_to(x1, y);
    pb.finish().expect("une ligne")
}

fn encre(p: &Pixmap) -> usize {
    p.pixels().iter().filter(|c| c.alpha() > 0).count()
}

/// **Une ligne tiretée de 2 × 10⁷ pixels qui traverse l'écran** (près de trois millions de
/// tirets : tiny-skia refuse) peint exactement ce que peint une ligne courte partie à la même
/// phase — les mêmes tirets, aux mêmes pixels.
#[test]
fn bug_181_un_tirete_immense_se_peint_a_sa_phase() {
    let debut = 10_000_003.0_f32; // un entier qu'un f32 tient exactement
    let periode = TIRETS.0 + TIRETS.1;
    let reste = (f64::from(debut)).rem_euclid(f64::from(periode)) as f32;
    let immense = peindre(&ligne(-debut, debut, 150.5), false);
    let courte = peindre(&ligne(-(reste + 10.0 * periode), 500.0, 150.5), true);
    assert!(encre(&courte) > 100, "la ligne courte se peint");
    // Le bout d'un tiret se calcule en `f32` depuis un autre départ : il peut glisser d'une
    // fraction de pixel, quelques niveaux d'anticrénelage. Un tiret mal placé en coûte 255.
    let ecart = (immense.pixels().iter().zip(courte.pixels()))
        .map(|(a, b)| a.alpha().abs_diff(b.alpha()))
        .max();
    assert!(
        ecart <= Some(8),
        "l'immense peint les tirets de la courte, au 1/32 de pixel près : {ecart:?}"
    );
}

/// **Un tireté qui tient dans l'écran passe tel quel**, à la phase 0 : aucun pixel ne change.
#[test]
fn bug_181_un_tirete_a_l_ecran_passe_tel_quel() {
    let chemin = ligne(10.0, 390.0, 40.5);
    let morceaux = au_champ(&chemin, 7.0, [-2.0, -2.0, 402.0, 302.0], 0.01);
    assert_eq!(morceaux.len(), 1);
    assert!(matches!(morceaux[0], (Cow::Borrowed(_), 0.0)));
}

/// **Un rectangle immense** : seuls ses côtés qui touchent l'écran restent, chacun à la phase
/// de son départ le long du contour entier.
#[test]
fn bug_181_un_cadre_immense_ne_garde_que_ses_cotes_visibles() {
    let (g, h, d, b) = (-1.0e6_f32, 100.0, 1.0e6, 2.0e6);
    let cadre = PathBuilder::from_rect(tiny_skia::Rect::from_ltrb(g, h, d, b).expect("un cadre"));
    let morceaux = au_champ(&cadre, 7.0, [0.0, 0.0, 400.0, 300.0], 0.01);
    assert_eq!(morceaux.len(), 1, "seul le côté du haut traverse l'écran");
    let (morceau, phase) = &morceaux[0];
    let bornes = morceau.bounds();
    assert_eq!((bornes.left(), bornes.right()), (0.0, 400.0));
    // Le côté du haut part du coin (g, h) : à x = 0, on en a parcouru 10⁶.
    assert_eq!(*phase, (1.0e6_f64).rem_euclid(7.0) as f32);
}

/// **La longueur d'une courbe** : un quart de cercle de rayon 1 000 (en cubique) mesure π/2 × 1 000
/// à l'approximation de la cubique près (2,7 × 10⁻⁴ relatif).
#[test]
fn bug_181_la_longueur_d_une_courbe() {
    let k = 0.552_284_75 * 1000.0;
    let quart = [(1000.0, 0.0), (1000.0, k), (k, 1000.0), (0.0, 1000.0)];
    let l = longueur(&quart, 1e-3, 0);
    let attendu = std::f64::consts::FRAC_PI_2 * 1000.0;
    assert!((l - attendu).abs() / attendu < 3e-4, "{l} pour {attendu}");
}

/// **Une courbe hors de l'écran compte sa longueur** dans la phase de ce qui la suit : une
/// quadratique droite de 2 000, puis une ligne qui entre dans l'écran 1 000 plus loin.
#[test]
fn bug_181_une_courbe_cachee_compte_dans_la_phase() {
    let mut pb = PathBuilder::new();
    pb.move_to(-3000.0, 100.0);
    pb.quad_to(-2000.0, 100.0, -1000.0, 100.0);
    pb.line_to(1.0e6, 100.0);
    let chemin = pb.finish().expect("un chemin");
    let morceaux = au_champ(&chemin, 7.0, [0.0, 0.0, 400.0, 300.0], 0.01);
    assert_eq!(morceaux.len(), 1);
    assert_eq!(morceaux[0].1, 3000.0_f64.rem_euclid(7.0) as f32);
}
