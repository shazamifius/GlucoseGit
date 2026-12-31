//! La grille infinie : des points, et rien d'autre.
//!
//! Elle ne connaît que le viewport. Aucune annotation, aucune image, aucun thème : une
//! formule et un tampon. C'est la partie de la scène qui se raisonne entièrement seule, et
//! celle dont l'optimisation — seize masques de couverture plutôt que huit mille cercles de
//! Bézier par image — n'a rien à dire au reste du dessin.
use super::points_effaces::PointsEffaces;
use glucose_core::types::Viewport;
use tiny_skia::PixmapMut;

/// Échelle de viewport en dessous de laquelle la grille n'est plus dessinable.
const MIN_GRID_SCALE: f64 = 1e-6;
/// Nombre maximal de doublements du pas de grille (borne la boucle d'adaptation).
const MAX_GRID_DOUBLINGS: u32 = 64;
/// Pas nominal de la grille, en unités monde (fiche 06 § 3 : 60 px monde).
const GRID_STEP: f64 = 60.0;
/// Espacement minimal des points à l'écran, en pixels : en deçà, le pas double.
///
/// **Écart assumé avec la fiche 06, lié au rastériseur.** La référence dessine le pas
/// nominal jusqu'à l'extinction, soit jusqu'à 73 000 points par frame en 1440 × 900 à
/// l'échelle 0,07 — sur GPU. En CPU, ce doublement borne le nombre de points ; il disparaît
/// avec le rendu GPU (plan de marche RQ-2).
const GRID_MIN_SCREEN_STEP: f64 = 32.0;
/// Échelle en dessous de laquelle la grille s'éteint (fiche 06 § 3.5).
const GRID_FADE_OUT_SCALE: f64 = 0.07;
/// Gris des points de grille, `rgb(136, 136, 136)` (fiche 06 § 3.6).
const GRID_DOT_GREY: u8 = 136;

/// Rayon et opacité d'un point de grille à l'échelle `scale` (fiche 06 § 3.2, § 3.3, § 3.5) :
///
/// ```text
///     R = clamp(1.2 × scale, 0.5, 2.5)        α = clamp(0.3 × scale, 0.08, 0.45)
/// ```
///
/// `None` sous l'échelle d'extinction. Pure : c'est ce que les tests tiennent.
pub(in crate::renderer) fn grid_dot(scale: f64) -> Option<(f32, f32)> {
    if !scale.is_finite() || scale < GRID_FADE_OUT_SCALE {
        return None;
    }
    let radius = (1.2 * scale).clamp(0.5, 2.5) as f32;
    let alpha = (0.3 * scale).clamp(0.08, 0.45) as f32;
    Some((radius, alpha))
}

/// Le pas de la grille en unités monde, à cette échelle.
///
/// Il part du pas nominal de la fiche 06 et **double** tant qu'il tomberait sous
/// [`GRID_MIN_SCREEN_STEP`] à l'écran. C'est ce doublement qui garantit FOND-GPU-1 : un pixel
/// ne peut être touché que par un seul point, puisque le pas ne descend jamais sous
/// trente-deux pixels quand le rayon plafonne à deux et demi.
///
/// Extrait de [`draw_grid`] pour que la voie graphique le lise sans rien recalculer : la
/// géométrie se calcule une fois, c'est la charte, et deux copies du même `while` ont déjà
/// coûté une octave faussée dans l'histogramme (fiche 19 § 4.1).
pub(crate) fn grid_step(scale: f64) -> f64 {
    let mut step = GRID_STEP;
    let mut doublings = 0u32;
    while step * scale < GRID_MIN_SCREEN_STEP && doublings < MAX_GRID_DOUBLINGS {
        step *= 2.0;
        doublings += 1;
    }
    step
}

/// Cette vue dessine-t-elle une grille, et avec quels nombres ?
///
/// `None` quand rien ne se dessine — échelle dégénérée, ou sous l'extinction de la fiche 06.
/// Le triplet est `(pas en unités monde, rayon en pixels, opacité)`.
pub(crate) fn grid_params(vp: &Viewport) -> Option<(f64, f32, f32)> {
    if !vp.scale.is_finite() || vp.scale <= MIN_GRID_SCALE {
        return None;
    }
    let (radius, alpha) = grid_dot(vp.scale)?;
    Some((grid_step(vp.scale), radius, alpha))
}

/// **La phase de la grille à l'écran, sur un axe** (🐞 176, fiche 416) : la translation de la vue
/// ramenée dans une période de la grille, `[0, pas × échelle)`, calculée en `f64`.
///
/// La grille est périodique : un point du monde en `k × pas` se pose en `k × pas × échelle + vue`,
/// donc seul `vue` modulo la période compte. La carte graphique recevait `vue` entier en `f32` :
/// au bord du monde à l'échelle 256 (2³¹ px), son grain est de 128 px, et la grille se posait
/// jusqu'à 64 px à côté des nœuds, puis avançait par sauts pendant qu'on glissait. Sa phase, elle,
/// tient sous la période (au plus quelques milliers de pixels), où un `f32` garde le millième de
/// pixel. Grille éteinte (pas nul) : la translation telle quelle, que personne ne lit.
pub(crate) fn phase(vue: f64, pas: f64, echelle: f64) -> f32 {
    let periode = pas * echelle;
    if periode > 0.0 && periode.is_finite() {
        vue.rem_euclid(periode) as f32
    } else {
        vue as f32
    }
}

/// Le gris d'un point de grille, tel que la fiche 06 le donne.
pub(crate) const fn grid_grey() -> u8 {
    GRID_DOT_GREY
}

// ── Grille ──────────────────────────────────────────────────────────────────

pub(crate) fn draw_grid(
    pixmap: &mut PixmapMut,
    vp: &Viewport,
    (w, h, header_h): (u32, u32, f32),
    ou: (Option<(f32, f32, f32, f32)>, &PointsEffaces),
) {
    draw_grid_compte(pixmap, vp, (w, h, header_h), ou);
}

/// **`draw_grid`, et son travail compté** : le nombre de points de la grille que la boucle a
/// visités. Un nombre, le même sur toutes les machines : c'est lui qui garde la terminaison — il
/// découle de la taille de l'écran et du pas, jamais d'un temps.
pub(crate) fn draw_grid_compte(
    pixmap: &mut PixmapMut,
    vp: &Viewport,
    (w, h, header_h): (u32, u32, f32),
    (zone, effaces): (Option<(f32, f32, f32, f32)>, &PointsEffaces),
) -> u64 {
    // Une échelle nulle, négative ou NaN rendait la boucle d'adaptation du pas
    // infinie : on la borne inconditionnellement. Et sous l'échelle d'extinction, il n'y a
    // rien à dessiner.
    if !vp.scale.is_finite() || vp.scale <= MIN_GRID_SCALE {
        return 0;
    }
    let Some((dot_radius, dot_alpha)) = grid_dot(vp.scale) else {
        return 0;
    };

    let (min_wx, min_wy) = vp.vers_le_monde((0.0, header_h as f64));
    let (max_wx, max_wy) = vp.vers_le_monde((w as f64, h as f64));
    if ![min_wx, min_wy, max_wx, max_wy]
        .iter()
        .all(|v| v.is_finite())
    {
        return 0;
    }

    // Pas dynamique adaptatif : ne descend jamais sous ~32 px à l'écran pour éviter toute
    // explosion CPU. C'est un choix de densité, pas une borne sur une longueur du monde.
    let step = grid_step(vp.scale);

    let start_x = (min_wx / step).floor() * step;
    let end_x = (max_wx / step).ceil() * step;
    let start_y = (min_wy / step).floor() * step;
    let end_y = (max_wy / step).ceil() * step;

    let tampons = DotStamps::new(dot_radius, dot_alpha);
    // Un point dont le centre sort du cadre y dépose encore son bord : écarté au centre, il
    // manquait à moitié au bord d'une région repeinte, là où le rendu complet le dessinait
    // (🐞 50). On l'écarte quand son masque entier est dehors. La bande, elle, le couvre.
    let portee = tampons.side as f64;
    // Une région repeinte ne pose que les points qui la touchent ; la boucle, elle, reste celle
    // de l'écran entier : ses positions s'accumulent, et en partir ailleurs changerait leurs
    // bits (🐞 54).
    let (x0, y0, x1, y1) = zone.unwrap_or((0.0, 0.0, w as f32, h as f32));
    let (x0, y0, x1, y1) = (f64::from(x0), f64::from(y0), f64::from(x1), f64::from(y1));
    // Les colonnes et les rangées se comptent **à l'écran** : `⌈côté / pas⌉ + 2` au plus, ce que
    // `floor` et `ceil` du départ et de la fin peuvent ajouter. Elles se comptaient dans le monde
    // (`gx += step` jusqu'à `end_x`) : loin de l'origine, le pas tombe sous la précision d'un
    // `f64` (6 400 unités au dézoom extrême, quand un `f64` de 10²⁰ ne distingue que 16 384),
    // `gx` ne bougeait plus, et la boucle ne finissait plus (fiche 406 : un nœud qu'un agent pose
    // à y = 10²⁰, puis « tout cadrer »). Chaque position part du départ, jamais de la précédente.
    let pas_ecran = step * vp.scale;
    let colonnes = (f64::from(w) / pas_ecran).ceil() as u64 + 2;
    let rangees = (f64::from(h) / pas_ecran).ceil() as u64 + 2;
    let mut visites = 0u64;
    for gx in (0..colonnes).map(|i| start_x + i as f64 * step) {
        if gx > end_x {
            break;
        }
        for gy in (0..rangees).map(|j| start_y + j as f64 * step) {
            if gy > end_y {
                break;
            }
            visites += 1;
            let (sx, sy) = vp.vers_l_ecran((gx, gy));
            let dedans = sx >= x0 - portee && sx <= x1 + portee && sy >= y0 - portee;
            let montre = sy >= header_h as f64 && dedans && sy <= y1 + portee;
            if montre && !effaces.efface((sx, sy)) {
                tampons.stamp(pixmap, sx as f32, sy as f32);
            }
        }
    }
    visites
}

/// Le nombre de phases sous-pixel d'un point de grille, par axe.
///
/// Un point ne tombe presque jamais sur un pixel entier : sa position dépend du pan, qui est
/// continu. Quatre phases par axe placent le point au quart de pixel près — l'écart résiduel est
/// d'un huitième de pixel, très en dessous de ce qu'un œil distingue sur un point de deux pixels
/// de large, et c'est déjà la quantification retenue pour les glyphes (GLYPH-1).
const DOT_PHASES: usize = 4;

/// Les seize versions d'un point de grille, une par phase sous-pixel.
///
/// # Pourquoi ceci existe
///
/// La grille construisait **un cercle de Bézier par point** — environ huit mille en 4K — puis les
/// rastérisait d'un seul trait. Le banc a chiffré ce que cela coûte : **4,35 ms en 4K**, plus que
/// tout le contenu du document réuni, pour dessiner un fond de points.
///
/// Or tous les points sont identiques : même rayon, même couleur. Seule leur position varie, et
/// seulement d'une fraction de pixel. Il suffit donc de calculer la couverture **une fois par
/// phase** — seize petits masques, soit quelques centaines de valeurs par image — et de la
/// recopier.
///
/// La couverture est analytique : un pixel à distance `d` du centre est couvert à
/// `clamp(r + 0,5 − d, 0, 1)`. C'est l'approximation d'aire d'un disque par sa distance signée,
/// exacte au centre et sur les bords, et indiscernable d'une rastérisation complète sur un disque
/// de deux pixels.
struct DotStamps {
    /// `DOT_PHASES × DOT_PHASES` masques de `side × side` octets de couverture.
    masks: Vec<u8>,
    side: usize,
    /// Décalage du coin du masque par rapport au centre du point, en pixels entiers.
    offset: i32,
    alpha: f32,
}

impl DotStamps {
    fn new(radius: f32, alpha: f32) -> Self {
        let side = (radius * 2.0).ceil() as usize + 2;
        let offset = -((side as i32) / 2);
        let mut masks = vec![0u8; DOT_PHASES * DOT_PHASES * side * side];

        for py in 0..DOT_PHASES {
            for px in 0..DOT_PHASES {
                let (fx, fy) = (px as f32 / DOT_PHASES as f32, py as f32 / DOT_PHASES as f32);
                // Le centre du point dans le repère du masque.
                let (cx, cy) = (-offset as f32 + fx, -offset as f32 + fy);
                let base = (py * DOT_PHASES + px) * side * side;
                for y in 0..side {
                    for x in 0..side {
                        let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                        let d = (dx * dx + dy * dy).sqrt();
                        let couverture = (radius + 0.5 - d).clamp(0.0, 1.0);
                        masks[base + y * side + x] = (couverture * 255.0).round() as u8;
                    }
                }
            }
        }
        Self {
            masks,
            side,
            offset,
            alpha,
        }
    }

    /// Pose un point centré en `(x, y)`, à la phase la plus proche.
    fn stamp(&self, pixmap: &mut PixmapMut, x: f32, y: f32) {
        let (ix, iy) = (x.floor(), y.floor());
        let px = ((x - ix) * DOT_PHASES as f32) as usize % DOT_PHASES;
        let py = ((y - iy) * DOT_PHASES as f32) as usize % DOT_PHASES;
        let base = (py * DOT_PHASES + px) * self.side * self.side;

        let (w, h) = (pixmap.width() as i32, pixmap.height() as i32);
        let (x0, y0) = (ix as i32 + self.offset, iy as i32 + self.offset);
        let gris = GRID_DOT_GREY as u32;
        let data = pixmap.data_mut();

        for row in 0..self.side {
            let sy = y0 + row as i32;
            if sy < 0 || sy >= h {
                continue;
            }
            for col in 0..self.side {
                let sx = x0 + col as i32;
                if sx < 0 || sx >= w {
                    continue;
                }
                let couverture = self.masks[base + row * self.side + col] as f32;
                if couverture == 0.0 {
                    continue;
                }
                let a = (couverture * self.alpha) as u32;
                if a == 0 {
                    continue;
                }
                let i = ((sy * w + sx) * 4) as usize;
                for k in 0..3 {
                    let fond = data[i + k] as u32;
                    data[i + k] = ((gris * a + fond * (255 - a)) / 255) as u8;
                }
                let fond_a = data[i + 3] as u32;
                data[i + 3] = (a + fond_a * (255 - a) / 255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod terminaison {
    use super::*;
    use tiny_skia::Pixmap;

    /// Les points que la grille visite sur un écran de 320 × 240, comptés sur un fil à part : une
    /// boucle qui ne finit plus fait tomber l'épreuve en trente secondes, au lieu de geler la
    /// suite (fiche 406).
    fn compter(vp: Viewport) -> u64 {
        let (envoi, retour) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut pixmap = Pixmap::new(320, 240).expect("pixmap 320x240");
            let visites = draw_grid_compte(
                &mut pixmap.as_mut(),
                &vp,
                (320, 240, 40.0),
                (None, &PointsEffaces::default()),
            );
            let _ = envoi.send(visites);
        });
        retour
            .recv_timeout(std::time::Duration::from_secs(30))
            .unwrap_or_else(|_| panic!("vue {vp:?} : la grille ne finit pas"))
    }

    /// **La grille se termine, et son travail se compte** : à une échelle dégénérée, rien n'est
    /// visité ; à une échelle valide, les points visités ne dépassent jamais ceux que l'écran
    /// contient au pas choisi (`(⌈w / pas⌉ + 2) × (⌈h / pas⌉ + 2)`, le pas en pixels). Un nombre,
    /// pas une durée : une grille trop dense le dépasse. Et cela, près de l'origine comme à
    /// 10³⁰⁰ d'elle, là où le pas tombe sous la précision d'un `f64` (fiche 406).
    #[test]
    fn test_draw_grid_terminates_on_degenerate_scale() {
        for bad_scale in [0.0_f64, -1.0, f64::NAN, f64::INFINITY, 1e-12] {
            let vp = Viewport {
                scale: bad_scale,
                ..Default::default()
            };
            assert_eq!(compter(vp), 0, "scale={bad_scale} : rien à visiter");
        }
        let loin = [(0.0, 0.0), (-5e17, -5e17), (1e300, -1e300), (-4000.0, 1e20)];
        for (scale, (x, y)) in [5.0_f64, 1.0, 0.5, 0.1, 0.02, 0.005]
            .into_iter()
            .flat_map(|s| loin.map(|o| (s, o)))
        {
            let pas_ecran = grid_step(scale) * scale;
            let cote = |c: f64| (c / pas_ecran).ceil() as u64 + 2;
            let borne = cote(320.0) * cote(240.0);
            let visites = compter(Viewport { x, y, scale });
            assert!(
                visites <= borne,
                "scale={scale}, vue ({x}, {y}) : {visites} points visités, l'écran n'en contient que {borne}"
            );
        }
    }
}
