//! **Les annotations en SVG** (P5, fiche 69) : la sœur de [`super::draw_annotations`], dans le
//! même ordre — le contenu des cartes d'abord, à leur rang ; puis, dans l'ordre du tableau, ce
//! qui passe au-dessus : les réglettes des cartes, les pense-bêtes et la leur, les flèches,
//! leurs libellés et leurs badges. Rien de ce qui
//! se choisit ou s'édite : un export n'a ni sélection ni saisie.

use super::{carte_de, Clip, Pass};
use crate::params::ViewPass;
use crate::renderer::arrow::{fleche_en_svg, Fleche, NoeudsDuRendu};
use crate::renderer::card::vecteurs::carte_en_vecteurs;
use crate::renderer::domain::reglette;
use crate::renderer::note::svg::sticky_en_svg;
use crate::renderer::surface::Vecteurs;
use crate::renderer::svg::Svg;
use crate::renderer::PaintKit;
use glucose_core::arrow;
use glucose_core::store::Store;
use glucose_core::types::Annotation;

/// Ce que lit le dessin d'une annotation, à l'export : ni saisie, ni poignées.
fn passe_d_export<'a>(kit: PaintKit<'a>, pass: ViewPass<'a>, taille: (u32, u32)) -> Pass<'a> {
    Pass {
        typography: kit.typography,
        math: kit.math,
        mises_en_page: kit.mises_en_page,
        tints: kit.tints,
        theme: kit.theme,
        vp: pass.vp,
        scale: pass.echelle(),
        clip: Clip::nouveau(
            (taille.0 as f32, taille.1 as f32),
            pass.header_h,
            pass.echelle(),
        ),
        poignees: false,
    }
}

/// **Écrit les annotations visibles** de la passe.
pub(in crate::renderer) fn annotations_en_svg(
    (kit, store, pass): (PaintKit<'_>, &Store, ViewPass<'_>),
    taille: (u32, u32),
    svg: &mut Svg,
) {
    let Some(board) = pass.board else {
        return;
    };
    let ctx = passe_d_export(kit, pass, taille);
    let papier = crate::renderer::card::papier_du(kit);
    let visibles = || pass.visibles_de(board).annotations();
    for ann in visibles() {
        if let Some(carte) = carte_de(
            (kit.sens, kit.defilement),
            (ann, store),
            (papier, &[]),
            None,
        ) {
            carte_en_vecteurs(&ctx, carte, svg);
        }
    }
    let noeuds = NoeudsDuRendu {
        board,
        index: Some(pass.index),
        typographie: kit.typography,
        math: kit.math,
        contournement: pass.contournement,

        vues: pass.vues,
    };
    // La réglette d'un nœud, juste après lui, comme au canevas.
    let reglette = |svg: &mut Svg, (x, y): (f64, f64), ann: &Annotation| {
        let (sx, sy) = ctx.vp.vers_l_ecran((x, y));
        let mut vecteurs = Vecteurs {
            svg,
            typographie: kit.typography,
        };
        let coin = (sx as f32, sy as f32);
        reglette(&mut vecteurs, kit.tints, ctx.scale, coin, ann.domains());
    };
    // L'export n'a pas de souris : la présence d'un lien y est sa densité (LIEN-4).
    let densite = crate::renderer::arrow::presence::densite(
        crate::renderer::arrow::presence::liens_a_l_ecran(pass.visibles, noeuds.board),
    );
    // Un export montre le document, jamais la lentille de la frise chronologique (ESTOMPE-1) : il
    // lit une copie neuve (`copie_a_exporter`), qui n'en a pas — ce qui suit la lit tout de même.
    for ann in visibles() {
        let export = store.presence(ann.regard());
        match ann {
            Annotation::Text { x, y, .. } => reglette(svg, (*x, *y), ann),
            Annotation::Sticky { x, y, .. } => {
                sticky_en_svg(&ctx, (ann, kit.defilement), svg);
                reglette(svg, (*x, *y), ann);
            }
            Annotation::Arrow { predicate, .. } => {
                fleche_et_ses_mots(
                    &ctx,
                    kit.sens,
                    (ann, predicate.is_some()),
                    (pass, noeuds),
                    (densite, export),
                    svg,
                );
            }
            _ => {}
        }
    }
}

/// Une flèche, son libellé et le badge de ce qu'elle dit. `qualifiee` : elle porte un prédicat.
fn fleche_et_ses_mots(
    ctx: &Pass<'_>,
    sens: &crate::renderer::sens::SensDesTextes,
    (ann, qualifiee): (&Annotation, bool),
    dans: (ViewPass<'_>, NoeudsDuRendu<'_>),
    (densite, export): (f32, f32),
    svg: &mut Svg,
) {
    let Some(fleche) = Fleche::de(sens, ann, dans, (false, false, densite, export)) else {
        return;
    };
    // Un groupe par flèche, qui porte son nom : la page web d'un export la retrouve
    // sous le doigt (EXPORT-HTML-1).
    let id = crate::renderer::svg::echapper(ann.id());
    svg.poser(&format!(r#"<g class="fleche" data-id="{id}">"#));
    fleche_en_svg(&fleche, (&ctx.vp, ctx.scale), svg);
    let Some(milieu) = arrow::milieu_du_trace(&fleche.morceaux) else {
        svg.poser("</g>");
        return;
    };
    let etiquette = crate::renderer::arrow_label::montre_une_etiquette(ann, None);
    let (r, g, b) = fleche.teintes.milieu;
    let encre = tiny_skia::Color::from_rgba8(r, g, b, 255);
    let les_deux = etiquette && qualifiee;
    crate::renderer::arrow_label::etiquette_en_svg(ctx, svg, (milieu, encre), ann, les_deux);
    if let Some(centre) = crate::renderer::predicate::centre_du_badge(ann, milieu, etiquette) {
        crate::renderer::predicate::predicat_en_svg(ctx, svg, centre, ann);
    }
    svg.poser("</g>");
}
