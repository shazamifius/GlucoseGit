//! **Un pense-bête en SVG** (P5, fiche 69) : la sœur de [`super::draw_sticky`] — le papier, son
//! ombre et ses lignes, ou la pilule d'un opérateur ; la même mise en page, les mêmes couleurs.

use super::{
    document_color, operator_color, serre, sticky_text_layout, StickyLayout, PILL_BORDER,
    PILL_FILL_ALPHA, PILL_FONT,
};
use crate::renderer::card::defile::Defilement;
use crate::renderer::pass::Pass;
use crate::renderer::svg::{couleur, n, Svg};
use crate::typography::{Face, TextStyle};
use glucose_core::types::Annotation;

/// **Écrit ce pense-bête**, s'il en est un, défilé comme à l'écran.
pub(in crate::renderer) fn sticky_en_svg(
    ctx: &Pass,
    (ann, defilement): (&Annotation, &Defilement),
    svg: &mut Svg,
) {
    let Annotation::Sticky {
        x,
        y,
        text,
        color,
        bg_color,
        operator,
        ..
    } = ann
    else {
        return;
    };
    let Some((w, h)) = ann.size() else {
        return;
    };
    let layout = StickyLayout::new(w as f32, h as f32).scaled(ctx.scale);
    let (wx, wy) = ctx.vp.vers_l_ecran((*x, *y));
    let at = (wx as f32, wy as f32);
    if let Some(op) = operator {
        let c = operator_color(*op);
        let (teinte, _) = couleur(c);
        let rayon = layout.height / 2.0;
        let boite = (at.0, at.1, layout.width, layout.height);
        svg.rectangle(boite, rayon, (&teinte, f32::from(PILL_FILL_ALPHA) / 255.0));
        svg.poser(&format!(
            r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="none" stroke="{teinte}" stroke-width="{}"/>"#,
            n(at.0), n(at.1), n(layout.width), n(layout.height), n(rayon),
            n(ctx.scale.world(PILL_BORDER))
        ));
        let corps = ctx.scale.world(PILL_FONT);
        let mot = op.label();
        let (lw, lh) = ctx.typography.measure_text(mot, corps, Face::Bold);
        let style = TextStyle {
            size: corps,
            color: c,
            face: Face::Bold,
        };
        let place = (
            at.0 + (layout.width - lw) / 2.0,
            at.1 + (layout.height - lh) / 2.0,
        );
        svg.texte(ctx.typography, place, mot, style);
        return;
    }
    let fond = document_color(bg_color.as_deref()).unwrap_or(ctx.theme.sticky_yellow_bg);
    let encre = document_color(color.as_deref()).unwrap_or(ctx.theme.sticky_yellow_text);
    let ombre = couleur(ctx.theme.sticky_shadow);
    let papier = couleur(fond);
    let boite = (at.0, at.1, layout.width, layout.height);
    let decale = (
        at.0,
        at.1 + layout.shadow_offset,
        layout.width,
        layout.height,
    );
    svg.rectangle(decale, layout.radius, (&ombre.0, ombre.1));
    svg.rectangle(boite, layout.radius, (&papier.0, papier.1));
    let montre = (text.as_str(), defilement.premiere_ligne(ann.id()));
    lignes_en_svg(ctx, svg, (at, (w as f32, h as f32)), montre, encre);
}

/// **Les lignes que le papier montre**, à partir de `premiere` s'il défile, et le compte des autres
/// ([`serre`]).
fn lignes_en_svg(
    ctx: &Pass,
    svg: &mut Svg,
    (at, taille): ((f32, f32), (f32, f32)),
    (texte, premiere): (&str, usize),
    encre: tiny_skia::Color,
) {
    let mise = sticky_text_layout(ctx.typography, texte, taille.0);
    let lignes = (texte, mise.line_count());
    let papier = serre::papier_de(taille, lignes, premiere).scaled(ctx.scale);
    let style = TextStyle {
        size: papier.font,
        color: encre,
        face: Face::Regular,
    };
    let f = papier.fenetre;
    let montrees = (mise.lines.iter()).skip(f.premiere).take(f.visibles);
    for (k, l) in montrees.enumerate() {
        let coin = (
            at.0 + papier.pad_x,
            at.1 + papier.pad_y + k as f32 * papier.line_height,
        );
        svg.texte(ctx.typography, coin, &texte[l.start..l.end], style);
    }
    crate::renderer::card::signe::en_vecteurs(ctx, svg, at, &papier, encre);
}
