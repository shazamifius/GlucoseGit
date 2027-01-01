//! **La marque d'une IA sur sa membrane** (fiche 560), au pied de la membrane comme son titre est en tête : une
//! plaque grise, un filet, « Meta (meta.ai) lit et écrit ici ». Elle garde sa taille d'écran à tout zoom, comme
//! le curseur d'un autre participant ; et quand le pied de la membrane sort de l'écran, elle reste au bord : on
//! ne travaille pas dans une membrane lue par une IA sans le voir.

use super::PaintKit;
use crate::params::MarqueDAcces;
use crate::portee::Portee;
use crate::typography::{Face, TextStyle, Typography};
use tiny_skia::{FillRule, Paint, PathBuilder, PixmapMut, Stroke, Transform};

/// Le corps, la marge et la hauteur d'une marque, en points.
const CORPS: f32 = 12.0;
const MARGE: f32 = 8.0;
pub(crate) const HAUTEUR: f32 = 24.0;
/// L'air autour d'elle : entre deux marques, au bord de l'écran.
const ECART: f32 = 4.0;
/// Une membrane plus étroite à l'écran ne porte pas sa marque : on n'en lirait pas un mot.
const ETROITE: f32 = 64.0;

/// Un rectangle de l'écran : gauche, haut, largeur, hauteur.
type Boite = (f32, f32, f32, f32);

/// La largeur que prend ce texte, ses marges comprises.
pub(crate) fn largeur(typo: &Typography, texte: &str, s: f32) -> f32 {
    typo.measure_text(texte, CORPS * s, Face::Regular).0.ceil() + 2.0 * MARGE * s
}

/// **La place d'une marque** : à cheval sur le bord bas de la membrane, à sa gauche, la `rang`-ième sous les
/// autres. La moitié dans la marge où rien ne vit, la moitié dehors : dessous, elle recouvrait le nœud voisin ;
/// jamais plus large qu'elle ; ramenée dans `visible` (gauche, haut, droite, bas) tant que la membrane s'y voit.
pub(crate) fn placer(
    (x, y, l, h): Boite,
    (gauche, haut, droite, bas): Boite,
    ((largeur, hauteur), rang): ((f32, f32), usize),
    s: f32,
) -> Option<Boite> {
    let ecart = ECART * s;
    let dehors = x + l <= gauche || x >= droite || y + h <= haut || y >= bas;
    if dehors || l < ETROITE * s {
        return None;
    }
    let largeur = largeur.min(l);
    let pas = (hauteur + ecart) * rang as f32;
    let sous = (y + h - hauteur / 2.0 + pas).min(bas - ecart - hauteur - pas);
    let a_gauche = x.max(gauche + ecart).min(x + l - largeur);
    Some((a_gauche.round(), sous.round(), largeur, hauteur))
}

/// **La fin de ce texte**, tant qu'elle tient : une adresse se reconnaît à sa fin. « claude.ai.pirate.example »
/// coupée à droite se lirait « claude.ai… ».
fn finir(texte: &str, place: f32, avance: impl Fn(char) -> f32) -> String {
    if texte.chars().map(&avance).sum::<f32>() <= place {
        return texte.to_string();
    }
    let mut reste = place - avance('…');
    let garde = texte.char_indices().rev().take_while(|(_, c)| {
        reste -= avance(*c);
        reste >= 0.0
    });
    let debut = garde.last().map_or(texte.len(), |(i, _)| i);
    format!("…{}", &texte[debut..])
}

/// **Les points bleus de ce qui attend d'être lu** (LU-1) : leur centre et leur rayon, à l'écran. Où ils se posent, et
/// pourquoi : `app::non_lus`.
pub(super) fn dessiner_les_points(
    kit: PaintKit<'_>,
    pixmap: &mut PixmapMut,
    points: &[(f32, f32, f32)],
) {
    let mut bleu = Paint::default();
    bleu.set_color(kit.theme.link);
    bleu.anti_alias = true;
    for &(x, y, rayon) in points {
        if let Some(rond) = PathBuilder::from_circle(x, y, rayon) {
            pixmap.remplir(&rond, &bleu, FillRule::Winding, Transform::identity());
        }
    }
}

/// Dessine les marques.
pub(super) fn dessiner(
    kit: PaintKit<'_>,
    pixmap: &mut PixmapMut,
    marques: &[MarqueDAcces],
    echelle: f32,
) {
    let s = crate::theme::clamp_ui_scale(echelle);
    for m in marques {
        let (x, y, l, h) = m.place;
        let Some(plaque) = crate::ui::toast::pilule(x, y, l, h, ECART * s) else {
            continue;
        };
        let peinture = |couleur| {
            let mut p = Paint::default();
            p.set_color(couleur);
            p.anti_alias = true;
            p
        };
        let (fond, filet) = (
            peinture(kit.theme.bg_panel),
            peinture(kit.theme.border_medium),
        );
        pixmap.remplir(&plaque, &fond, FillRule::Winding, Transform::identity());
        let trait_ = Stroke {
            width: s.max(1.0),
            ..Default::default()
        };
        pixmap.tracer(&plaque, &filet, &trait_, Transform::identity());
        let corps = CORPS * s;
        let avance = |c| kit.typography.advance(c, corps, Face::Regular);
        let texte = finir(&m.texte, l - 2.0 * MARGE * s, avance);
        let style = TextStyle {
            size: corps,
            color: kit.theme.text_primary,
            face: Face::Regular,
        };
        kit.typography
            .draw_text(pixmap, &texte, x + MARGE * s, y + (h - corps) / 2.0, style);
    }
}

#[cfg(test)]
mod tests;
