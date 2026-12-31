//! SCALE-4 (🐞 230, fiche 483) : les rangées d'une pile de lignes se touchent, sans pixel vide ni doublé.

use super::Filets;
use crate::renderer::card::vecteurs::carte_en_vecteurs;
use crate::renderer::card::{card_text_layout, draw_card_contenu, TextCard, TextMode};
use crate::renderer::pass::{Clip, Pass};
use crate::renderer::richtext::draw::{boite_de_la_selection, draw_line_selection};
use crate::renderer::scale::WorldScale;
use crate::renderer::Renderer;
use glucose_core::text::Selection;
use tiny_skia::Pixmap;

const LARGEUR: f32 = 240.0;
const LIGNES: usize = 14;

/// Des zooms ronds et d'autres, chacun sur des écrans de plusieurs densités.
fn echelles() -> impl Iterator<Item = f64> {
    let densites = [1.0, 1.25, 1.5, 2.625];
    let zooms = [0.25, 0.5, 0.73, 1.0, 1.1, 1.37, 2.0];
    densites.into_iter().flat_map(move |d| zooms.map(|z| z * d))
}

/// Joue `f` avec de quoi dessiner à cette échelle, le monde décalé d'une fraction de pixel.
fn avec<T>(echelle: f64, f: impl FnOnce(&Pass) -> T) -> T {
    let renderer = Renderer::new();
    let (kit, scale) = (renderer.kit(), WorldScale::new(echelle, 1.0));
    f(&Pass {
        typography: kit.typography,
        math: kit.math,
        mises_en_page: kit.mises_en_page,
        tints: kit.tints,
        theme: kit.theme,
        vp: glucose_core::types::Viewport {
            x: 0.0,
            y: 0.3,
            scale: echelle,
        },
        scale,
        clip: Clip::nouveau((4_000.0, 4_000.0), 0.0, scale),
        poignees: true,
    })
}

fn carte(body: &str) -> TextCard<'_> {
    TextCard {
        origin: (0.0, 0.0),
        size: (LARGEUR, 0.0),
        body,
        tint: (120, 160, 220),
        encre: None,
        bord: Default::default(),
        fond: Some((20, 16, 16)),
        eclaires: None,
        selected: false,
        editing: None,
        defile: Default::default(),
    }
}

fn toile(echelle: f64) -> Pixmap {
    let cote = |monde: f64| (monde * echelle).ceil() as u32 + 4;
    Pixmap::new(cote(f64::from(LARGEUR)), cote(LIGNES as f64 * 30.0 + 80.0)).expect("une toile")
}

/// La colonne `x` de la toile, du haut de la première rangée au bas de la dernière, est d'une seule encre : ni trou, ni
/// pixel où deux rangées translucides se recouvrent.
fn d_un_seul_tenant(toile: &Pixmap, x: u32, rangees: &[(f32, f32, f32, f32)], quoi: &str) {
    let (haut, bas) = (rangees[0], rangees[LIGNES - 1]);
    let pile = haut.1 as u32..(bas.1 + bas.3) as u32;
    let encre = |y: u32| toile.pixel(x, y).expect("dans la toile");
    let sienne = encre(pile.start + 1);
    assert_ne!(sienne, encre(pile.end), "{quoi} : la pile se voit");
    let faute = pile.clone().find(|&y| encre(y) != sienne);
    assert_eq!(faute, None, "{quoi} : un filet, dans {pile:?}");
}

/// Le bas de chaque rangée est le haut de la suivante, au même nombre entier.
fn se_touchent(rangees: &[(f32, f32, f32, f32)], quoi: &str) {
    assert_eq!(rangees.len(), LIGNES, "{quoi}");
    for r in rangees.windows(2) {
        assert_eq!(r[0].1 + r[0].3, r[1].1, "{quoi}");
        assert_eq!(r[1].1.fract(), 0.0, "{quoi} : sur la grille");
    }
}

/// **Le fond d'un script et la barre d'une citation sont d'un seul tenant**, à toute échelle : sur le canevas, et tels
/// que la carte graphique et le SVG les reçoivent.
#[test]
fn bug_230_les_rangees_d_une_carte_se_touchent() {
    let code = format!("```vim\n{}```", "x\n".repeat(LIGNES));
    let citation = "> x\n".repeat(LIGNES);
    for echelle in echelles() {
        avec(echelle, |ctx| {
            for (nom, body) in [("script", &code), ("citation", &citation)] {
                let quoi = format!("{nom}, échelle {echelle}");
                let mut filets = Filets::default();
                carte_en_vecteurs(ctx, carte(body), &mut filets);
                se_touchent(&filets.0, &quoi);
                let mut t = toile(echelle);
                draw_card_contenu(ctx, &mut t.as_mut(), carte(body));
                // La plaque se lit à son bord droit, la barre à son bord gauche : aucune lettre n'y passe.
                let (x, _, large, _) = filets.0[0];
                let x = if nom == "script" {
                    x + large - 3.0
                } else {
                    x.round()
                };
                d_un_seul_tenant(&t, x as u32, &filets.0, &quoi);
            }
        });
    }
}

/// **Le surlignage d'une sélection aussi** : translucide, un pixel partagé entre deux lignes s'y voyait deux fois.
#[test]
fn bug_230_le_surlignage_d_une_selection_est_d_un_seul_tenant() {
    let source = "xxxx\n".repeat(LIGNES);
    let tout = Selection::spanning(0, source.len() - 1);
    for echelle in echelles() {
        avec(echelle, |ctx| {
            let quoi = format!("sélection, échelle {echelle}");
            let page =
                card_text_layout(ctx.typography, ctx.math, &source, LARGEUR, TextMode::Source);
            let (font, haute) = (ctx.scale.world(14.0), ctx.scale.world(19.6));
            let mut t = toile(echelle);
            let (mut y, mut boites) = (10.3, Vec::new());
            for ligne in page.lines.iter().take(LIGNES) {
                let (quelle, corps) = ((&page, ligne), (font, haute));
                draw_line_selection(ctx, &mut t.as_mut(), (0.0, y), quelle, corps, &source, tout);
                boites.extend(boite_de_la_selection(
                    ctx,
                    (0.0, y),
                    quelle,
                    corps,
                    (&source, tout),
                ));
                y += haute;
            }
            se_touchent(&boites, &quoi);
            d_un_seul_tenant(&t, 1, &boites, &quoi);
        });
    }
}
