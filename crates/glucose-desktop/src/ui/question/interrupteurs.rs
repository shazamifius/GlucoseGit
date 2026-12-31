//! **Une rangée qui s'allume et s'éteint** (fiche 715) : une image, un mot, une phrase dessous, un interrupteur à droite. La rangée
//! entière bascule : c'est elle que vise un doigt.

use super::tuiles::Image;
use super::{cerner, remplir, Placee, Question, Rangee, Reponse, BOUTON, PAD};
use crate::portee::Portee;
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use tiny_skia::{Pixmap, PixmapMut, PixmapPaint, Transform};

/// La hauteur d'une rangée : son image, et deux lignes sous le mot.
const HAUTEUR: f32 = 1.75 * BOUTON;
/// L'air autour de l'image, et sa forme.
const AIR: f32 = 10.0;
const ALLONGEE: f32 = 1.35;
/// L'interrupteur, large et haut.
const LEVIER: (f32, f32) = (40.0, 22.0);

/// **Ce qu'une réponse allume**, et où elle en est.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interrupteur {
    pub image: Image,
    pub phrase: String,
    pub allume: bool,
}

/// Les deux côtés de l'image à cette échelle, en pixels : à cette taille, elle se pose telle quelle.
pub fn cote(echelle: f32) -> (u32, u32) {
    let s = crate::theme::clamp_ui_scale(echelle);
    let h = (HAUTEUR - 2.0 * AIR) * s;
    ((h * ALLONGEE).round() as u32, h.round() as u32)
}

fn de(liste: &[(Reponse, Interrupteur)], reponse: Reponse) -> Option<&Interrupteur> {
    liste.iter().find(|(r, _)| *r == reponse).map(|(_, i)| i)
}

/// La hauteur de la rangée de cette réponse.
pub(super) fn hauteur(q: &Question, reponse: Reponse) -> f32 {
    match de(&q.interrupteurs, reponse) {
        Some(_) => HAUTEUR,
        None => BOUTON,
    }
}

/// **Dessine la rangée**, si cette réponse est un interrupteur ; rend faux sinon.
pub(super) fn dessiner(
    pixmap: &mut PixmapMut,
    p: &Placee,
    (typo, theme): (&Typography, &Theme),
    (rangee, mot, reponse): &(Rangee, String, Reponse),
    s: f32,
) -> bool {
    let Some(i) = de(&p.interrupteurs, *reponse) else {
        return false;
    };
    let (x, y, w, h) = *rangee;
    let (l, haut) = (i.image.taille().0 as f32, i.image.taille().1 as f32);
    let ici = ((x + AIR * s).round(), (y + (h - haut) / 2.0).round());
    pixmap.poser(
        (ici.0 as i32, ici.1 as i32),
        Pixmap::as_ref(i.image.pixels()),
        &PixmapPaint::default(),
        Transform::identity(),
    );
    cerner(pixmap, (ici.0, ici.1, l, haut), 0.0, theme.border_medium);
    let levier = (LEVIER.0 * s, LEVIER.1 * s);
    let a_droite = x + w - PAD * s - levier.0;
    basculant(
        pixmap,
        (a_droite, y + (h - levier.1) / 2.0, levier.0, levier.1),
        i.allume,
        theme,
    );
    let gauche = ici.0 + l + PAD * s * 0.75;
    let place = (a_droite - gauche - PAD * s * 0.5).max(1.0);
    ecrire(
        pixmap,
        (typo, theme),
        (mot, &i.phrase),
        (gauche, y, place, h),
        p.corps.1,
    );
    true
}

/// Le mot, et sa phrase dessous, sur deux lignes au plus ; l'ensemble au milieu de la rangée.
fn ecrire(
    pixmap: &mut PixmapMut,
    (typo, theme): (&Typography, &Theme),
    (mot, phrase): (&str, &str),
    (x, y, l, h): Rangee,
    corps: f32,
) {
    let petit = corps * 0.87;
    let mut lignes = crate::ui::mise_en_lignes::lignes(typo, phrase, (petit, Face::Regular), l);
    lignes.truncate(2);
    let pas = petit * super::INTERLIGNE;
    let mut haut = y + (h - corps * super::INTERLIGNE - pas * lignes.len() as f32) / 2.0;
    let mut une = |texte: &str, size: f32, color, face| {
        let texte = crate::renderer::wrap::tronquer(texte, l, |c| typo.advance(c, size, face));
        typo.draw_text(pixmap, &texte, x, haut, TextStyle { size, color, face });
        haut += size * super::INTERLIGNE;
    };
    une(mot, corps, theme.text_primary, Face::Bold);
    for ligne in &lignes {
        une(ligne, petit, theme.text_secondary, Face::Regular);
    }
}

/// L'interrupteur : allumé, plein et le bouton à droite ; éteint, au trait et le bouton à gauche.
fn basculant(pixmap: &mut PixmapMut, (x, y, w, h): Rangee, allume: bool, theme: &Theme) {
    let (fond, bouton) = match allume {
        true => (theme.text_primary, theme.bg_panel),
        false => (theme.bg_active, theme.text_muted),
    };
    remplir(
        pixmap,
        (x, y, w, h),
        h / 2.0,
        fond,
        Some(theme.border_medium),
    );
    let marge = h * 0.18;
    let cote = h - 2.0 * marge;
    let a = if allume {
        x + w - marge - cote
    } else {
        x + marge
    };
    remplir(pixmap, (a, y + marge, cote, cote), cote / 2.0, bouton, None);
}
