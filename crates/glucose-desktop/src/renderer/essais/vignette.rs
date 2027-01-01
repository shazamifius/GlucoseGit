//! **L'image d'un essai** (fiche 715), dans la fenêtre qui l'allume : la vraie loi, en petit, autour d'un faux texte. Elle ne peut
//! donc pas promettre autre chose que ce qu'on verra.

use super::grain::Reglage;
use super::{peindre, Fenetre, Loi, Lumiere};
use crate::essais::grain::Grain;
use crate::essais::teinte::Teinte;
use crate::essais::Essai;
use crate::portee::Portee;
use crate::renderer::push_rounded_rect;
use crate::theme::Theme;
use glucose_core::membrane_forme::Arrondi;
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Transform};

/// Combien d'unités du tableau tiennent dans la largeur.
const LARGE: f32 = 330.0;
const ROSE: [f32; 4] = [1.0, 0.05, 0.29, 1.0];
const BLEU: [f32; 4] = [0.16, 0.55, 0.98, 1.0];

/// Un faux texte : sa boîte, en unités, et sa lumière s'il en a une.
type Bloc = ([f32; 4], Option<Loi>);

fn blocs(essai: Essai, teinte: Teinte) -> Vec<Bloc> {
    let seul = [80.0, 96.0, 170.0, 52.0];
    let (haut, bas) = ([50.0, 40.0, 130.0, 52.0], [150.0, 145.0, 130.0, 52.0]);
    match essai {
        Essai::Fenetre => {
            let source = Fenetre::derriere((seul[2], seul[3])).de_teinte(teinte, || None);
            vec![(seul, Some(Loi::Fenetre(Box::new(source))))]
        }
        // Ce qui reste de deux textes : l'un d'hier, l'autre d'il y a deux semaines.
        Essai::Feuille => vec![
            (
                bas,
                Some(Loi::Trace {
                    force: 0.6,
                    flou: 60.0,
                }),
            ),
            (
                haut,
                Some(Loi::Trace {
                    force: 1.0,
                    flou: 10.0,
                }),
            ),
        ],
        Essai::Couleurs => {
            let (a, b) = ([0.55, 0.32, 0.95, 0.8], [0.0, 0.72, 0.62, 0.8]);
            vec![(seul, Some(Loi::Tube([a, b, a, b])))]
        }
        Essai::Papier => vec![(seul, None)],
        Essai::Franche => vec![(seul, Some(Loi::Tube([BLEU; 4])))],
        Essai::Lampe => {
            let recue = |force| [ROSE[0], ROSE[1], ROSE[2], force];
            let voisin = [recue(0.7), recue(0.35), recue(0.25), recue(0.0)];
            vec![
                (haut, Some(Loi::Tube([ROSE; 4]))),
                (bas, Some(Loi::Tube(voisin))),
            ]
        }
    }
}

/// Ce que montre un essai qui n'est pas une lumière.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dessin {
    /// Des lignes de texte, et rien autour.
    Nu,
    /// Le nom du document en haut, six mots en bas.
    Neuve,
    /// Des textes vus de loin, qui luisent chacun de sa main.
    DeLoin,
}

/// L'image d'un essai qui a son réglage ailleurs : l'habit de Glucose, en petit, sans aucune lumière.
pub(crate) fn d_ailleurs(dessin: Dessin, (l, h): (u32, u32), theme: &Theme) -> Option<Pixmap> {
    let mut image = Pixmap::new(l, h)?;
    image.fill(theme.bg_canvas);
    let unite = l as f32 / LARGE;
    if dessin == Dessin::DeLoin {
        luire(&mut image, unite);
        return Some(image);
    }
    let mut ligne = |boite, encre| plein(&mut image, boite, 5.0, unite, encre);
    match dessin {
        Dessin::DeLoin => {}
        Dessin::Nu => {
            for (rang, large) in [190.0, 230.0, 210.0, 120.0].into_iter().enumerate() {
                let y = 72.0 + 28.0 * rang as f32;
                ligne([50.0, y, large, 10.0], theme.text_primary);
            }
        }
        Dessin::Neuve => {
            ligne([24.0, 24.0, 96.0, 12.0], theme.text_primary);
            ligne([18.0, 186.0, 294.0, 38.0], theme.bg_active);
            for mot in 0..6 {
                let x = 32.0 + 46.0 * mot as f32;
                ligne([x, 200.0, 34.0, 10.0], theme.text_secondary);
            }
        }
    }
    Some(image)
}

/// **L'image de cet essai**, avec ce grain et cette couleur, à cette taille en pixels.
pub(crate) fn de(
    (essai, (grain, teinte)): (Essai, (Grain, Teinte)),
    (l, h): (u32, u32),
    theme: &Theme,
) -> Option<Pixmap> {
    let mut clair = theme.clone();
    if essai == Essai::Papier {
        clair.poser(crate::essais::PAPIER_CLAIR);
    }
    let theme = &clair;
    let mut image = Pixmap::new(l, h)?;
    image.fill(theme.bg_canvas);
    let unite = l as f32 / LARGE;
    let fond = theme.bg_canvas;
    let blocs = blocs(essai, teinte);
    let forme = |[x, y, w, h]: [f32; 4]| {
        Arrondi::nouveau(x * unite, y * unite, w * unite, h * unite, 16.0 * unite)
    };
    let lumieres: Vec<Lumiere> = (blocs.iter())
        .filter_map(|(boite, loi)| {
            Some(Lumiere {
                carte: forme(*boite),
                unite,
                grain: Reglage::pour(grain, unite),
                fond: [fond.red(), fond.green(), fond.blue()],
                loi: loi.clone()?,
            })
        })
        .collect();
    peindre(&mut image.as_mut(), &lumieres, None);
    let presents = blocs.into_iter().filter(|_| essai != Essai::Feuille);
    for ([x, y, w, h], _) in presents {
        plein(&mut image, [x, y, w, h], 16.0, unite, theme.bg_canvas);
        // Une ligne de texte, de loin.
        plein(
            &mut image,
            [x + 20.0, y + h / 2.0 - 5.0, w * 0.62, 10.0],
            5.0,
            unite,
            theme.text_secondary,
        );
    }
    Some(image)
}

/// Une conversation vue de loin : quelqu'un, chaud ; une IA, froide. Où est le texte, sa taille, sa lumière.
const DE_LOIN: [([f32; 4], [f32; 3]); 5] = [
    ([60.0, 50.0, 70.0, 22.0], CHAUD),
    ([92.0, 96.0, 90.0, 40.0], FROID),
    ([66.0, 160.0, 60.0, 16.0], CHAUD),
    ([200.0, 72.0, 64.0, 18.0], CHAUD),
    ([220.0, 118.0, 74.0, 58.0], FROID),
];
const CHAUD: [f32; 3] = [1.0, 0.74, 0.42];
const FROID: [f32; 3] = [0.14, 0.18, 0.27];

/// **Chaque texte n'est plus que sa lumière**, qui s'ajoute à celle des autres.
fn luire(image: &mut Pixmap, unite: f32) {
    let large = image.width() as usize;
    for (rang, pixel) in image.pixels_mut().iter_mut().enumerate() {
        let (x, y) = ((rang % large) as f32 / unite, (rang / large) as f32 / unite);
        let mut somme = [0.0f32; 3];
        for ([g, h, l, t], couleur) in DE_LOIN {
            let (dx, dy) = (
                (g - x).max(x - g - l).max(0.0),
                (h - y).max(y - h - t).max(0.0),
            );
            let loin = dx * dx + dy * dy;
            let recue = 0.7 * (-loin / 40.0).exp() + 0.3 * (-loin / 900.0).exp();
            (0..3).for_each(|i| somme[i] += couleur[i] * recue);
        }
        let monte = |fond: u8, s: f32| (255.0 - (255.0 - f32::from(fond)) * (-1.2 * s).exp()) as u8;
        let (r, v, b) = (pixel.red(), pixel.green(), pixel.blue());
        let teinte = (monte(r, somme[0]), monte(v, somme[1]), monte(b, somme[2]));
        *pixel = tiny_skia::ColorU8::from_rgba(teinte.0, teinte.1, teinte.2, 255).premultiply();
    }
}

fn plein(image: &mut Pixmap, boite: [f32; 4], rayon: f32, unite: f32, encre: Color) {
    let [x, y, w, h] = boite.map(|v| v * unite);
    let mut chemin = PathBuilder::new();
    push_rounded_rect(&mut chemin, x, y, w, h, rayon * unite);
    let Some(chemin) = chemin.finish() else {
        return;
    };
    let mut peinture = Paint {
        anti_alias: true,
        ..Default::default()
    };
    peinture.set_color(encre);
    image
        .as_mut()
        .remplir(&chemin, &peinture, FillRule::Winding, Transform::identity());
}
