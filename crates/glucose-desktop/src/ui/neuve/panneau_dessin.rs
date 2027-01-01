//! **Le dessin d'un panneau** ([`super::panneau`]) : une carte, ou une feuille qui monte du bas sur un voile.

use super::dessin::remplir;
use super::panneau::{Groupe, Ligne, Panneau, MARGE};
use super::Boite;
use crate::icons::draw_icon_scaled;
use crate::portee::Portee;
use crate::renderer::push_rounded_rect;
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use tiny_skia::{Color, Paint, PathBuilder, PixmapMut, Stroke, Transform};

/// Les corps, en points : le titre, le mot d'une ligne, ce qui est plus pâle.
const TITRE: f32 = 17.0;
const MOT: f32 = 15.0;
const PALE: f32 = 12.5;
const ICONE: f32 = 22.0;
/// Où le mot commence, après la marge.
const APRES_L_ICONE: f32 = 38.0;
const COIN: f32 = 12.0;

struct Kit<'a> {
    typo: &'a Typography,
    theme: &'a Theme,
    s: f32,
}

impl Kit<'_> {
    /// Un mot coupé à `place`, sa ligne de base à `base`.
    fn dire(
        &self,
        p: &mut PixmapMut,
        mot: &str,
        (x, base): (f32, f32),
        place: f32,
        m: (f32, Color),
    ) {
        let corps = m.0 * self.s;
        let face = if m.0 == TITRE {
            Face::Bold
        } else {
            Face::Regular
        };
        let avance = |c| self.typo.advance(c, corps, face);
        let mot = crate::renderer::wrap::tronquer(mot, place, avance);
        let style = TextStyle {
            size: corps,
            color: m.1,
            face,
        };
        self.typo.draw_text(p, &mot, x, base - corps, style);
    }
}

/// Combien l'écran s'assombrit derrière une feuille.
pub const VOILE: f32 = 0.55;

/// **Dessine le panneau**, devant son voile s'il en a un ([`crate::ui::decision`]) ; `main` : la souris, dont la ligne s'éclaire.
pub fn dessiner(
    pixmap: &mut PixmapMut,
    p: &Panneau,
    (typo, theme): (&Typography, &Theme),
    (main, s): ((f32, f32), f32),
) {
    let kit = Kit { typo, theme, s };
    let (x, y, l, h) = p.boite;
    if p.etroit {
        // Le bas de la feuille est hors de l'écran : ses coins du bas ne se voient pas.
        remplir(pixmap, (x, y, l, h + COIN * s), COIN * s, theme.bg_card);
        let prise = (l / 2.0 - 18.0 * s, y + 7.0 * s, 36.0 * s, 3.0 * s);
        remplir(pixmap, prise, 1.5 * s, theme.border_accent);
    } else {
        remplir(pixmap, p.boite, COIN * s, theme.bg_card);
        contour(pixmap, p.boite, COIN * s, theme.border_medium);
    }
    let (gauche, place) = (x + MARGE * s, l - 2.0 * MARGE * s);
    kit.dire(
        pixmap,
        &p.titre,
        (gauche, y + 34.0 * s),
        place,
        (TITRE, theme.text_primary),
    );
    if let Some((decalage, dessous)) = place_de_la_phrase(p, typo, s) {
        let (ou, place) = ((gauche + decalage, y + dessous * s), place - decalage);
        kit.dire(pixmap, &p.phrase, ou, place, (PALE, theme.text_muted));
    }
    for g in &p.groupes {
        dessiner_un_groupe(pixmap, p, g, &kit, main);
    }
    for (_, mot, boite) in &p.pied {
        let encre = match super::dans(*boite, main.0, main.1) {
            true => theme.text_primary,
            false => theme.text_muted,
        };
        let base = boite.1 + boite.3 / 2.0 + 5.0 * s;
        kit.dire(pixmap, mot, (boite.0, base), boite.2, (PALE, encre));
    }
    if let Some(premier) = p.pied.first() {
        remplir(
            pixmap,
            (gauche, premier.2 .1.round(), place, 1.0),
            0.0,
            theme.border_medium,
        );
    }
}

/// **Où se lit la phrase** : sous le titre ; serré, à sa suite si elle y tient entière — elle dit qu'un code vient d'être copié.
/// Rend son décalage depuis la marge, en pixels, et sa ligne de base, en points.
pub(crate) fn place_de_la_phrase(p: &Panneau, typo: &Typography, s: f32) -> Option<(f32, f32)> {
    if !p.serre {
        return Some((0.0, 54.0));
    }
    let large = |mot: &str, corps: f32, face| typo.measure_text(mot, corps * s, face).0;
    let titre = large(&p.titre, TITRE, Face::Bold) + 16.0 * s;
    let phrase = large(&p.phrase, PALE, Face::Regular);
    (titre + phrase <= p.boite.2 - 2.0 * MARGE * s).then_some((titre, 34.0))
}

fn dessiner_un_groupe(
    pixmap: &mut PixmapMut,
    p: &Panneau,
    g: &Groupe,
    kit: &Kit<'_>,
    main: (f32, f32),
) {
    let (s, theme) = (kit.s, kit.theme);
    let (gauche, place) = (p.boite.0 + MARGE * s, p.boite.2 - 2.0 * MARGE * s);
    let filet = (gauche, (g.y + 3.0 * s).round(), place, 1.0);
    remplir(pixmap, filet, 0.0, theme.border_medium);
    if !p.serre {
        kit.dire(
            pixmap,
            g.nom,
            (gauche, g.y + 25.0 * s),
            place,
            (PALE, theme.text_muted),
        );
    }
    for ligne in &g.lignes {
        dessiner_une_ligne(pixmap, ligne, kit, super::dans(ligne.boite, main.0, main.1));
    }
}

fn dessiner_une_ligne(pixmap: &mut PixmapMut, l: &Ligne, kit: &Kit<'_>, survolee: bool) {
    let (s, theme) = (kit.s, kit.theme);
    let (x, y, w, h) = l.boite;
    if survolee {
        let bord = MARGE / 2.0 * s;
        let fond = (x + bord, y + 2.0 * s, w - 2.0 * bord, h - 4.0 * s);
        remplir(pixmap, fond, 8.0 * s, theme.bg_hover);
    }
    let milieu = y + h / 2.0;
    let (gauche, cote) = (x + MARGE * s, ICONE * s);
    let encre = if l.ici {
        theme.text_accent
    } else {
        theme.text_secondary
    };
    draw_icon_scaled(
        pixmap,
        l.icone,
        gauche,
        milieu - cote / 2.0,
        cote,
        encre,
        1.5 * s,
    );
    let mot = gauche + APRES_L_ICONE * s;
    let place = x + w - MARGE * s - mot;
    // Une phrase dessous, ou le mot seul au milieu.
    let deux = !l.phrase.is_empty() && h > 50.0 * s;
    let base = if deux {
        milieu - 3.0 * s
    } else {
        milieu + 5.0 * s
    };
    kit.dire(
        pixmap,
        &l.mot,
        (mot, base),
        place,
        (MOT, theme.text_primary),
    );
    if deux {
        let dessous = (mot, milieu + 16.0 * s);
        kit.dire(pixmap, &l.phrase, dessous, place, (PALE, theme.text_muted));
    }
}

fn contour(pixmap: &mut PixmapMut, (x, y, w, h): Boite, coin: f32, couleur: Color) {
    let mut peinture = Paint::default();
    peinture.set_color(couleur);
    peinture.anti_alias = true;
    let mut pb = PathBuilder::new();
    push_rounded_rect(&mut pb, x + 0.5, y + 0.5, w - 1.0, h - 1.0, coin);
    let trait_ = Stroke::default();
    if let Some(chemin) = pb.finish() {
        pixmap.tracer(&chemin, &peinture, &trait_, Transform::identity());
    }
}
