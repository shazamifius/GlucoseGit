//! **Une carte de texte en dessin vectoriel** (P5 fiche 69, P8 fiche 73) : le contenu de
//! [`super::draw_card_contenu`] — la même mise en page, posée par [`super::poser`], dans le même
//! ordre : la brume, le fond des passages qui brillent, puis chaque ligne — sa plaque, son
//! ornement, le surlignage de la sélection, son texte.
//!
//! L'export SVG l'écrit ; de près, la carte graphique la dessine (fiche 73). Ce qui la distingue
//! du canevas n'est que la façon de poser une lettre : depuis son contour, à sa place exacte.
//!
//! Sa lueur n'est pas ici : comme au canevas, toutes les lueurs passent avant toutes les cartes
//! (LUEUR-3, `halo/svg.rs`, fiche 70). Une ligne qui ne peut pas toucher l'écran ne se parcourt
//! pas (LIGNE-1).

use super::habit::{boite_de_la_carte, voile_de_la_carte};
use super::numeros::numero_de_ligne;
use super::ornament::{ornement_en_vecteurs, plaque_de_code, separation_de_rangee, ORDINAL_MAX};
use super::{encre_de_la_ligne, poser, CardLayout, TextCard};
use crate::renderer::pass::Pass;
use crate::renderer::richtext::draw::{boite_de_la_selection, ligne_en_vecteurs};
use crate::renderer::richtext::{font_of, indent_of, TextLayout, VisualLine};
use crate::renderer::scale::rangee;
use crate::renderer::vectoriel::Vectoriel;
use glucose_core::text::{BlockKind, Selection};
use tiny_skia::Color;

/// **Dessine cette carte** : sa brume, puis son texte — au-dessus du seuil de détail (SCALE-2), ses
/// lettres ; au-dessous, sur la carte graphique, le gris de ses lignes et ce qui n'est pas une
/// lettre (GRIS-1, fiche 95), les mêmes formes que le canevas. Le SVG garde ses lettres.
pub(in crate::renderer) fn carte_en_vecteurs<V: Vectoriel>(ctx: &Pass, card: TextCard, v: &mut V) {
    let gris = !ctx.scale.draws_detail() && v.a_des_pixels();
    carte_en_formes(ctx, card, v, gris);
}

/// **Cette carte en son gris, quelle que soit l'échelle** : la brume et les barres de ses lignes,
/// jamais ses lettres. Ce que la carte pose en attendant la texture d'un nœud qui vient de passer
/// le seuil de détail (🐞 71) : quelques formes par nœud, pas une courbe par lettre.
pub(in crate::renderer) fn carte_en_gris<V: Vectoriel>(ctx: &Pass, card: TextCard, v: &mut V) {
    carte_en_formes(ctx, card, v, true);
}

fn carte_en_formes<V: Vectoriel>(ctx: &Pass, card: TextCard, v: &mut V, gris: bool) {
    let Some((text, layout, at)) = poser(ctx, &card) else {
        return;
    };
    // Serrée, ses seules lignes montrées (🐞 192 A) : les formes ne se découpent pas.
    let text = super::defile::fenetree(&text, layout.fenetre);
    // La brume : la forme même que le canevas remplit, de la couleur qu'il compose.
    if let Some([r, g, b]) = voile_de_la_carte(&card) {
        let voile = Color::from_rgba(r, g, b, 1.0).unwrap_or(Color::BLACK);
        let boite = boite_de_la_carte(at, (layout.width, layout.height));
        v.rectangle(boite, layout.radius, voile);
    }
    if let Some(t) = super::contour::trait_de_la_carte((ctx, !gris), at, &layout, &card) {
        t.en_vecteurs(v);
    }
    passages_en_vecteurs(ctx, v, &text, &card);
    // Le SVG, qui n'a pas de pixels, garde ses lettres à toute distance (fiche 96).
    if gris {
        super::gris::gris_en_vecteurs(ctx, v, at, (&layout, &text, &card));
    } else {
        corps_en_vecteurs(ctx, v, at, &layout, &text, &card);
    }
    if ctx.scale.draws_detail() {
        super::signe::en_vecteurs(ctx, v, at, &layout, ctx.theme.text_muted);
    }
}

/// Le fond des passages qui brillent, de près comme de loin.
fn passages_en_vecteurs<V: Vectoriel>(ctx: &Pass, v: &mut V, text: &TextLayout, card: &TextCard) {
    if let Some(e) = card.eclaires.filter(|_| card.editing.is_none()) {
        let passages = crate::renderer::passages::troncons(
            (ctx.typography, ctx.math),
            (text, card.body, card.size.0),
            e.plages,
        );
        let pose = crate::renderer::passages::Pose {
            origine: card.origin,
            vp: ctx.vp,
            echelle: ctx.scale,
        };
        crate::renderer::passages::cadres_en_vecteurs(v, pose, &passages, (e.teinte, e.style));
    }
}

/// Le corps de près : chaque ligne qui peut toucher ce qu'on voit.
fn corps_en_vecteurs<V: Vectoriel>(
    ctx: &Pass,
    v: &mut V,
    at: (f32, f32),
    layout: &CardLayout,
    text: &TextLayout,
    card: &TextCard,
) {
    let selection = card.editing.map(|s| s.selection).unwrap_or_default();
    let mut y = at.1 + layout.pad_y;
    for (rang, line) in text.lines.iter().enumerate() {
        let (haut, bas) = bande_d_une_ligne(&text.lines, rang, y, layout.line_height);
        if v.voit_la_bande(haut, bas) {
            let gauche = (at.0 + layout.pad_x, y);
            let separation = separation_de_rangee(text, rang, gauche, layout, card.tint);
            if let Some((boite, encre)) = separation {
                v.rectangle_net(boite, encre);
            }
            ligne_en_vecteurs_de_carte(ctx, v, (at.0, y), layout, (text, line), (card, selection));
        }
        y += layout.line_height;
    }
}

/// **LIGNE-1 — ce qu'une ligne peut dessiner** : sa boîte, une hauteur de ligne au-dessus et
/// au-dessous ; et toutes les lignes qu'une formule réserve — seule, elle s'y dessine centrée ([`crate::renderer::richtext::place_d_une_formule`]).
///
/// # Pourquoi une hauteur de ligne, et pourquoi elle suffit
///
/// Un nœud de dix-sept mille mots, vu de près, se parcourait en entier à chaque image, lettre
/// par lettre, avant que chaque lettre hors de l'écran soit écartée : 10,5 ms (fiche 73 § 7).
/// Une ligne ne dessine que des glyphes et des rectangles posés sur elle ; ce qui en sort, c'est
/// l'encre d'un glyphe plus haut ou plus bas que sa ligne, et la plaque d'un `code` qui la déborde
/// de sa marge. L'épreuve `test_ligne_1_rien_ne_sort_d_une_ligne_de_plus_d_une_ligne` le
/// vérifie sur les tables de **toutes** les polices embarquées, à toutes les tailles de ligne,
/// titres compris : la borne n'est pas choisie, elle est prouvée — et une police neuve qui la
/// violerait la ferait tomber.
pub(super) fn bande_d_une_ligne(
    lignes: &[VisualLine],
    rang: usize,
    y: f32,
    hauteur_de_ligne: f32,
) -> (f32, f32) {
    let ligne = &lignes[rang];
    // Les rangs sans texte du même paragraphe : ceux qu'une formule s'est réservés.
    let rang_reserve =
        |l: &&VisualLine| l.fragments.is_empty() && l.paragraph_start == ligne.paragraph_start;
    let dessous = lignes[rang + 1..].iter().take_while(rang_reserve).count();
    let dessus = lignes[..rang].iter().rev().take_while(rang_reserve).count();
    // La formule d'un paragraphe entier se dessine depuis sa première ligne, vers le bas
    // seulement ; une formule dans la phrase monte et descend de sa ligne (FORMULE-5).
    let (dessus, dessous) = match ligne.kind {
        BlockKind::Math { .. } if ligne.first => (0, dessous),
        BlockKind::Math { .. } => (0, 0),
        _ if ligne.fragments.is_empty() => (0, 0),
        _ => (dessus, dessous),
    };
    (
        y - (dessus + 1) as f32 * hauteur_de_ligne,
        y + (dessous + 2) as f32 * hauteur_de_ligne,
    )
}

#[cfg(test)]
mod tests;

/// Une ligne : sa plaque, son ornement — qui remplace un signe au repos (MODE-1) —, le
/// surlignage de la sélection, son texte.
fn ligne_en_vecteurs_de_carte<V: Vectoriel>(
    ctx: &Pass,
    v: &mut V,
    (left, y): (f32, f32),
    layout: &CardLayout,
    (text, line): (&TextLayout, &VisualLine),
    (card, selection): (&TextCard, Selection),
) {
    let gauche = left + layout.pad_x;
    let debut = gauche + indent_of(line.kind, layout.indent);
    if line.kind == BlockKind::Code {
        v.rectangle_net(
            rangee(plaque_de_code((gauche, y), layout)),
            ctx.theme.code_bg,
        );
        let mut buf = [0u8; ORDINAL_MAX];
        let marge = numero_de_ligne(ctx, (gauche, y), layout, (text, line), &mut buf);
        if let Some((numero, place, style)) = marge {
            v.texte(ctx.typography, place, numero, style);
        }
    }
    if card.editing.is_none()
        && ornement_en_vecteurs(ctx, v, (gauche, debut, y), layout, (line, card))
    {
        return;
    }
    let font = font_of(line.kind, layout.font);
    if let Some(boite) = boite_de_la_selection(
        ctx,
        (debut, y),
        (text, line),
        (font, layout.line_height),
        (card.body, selection),
    ) {
        v.rectangle(boite, 0.0, ctx.theme.text_selection);
    }
    let encre = encre_de_la_ligne(ctx, line, card);
    ligne_en_vecteurs(ctx, v, (debut, y), (text, line), (font, encre), card.body);
}
