//! **Le contour et le halo, à côté des couleurs** (CONTOUR-1, fiche 709) : la même barre, un mot plus loin, quand un texte est choisi.
//! Un appui pose la forme sur tous les textes choisis ; elle s'allume quand tous l'ont. Au téléphone comme au PC : ce qui ne tient pas
//! sur la rangée passe à la suivante, avec le reste de la barre.
//!
//! **Une case montre sa forme**, comme une teinte montre sa couleur : un petit bloc, ses deux lignes, et ce qui l'entoure. **« Halo »
//! ne s'offre pas si tous sont nus** : il n'y aurait rien à éclairer.

use super::super::action_bar::{bouton, dans, fond_arrondi, BTN_PAD_X, FONT, GAP};
use crate::portee::Portee;
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use glucose_core::store::{Entourage, Store};
use glucose_core::types::Contour;
use tiny_skia::{Paint, PathBuilder, PixmapMut, Stroke, Transform};

/// Un écart et une largeur, ou un point.
type Paire = (f32, f32);

const MOT: &str = "Contour";
const HALO: &str = "Halo";

/// Une case : ce qu'un appui pose, et si tous les textes choisis l'ont.
#[derive(Clone, Debug, PartialEq)]
pub struct CaseDeContour {
    pub rect: (f32, f32, f32, f32),
    pub voulu: Entourage,
    pub allume: bool,
}

/// Le contour dans la barre placée : où s'écrit son mot, et ses cases.
#[derive(Clone, Debug, PartialEq)]
pub struct Contours {
    pub mot: (f32, f32),
    pub cases: Vec<CaseDeContour>,
}

/// Ce que pose un appui sur cette case.
pub(in crate::ui) fn au_toucher(voulu: Entourage, allume: bool) -> Entourage {
    match voulu {
        Entourage::Contour(_) if allume => Entourage::Libre,
        voulu => voulu,
    }
}

/// Le contour que tous les textes choisis montrent ; rond s'ils diffèrent.
pub(in crate::ui) fn commun(store: &Store) -> Contour {
    let textes = store.textes_choisis();
    let premier = textes.first().map(|t| t.tour().contour).unwrap_or_default();
    let pareils = textes.iter().all(|t| t.tour().contour == premier);
    if pareils {
        premier
    } else {
        Contour::Rond
    }
}

/// Ce que chaque case pose, dans l'ordre, et si elle est allumée. Vide sans texte choisi.
pub(in crate::ui) fn choix(store: &Store) -> Vec<(Entourage, bool)> {
    let textes = store.textes_choisis();
    if textes.is_empty() {
        return Vec::new();
    }
    let commun = |c: Contour| textes.iter().all(|t| t.contour_choisi() == Some(c));
    let mut choix: Vec<_> = (Contour::TOUS.iter())
        .map(|&c| (Entourage::Contour(c), commun(c)))
        .collect();
    let mut halos = (textes.iter().map(|t| t.tour()))
        .filter(|t| t.contour != Contour::Nu)
        .map(|t| t.halo)
        .peekable();
    if halos.peek().is_some() {
        let allume = halos.all(|h| h);
        choix.push((Entourage::Halo(!allume), allume));
    }
    choix
}

/// Ce que le contour ajoute à la rangée des couleurs : un écart et une largeur par élément, le mot d'abord.
pub(super) fn elements(
    store: &Store,
    (s, cote): (f32, f32),
    mesure: &dyn Fn(&str) -> f32,
) -> Vec<(f32, f32)> {
    let choix = choix(store);
    if choix.is_empty() {
        return Vec::new();
    }
    let largeur = |voulu: &Entourage| match voulu {
        Entourage::Contour(_) | Entourage::Libre => cote,
        Entourage::Halo(_) => mesure(HALO) + BTN_PAD_X * s * 2.0,
    };
    let cases = (choix.iter().enumerate())
        .map(|(i, (voulu, _))| (if i == 0 { GAP * 2.0 } else { GAP } * s, largeur(voulu)));
    std::iter::once((GAP * 4.0 * s, mesure(MOT)))
        .chain(cases)
        .collect()
}

/// Les cases à leur place : `coins`, le coin de chaque élément de [`elements`].
pub(super) fn placer(
    store: &Store,
    (elements, coins): (&[Paire], &[Paire]),
    (cote, font): (f32, f32),
) -> Option<Contours> {
    let (&(mx, my), coins) = coins.split_first()?;
    let cases = (choix(store).into_iter())
        .zip(coins.iter().zip(&elements[1..]))
        .map(
            |((voulu, allume), (&(x, y), &(_, largeur)))| CaseDeContour {
                rect: (x, y, largeur, cote),
                voulu,
                allume,
            },
        )
        .collect();
    Some(Contours {
        mot: (mx, my + (cote - font) / 2.0),
        cases,
    })
}

impl Contours {
    /// Ce qu'un appui en `(px, py)` pose. **Sur un contour déjà choisi, il le rend au réglage** : le même bouton défait, comme « Halo ».
    pub fn sous(&self, px: f32, py: f32) -> Option<Entourage> {
        let case = self.cases.iter().find(|c| dans(c.rect, px, py))?;
        Some(au_toucher(case.voulu, case.allume))
    }

    pub(super) fn dessiner(
        &self,
        pixmap: &mut PixmapMut,
        (typography, theme): (&Typography, &Theme),
        s: f32,
    ) {
        let font = FONT * s;
        let style = |color| TextStyle {
            size: font,
            color,
            face: Face::Regular,
        };
        let (mx, my) = self.mot;
        typography.draw_text(pixmap, MOT, mx, my, style(theme.text_muted));
        for case in &self.cases {
            bouton(pixmap, case.rect, (s, case.allume), theme);
            let encre = if case.allume {
                theme.text_accent
            } else {
                theme.text_secondary
            };
            let (x, y, _, h) = case.rect;
            match case.voulu {
                Entourage::Contour(c) => dessiner_la_forme(pixmap, case.rect, c, (s, encre)),
                // Aucune case ne le porte : c'est ce que rend un second appui.
                Entourage::Libre => {}
                Entourage::Halo(_) => {
                    let at = (x + BTN_PAD_X * s, y + (h - font) / 2.0);
                    typography.draw_text(pixmap, HALO, at.0, at.1, style(encre));
                }
            }
        }
    }
}

/// Un petit bloc : ses deux lignes, et son contour.
pub(in crate::ui) fn dessiner_la_forme(
    pixmap: &mut PixmapMut,
    (x, y, w, h): (f32, f32, f32, f32),
    contour: Contour,
    (s, encre): (f32, tiny_skia::Color),
) {
    for (rang, part) in [(0.0, 0.5), (1.0, 0.3)] {
        let ligne = (
            x + w * 0.25,
            y + h * (0.38 + 0.18 * rang),
            w * part,
            1.2 * s,
        );
        fond_arrondi(pixmap, ligne, 0.0, encre, None);
    }
    let rayon = match contour {
        Contour::Nu => return,
        Contour::Carre => 0.0,
        Contour::Rond | Contour::Pointille => h * 0.28,
    };
    let marge = 3.5 * s;
    let mut trace = PathBuilder::new();
    let (l, haut) = (w - 2.0 * marge, h - 2.0 * marge);
    crate::renderer::push_rounded_rect(&mut trace, x + marge, y + marge, l, haut, rayon);
    let Some(trace) = trace.finish() else {
        return;
    };
    let mut peinture = Paint {
        anti_alias: true,
        ..Default::default()
    };
    peinture.set_color(encre);
    let trait_ = Stroke {
        width: 1.2 * s,
        ..Default::default()
    };
    let ici = Transform::identity();
    if contour == Contour::Pointille {
        let tirets = (2.2 * s, 2.2 * s);
        pixmap.tracer_tirets(&trace, &peinture, &trait_, tirets, ici);
    } else {
        pixmap.tracer(&trace, &peinture, &trait_, ici);
    }
}

#[cfg(test)]
#[path = "contours_tests.rs"]
mod tests;
