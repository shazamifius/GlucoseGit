//! CODE-3 — les numéros d'un script : lesquels, où, et la même chose sur les trois voies du dessin.

use super::*;
use crate::renderer::card::defile::{fenetree, Fenetre};
use crate::renderer::card::vecteurs::carte_en_vecteurs;
use crate::renderer::card::{card_text_layout, draw_card_contenu, TextCard, TextMode, PAD_X};
use crate::renderer::pass::Clip;
use crate::renderer::scale::WorldScale;
use crate::renderer::vectoriel::Releve;
use crate::renderer::Renderer;
use tiny_skia::Pixmap;

/// Un langage que rien ne colore : seuls les numéros distinguent les deux cartes.
const SCRIPT: &str = "### a.vim\n\n```vim\ndef f():\n\n    return 'une ligne trop longue pour tenir dans la carte'\n```";
/// Les mêmes lettres, dans un bloc qui n'est pas le fichier que son titre annonce.
const TEXTE: &str = "### a.vim\n\n```vam\ndef f():\n\n    return 'une ligne trop longue pour tenir dans la carte'\n```";
const ECRAN: (u32, u32) = (400, 300);

fn page(source: &str, mode: TextMode) -> TextLayout {
    let r = Renderer::new();
    card_text_layout(r.kit().typography, r.kit().math, source, 240.0, mode)
}

fn numeros(page: &TextLayout) -> Vec<u32> {
    page.lines
        .iter()
        .map(|l| l.numero)
        .filter(|&n| n > 0)
        .collect()
}

/// Joue `f` avec de quoi dessiner, le coin du monde à (50, 20) de l'écran.
fn avec<T>(zoom: f64, f: impl FnOnce(&Pass) -> T) -> T {
    let renderer = Renderer::new();
    let (kit, scale) = (renderer.kit(), WorldScale::new(zoom, 1.0));
    f(&Pass {
        typography: kit.typography,
        math: kit.math,
        mises_en_page: kit.mises_en_page,
        tints: kit.tints,
        theme: kit.theme,
        vp: glucose_core::types::Viewport {
            x: 50.0,
            y: 20.0,
            scale: zoom,
        },
        scale,
        clip: Clip::nouveau((ECRAN.0 as f32, ECRAN.1 as f32), 0.0, scale),
        poignees: true,
    })
}

fn carte(body: &str) -> TextCard<'_> {
    TextCard {
        origin: (0.0, 0.0),
        size: (240.0, 0.0),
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

/// Une ligne du fichier, un numéro : la ligne vide a le sien, la ligne repliée n'en a qu'un — au repos comme en écrivant.
#[test]
fn code_3_une_ligne_du_fichier_un_numero() {
    for mode in [TextMode::Rendered, TextMode::Source] {
        let p = page(SCRIPT, mode);
        assert_eq!(numeros(&p), [1, 2, 3]);
        assert_eq!(p.numeros, 3);
        let code = p.lines.iter().filter(|l| l.kind == BlockKind::Code);
        assert!(code.count() > 3, "la dernière ligne doit se replier");
        assert_eq!(numeros(&page(TEXTE, mode)), [0u32; 0]);
    }
}

/// Une carte serrée montre les numéros de ses lignes, pas ceux d'un script qui commencerait là.
#[test]
fn code_3_une_carte_qui_defile_garde_ses_numeros() {
    let p = page(SCRIPT, TextMode::Rendered);
    let rang = p
        .lines
        .iter()
        .position(|l| l.numero == 2)
        .expect("la ligne 2");
    let montree = fenetree(&p, Fenetre::dans(p.lines.len(), 2, rang)).into_owned();
    assert_eq!(numeros(&montree), [2, 3]);
    assert_eq!(montree.numeros, 3);
}

/// Le numéro tient dans la marge, cadré à droite, sur la ligne de base du code ; tous ceux d'un script ont le même corps.
#[test]
fn code_3_le_numero_tient_dans_la_marge() {
    let modele = page(SCRIPT, TextMode::Rendered);
    let premiere = modele
        .lines
        .iter()
        .find(|l| l.numero == 1)
        .expect("la ligne 1");
    let layout = CardLayout::text_card(240.0, 120.0, 4);
    avec(1.0, |ctx| {
        for total in [9, 10, 99, 100, 1_000, 12_000, 1_000_000] {
            let text = TextLayout {
                numeros: total,
                ..modele.clone()
            };
            let poser = |numero| {
                let line = VisualLine {
                    numero,
                    ..premiere.clone()
                };
                let mut buf = [0u8; ORDINAL_MAX];
                let (label, at, style) =
                    numero_de_ligne(ctx, (PAD_X, 0.0), &layout, (&text, &line), &mut buf)
                        .expect("une ligne numérotée");
                assert_eq!(label, numero.to_string());
                let (large, _) = ctx.typography.measure_text(label, style.size, style.face);
                assert!(
                    (at.1 + style.size - layout.font).abs() < 1e-3,
                    "sa ligne de base"
                );
                (at.0, at.0 + large, style.size)
            };
            let (un, dernier) = (poser(1), poser(total));
            assert!(
                dernier.0 > 0.0 && dernier.1 < PAD_X,
                "{total} sort de la marge : {dernier:?}"
            );
            assert!((un.1 - dernier.1).abs() < 0.01, "{total} : cadrés à droite");
            assert_eq!(un.2, dernier.2, "{total} : un seul corps");
        }
    });
}

/// **Le canevas et le dessin vectoriel** (la carte graphique, le SVG) : trois numéros de plus, et rien d'autre — le code est au
/// même pixel que dans une carte sans numéros. De loin, où ils ne se liraient pas, ils n'existent pas.
#[test]
fn code_3_chaque_voie_montre_les_numeros_et_eux_seuls() {
    for (zoom, attendus) in [(1.0, 3), (0.2, 0)] {
        let releve = |body| {
            avec(zoom, |ctx| {
                let mut r = Releve::nouveau((ECRAN.0 as f32, ECRAN.1 as f32));
                carte_en_vecteurs(ctx, carte(body), &mut r);
                r.primitives.len()
            })
        };
        assert_eq!(
            releve(SCRIPT),
            releve(TEXTE) + attendus,
            "en vecteurs, à {zoom}"
        );
        let peinte = |body| {
            avec(zoom, |ctx| {
                let mut p = Pixmap::new(ECRAN.0, ECRAN.1).expect("une image");
                draw_card_contenu(ctx, &mut p.as_mut(), carte(body));
                p
            })
        };
        let (a, b) = (peinte(SCRIPT), peinte(TEXTE));
        let code = 50 + (f64::from(PAD_X) * zoom) as usize;
        let mut dans_la_marge = 0;
        for (i, (x, y)) in a.pixels().iter().zip(b.pixels()).enumerate() {
            if x != y {
                assert!(i % (ECRAN.0 as usize) < code, "à {zoom}, le code a changé");
                dans_la_marge += 1;
            }
        }
        assert_eq!(dans_la_marge > 0, attendus > 0, "sur le canevas, à {zoom}");
    }
}
