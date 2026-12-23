//! Le tracé d'un texte riche : les fragments d'une ligne, leurs ornements, et le curseur.
//!
//! [`super`] dit **où** chaque fragment tombe ; ce module le pose. La séparation compte : la
//! mise en page se teste sans pixmap, le tracé se vérifie par capture, et l'un peut changer
//! sans l'autre.
//!
//! Les ornements du Markdown — le fond d'un `` `code` ``, la barre d'un `~~barré~~` — sont
//! des **fractions du corps**, jamais des longueurs à eux. Le corps est déjà à l'échelle du
//! zoom (SCALE-1), donc ils le suivent sans transformation propre : une longueur qui se dit
//! en multiples d'une autre n'a pas à exister séparément.

use super::hit::offset_to_x;
use super::{fragment_style, Fragment, Ink, TextLayout, VisualLine};
use crate::params::Pen;
use crate::portee::Portee;
use crate::renderer::math::MathRenderer;
use crate::renderer::pass::Pass;
use crate::renderer::push_rounded_rect;
use crate::renderer::scale::rangee;
use crate::typography::Face;
use glucose_core::text::{BlockKind, Selection};
use tiny_skia::{Color, Paint, PathBuilder, PixmapMut, Rect, Transform};

/// Marge horizontale du fond d'un `` `code` `` : la moitié d'une espace (fiche 530). Ce débord ne
/// compte pas dans la mesure de la ligne ; les `4px` sur `14px` de la référence prenaient l'espace
/// entière, et le fond touchait le mot d'à côté.
const CODE_PAD_X: f32 = 2.0 / 14.0;
/// Marge verticale du même fond : `1px` sur `14px`.
pub(crate) const CODE_PAD_Y: f32 = 1.0 / 14.0;
/// Rayon de ses coins : `4px` sur `14px`.
const CODE_RADIUS: f32 = 4.0 / 14.0;
/// Épaisseur de la barre d'un `~~barré~~`, en multiples du corps.
const STRIKE_WIDTH: f32 = 1.0 / 14.0;

/// Pose les fragments d'une ligne depuis `at`, et rend l'abscisse où la plume s'arrête.
pub(crate) fn draw_line(
    ctx: &Pass,
    pixmap: &mut PixmapMut,
    at: (f32, f32),
    (layout, line): (&TextLayout, &VisualLine),
    (font, ink): (f32, Ink),
    source: &str,
) -> f32 {
    let mut x = at.0;
    // Dans un bloc de code, le fond est déjà posé sous la ligne entière : le redessiner
    // fragment par fragment l'assombrirait par endroits, là où il doit être d'un seul ton.
    let plate = line.kind == BlockKind::Code;
    for fragment in layout.fragments_of(line) {
        // Un taquet replace la plume : c'est ce qui aligne les colonnes d'un tableau.
        if fragment.tab >= 0.0 {
            x = at.0 + fragment.tab * font;
        }
        x = draw_fragment(ctx, pixmap, (x, at.1), fragment, (font, ink), source, plate);
    }
    x
}

/// La plume d'une formule en ligne : sa ligne de base est celle des lettres, un corps sous le
/// haut de la ligne. Son corps est celui qui lui donne la largeur que la mise en page lui a
/// faite (`largeur`, en corps) — le sien, ou moins si elle ne tenait pas (FORMULE-11).
pub(super) fn plume_de_formule(
    math: &MathRenderer,
    (source, largeur): (&str, f32),
    (x, y): (f32, f32),
    font: f32,
) -> Pen {
    let naturelle = math
        .measure(source, glucose_math::Mode::Inline, 1.0)
        .map_or(largeur, |(l, _, _)| l);
    let reduite = if naturelle > largeur {
        largeur / naturelle
    } else {
        1.0
    };
    Pen {
        x,
        y: y + font,
        font_size: font * reduite,
    }
}

/// Un fragment : son fond s'il est du code, son texte, sa barre s'il est barré.
fn draw_fragment(
    ctx: &Pass,
    pixmap: &mut PixmapMut,
    at: (f32, f32),
    fragment: &Fragment,
    (font, ink): (f32, Ink),
    source: &str,
    plate: bool,
) -> f32 {
    let slice = &source[fragment.start..fragment.end];
    let style = fragment_style(fragment, font, ink);
    if let Some(largeur) = fragment.formule {
        let plume = plume_de_formule(ctx.math, (slice, largeur), at, font);
        let mode = glucose_math::Mode::Inline;
        ctx.math.draw(pixmap, slice, mode, plume, style.color);
        return at.0 + largeur * font;
    }
    if fragment.emphasis.code() && !plate {
        let (w, _) = ctx.typography.measure_text(slice, font, style.face);
        draw_code_background(ctx, pixmap, at, w, (font, style.face));
    }
    let end_x = ctx.typography.draw_text(pixmap, slice, at.0, at.1, style);
    if fragment.emphasis.link() {
        draw_underline(
            ctx,
            pixmap,
            (at.0, end_x),
            at.1,
            (font, style.face),
            style.color,
        );
    }
    if fragment.emphasis.strike() {
        draw_strikethrough(
            ctx,
            pixmap,
            (at.0, end_x),
            at.1,
            (font, style.face),
            style.color,
        );
    }
    end_x
}

/// Le surlignage d'une sélection sur **une** ligne, posé avant le texte qu'il souligne.
///
/// La ligne qui ne porte rien de la sélection ne dessine rien ; celles du milieu d'une
/// sélection multi-lignes sont couvertes de bout en bout, sans que l'appelant ait à distinguer
/// les cas — [`offset_to_x`] borne d'elle-même un offset hors de la ligne.
///
/// Une ligne dont le saut de ligne est pris dans la sélection se prolonge d'une espace :
/// c'est ce qui montre qu'on a bien sélectionné la fin du paragraphe et pas seulement son
/// dernier mot, et c'est ce que fait tout éditeur.
pub(crate) fn draw_line_selection(
    ctx: &Pass,
    pixmap: &mut PixmapMut,
    at: (f32, f32),
    (layout, line): (&TextLayout, &VisualLine),
    (font, line_height): (f32, f32),
    source: &str,
    selection: Selection,
) {
    let Some((x, y, l, h)) = boite_de_la_selection(
        ctx,
        at,
        (layout, line),
        (font, line_height),
        (source, selection),
    ) else {
        return;
    };
    let Some(rect) = Rect::from_xywh(x, y, l, h) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color(ctx.theme.text_selection);
    pixmap.fill_rect(rect, &paint, Transform::identity(), None);
}

/// **La boîte du surlignage d'une sélection sur une ligne**, ou `None` si la ligne n'en porte
/// rien : ce que [`draw_line_selection`] remplit, et le dessin vectoriel avec lui.
pub(crate) fn boite_de_la_selection(
    ctx: &Pass,
    at: (f32, f32),
    (layout, line): (&TextLayout, &VisualLine),
    (font, line_height): (f32, f32),
    (source, selection): (&str, Selection),
) -> Option<(f32, f32, f32, f32)> {
    let (start, end) = selection.range();
    if selection.is_empty() || end <= line.start || start > line.end {
        return None;
    }
    let from = offset_to_x(
        ctx.typography,
        layout,
        line,
        source,
        start.max(line.start),
        font,
    );
    let mut to = offset_to_x(
        ctx.typography,
        layout,
        line,
        source,
        end.min(line.end),
        font,
    );
    if end > line.end {
        to += ctx.typography.advance(' ', font, Face::Regular);
    }
    Some(rangee((
        at.0 + from,
        at.1,
        (to - from).max(0.0),
        line_height,
    )))
}

/// Le fond d'un `` `code` `` : la valeur de la référence, dite en multiples du corps.
///
/// Il épouse **la boîte de la police**, montante et descendante comprises, et non la hauteur
/// de la ligne : c'est ce que fait un navigateur pour un élément en ligne, et c'est la seule
/// hauteur qui ne dépende pas de l'interligne choisi autour. Prise sur la ligne, la plaque
/// dépassait le texte par le bas d'un tiers de corps.
fn draw_code_background(
    ctx: &Pass,
    pixmap: &mut PixmapMut,
    at: (f32, f32),
    width: f32,
    (font, face): (f32, Face),
) {
    let (pad_x, pad_y) = (font * CODE_PAD_X, font * CODE_PAD_Y);
    let Some(lm) = ctx.typography.font(face).horizontal_line_metrics(font) else {
        return;
    };
    let baseline = at.1 + font;
    let mut pb = PathBuilder::new();
    push_rounded_rect(
        &mut pb,
        at.0 - pad_x,
        baseline - lm.ascent - pad_y,
        width + pad_x * 2.0,
        lm.ascent - lm.descent + pad_y * 2.0,
        font * CODE_RADIUS,
    );
    let Some(path) = pb.finish() else {
        return;
    };
    let mut paint = Paint {
        anti_alias: true,
        ..Default::default()
    };
    paint.set_color(ctx.theme.code_bg);
    pixmap.remplir(
        &path,
        &paint,
        tiny_skia::FillRule::Winding,
        Transform::identity(),
    );
}

/// Le trait d'un lien, posé **sous la ligne de base**, à la profondeur que la police
/// indique pour un soulignement.
///
/// Lue dans la fonte et non devinée : chaque visage a la sienne, et une fraction du corps
/// ferait passer le trait à travers les jambages d'un `p` dans l'un et trop bas dans l'autre.
fn draw_underline(
    ctx: &Pass,
    pixmap: &mut PixmapMut,
    (from, to): (f32, f32),
    top: f32,
    (font, face): (f32, Face),
    color: Color,
) {
    let metrics = ctx.typography.font(face).horizontal_line_metrics(font);
    let creux = metrics.map_or(font * STRIKE_WIDTH * 2.0, |m| -m.descent / 2.0);
    let thickness = (font * STRIKE_WIDTH).max(1.0);
    let Some(rect) = Rect::from_xywh(from, top + font + creux, to - from, thickness) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color(color);
    pixmap.fill_rect(rect, &paint, Transform::identity(), None);
}

/// La barre d'un `~~barré~~`, à mi-hauteur d'œil.
///
/// La hauteur d'œil est **lue dans la police**, jamais devinée : elle diffère d'un visage à
/// l'autre, et une fraction arbitraire du corps ferait passer la barre au-dessus des
/// minuscules dans l'un et en travers des jambages dans l'autre.
fn draw_strikethrough(
    ctx: &Pass,
    pixmap: &mut PixmapMut,
    (from, to): (f32, f32),
    top: f32,
    (font, face): (f32, Face),
    color: Color,
) {
    let x_height = ctx.typography.font(face).metrics('x', font).height as f32;
    let baseline = top + font;
    let thickness = (font * STRIKE_WIDTH).max(1.0);
    let Some(rect) = Rect::from_xywh(from, baseline - x_height / 2.0, to - from, thickness) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color(color);
    pixmap.fill_rect(rect, &paint, Transform::identity(), None);
}

// ── Le dessin vectoriel (P5 fiche 69, P8 fiche 73) ─────────────────────────────

/// **Une ligne en dessin vectoriel** : celle de [`draw_line`] — les mêmes taquets, le même fond d'un
/// `` `code` ``, le même trait d'un lien et d'un barré, lus dans la police ; chaque fragment
/// posé à l'abscisse que la mesure d'Inter lui donne. Rend l'abscisse où la plume s'arrête.
pub(crate) fn ligne_en_vecteurs<V: crate::renderer::vectoriel::Vectoriel>(
    ctx: &Pass,
    v: &mut V,
    at: (f32, f32),
    (layout, line): (&TextLayout, &VisualLine),
    (font, ink): (f32, Ink),
    source: &str,
) -> f32 {
    let mut x = at.0;
    let plate = line.kind == BlockKind::Code;
    for fragment in layout.fragments_of(line) {
        if fragment.tab >= 0.0 {
            x = at.0 + fragment.tab * font;
        }
        let slice = &source[fragment.start..fragment.end];
        let style = fragment_style(fragment, font, ink);
        if let Some(largeur) = fragment.formule {
            let plume = plume_de_formule(ctx.math, (slice, largeur), (x, at.1), font);
            let mode = glucose_math::Mode::Inline;
            ctx.math.en_vecteurs(v, slice, mode, plume, style.color);
            x += largeur * font;
            continue;
        }
        let (largeur, _) = ctx.typography.measure_text(slice, font, style.face);
        if fragment.emphasis.code() && !plate {
            if let Some(lm) = ctx
                .typography
                .font(style.face)
                .horizontal_line_metrics(font)
            {
                let (pad_x, pad_y) = (font * CODE_PAD_X, font * CODE_PAD_Y);
                let haut = at.1 + font - lm.ascent - pad_y;
                let boite = (
                    x - pad_x,
                    haut,
                    largeur + pad_x * 2.0,
                    lm.ascent - lm.descent + pad_y * 2.0,
                );
                v.rectangle(boite, font * CODE_RADIUS, ctx.theme.code_bg);
            }
        }
        v.texte(ctx.typography, (x, at.1), slice, style);
        let fin = x + largeur;
        let epaisseur = (font * STRIKE_WIDTH).max(1.0);
        if fragment.emphasis.link() {
            let metrics = ctx
                .typography
                .font(style.face)
                .horizontal_line_metrics(font);
            let creux = metrics.map_or(font * STRIKE_WIDTH * 2.0, |m| -m.descent / 2.0);
            let trait_ = (x, at.1 + font + creux, fin - x, epaisseur);
            v.rectangle(trait_, 0.0, style.color);
        }
        if fragment.emphasis.strike() {
            let x_height = ctx.typography.font(style.face).metrics('x', font).height as f32;
            let trait_ = (x, at.1 + font - x_height / 2.0, fin - x, epaisseur);
            v.rectangle(trait_, 0.0, style.color);
        }
        x = fin;
    }
    x
}

#[cfg(test)]
mod tests {
    use super::CODE_PAD_X;
    use crate::typography::{Face, Typography};

    /// **Le fond d'un `code` laisse voir l'espace qui le sépare du mot voisin** (fiche 530) : au
    /// moins un tiers en reste, à toutes les graisses où l'on écrit autour de lui.
    #[test]
    fn code_530_le_fond_ne_touche_pas_le_mot_d_a_cote() {
        let typo = Typography::new();
        for face in [Face::Regular, Face::Bold] {
            let espace = typo.advance(' ', 14.0, face);
            let reste = espace - 14.0 * CODE_PAD_X;
            assert!(reste >= espace / 3.0, "{face:?} : {reste} sur {espace}");
        }
    }
}
