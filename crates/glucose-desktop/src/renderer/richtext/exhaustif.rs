//! **La mise en page d'un texte court, sans corpus choisi à la main.** Toutes les chaînes de
//! cinq signes tirés des marques (étoile, dollar, barre, dièse, tiret, retour à la ligne), d'une
//! lettre, d'une espace et d'un accent (deux octets), posées dans une boîte étroite qui force le
//! reflux, au repos et en édition : jamais de panique, des lignes qui se suivent sans trou, des
//! fragments sur des frontières de caractères, un x fini qui ne recule jamais, et un clic qui
//! retombe dans sa ligne, sur une frontière.

use super::hit::{offset_to_x, x_to_offset};
use super::{font_of, layout_rich_text, TextBox, TextMode};
use crate::renderer::card::text_box;
use crate::renderer::math::MathRenderer;
use crate::typography::Typography;

#[test]
fn test_la_mise_en_page_tient_sur_toutes_les_chaines_courtes() {
    const SIGNES: [&str; 10] = ["*", "$", "|", "#", "-", "\n", "a", " ", "é", "\\"];
    const LONGUEUR: u32 = 5;
    let typo = Typography::new();
    let maths = MathRenderer::new();
    let boite = TextBox {
        usable: 40.0,
        ..text_box(80.0)
    };
    let mut fragments = 0usize;
    let mut formules = 0usize;
    for n in 0..SIGNES.len().pow(LONGUEUR) {
        let mut source = String::new();
        let mut reste = n;
        for _ in 0..LONGUEUR {
            source.push_str(SIGNES[reste % SIGNES.len()]);
            reste /= SIGNES.len();
        }
        for mode in [TextMode::Rendered, TextMode::Source] {
            let layout = layout_rich_text(&typo, &maths, &source, boite, mode);
            let mut at = 0;
            for line in &layout.lines {
                assert!(
                    line.start >= at && line.end >= line.start,
                    "lignes en désordre dans {source:?} ({mode:?})"
                );
                at = line.end;
                let corps = font_of(line.kind, 14.0);
                // Un clic, où qu'il tombe, pose le curseur dans sa ligne, sur une frontière.
                for clic in [-5.0, 0.0, 3.0, 17.0, 33.0, 1000.0] {
                    let o = x_to_offset(&typo, &layout, line, &source, clic, corps);
                    assert!(
                        source.is_char_boundary(o) && o >= line.start && o <= line.end,
                        "clic à {clic} : {o} hors de {}..{} dans {source:?} ({mode:?})",
                        line.start,
                        line.end
                    );
                }
                let mut x_prec = 0.0_f32;
                for f in layout.fragments_of(line) {
                    assert!(
                        f.start <= f.end
                            && f.end <= source.len()
                            && source.is_char_boundary(f.start)
                            && source.is_char_boundary(f.end),
                        "fragment {}..{} dans {source:?} ({mode:?})",
                        f.start,
                        f.end
                    );
                    fragments += 1;
                    if f.formule.is_some() {
                        formules += 1;
                    }
                    let x = offset_to_x(&typo, &layout, line, &source, f.end, corps);
                    assert!(x.is_finite(), "x infini dans {source:?} ({mode:?})");
                    assert!(
                        x + 0.01 >= x_prec || f.tab >= 0.0,
                        "x recule ({x_prec} puis {x}) dans {source:?} ({mode:?})"
                    );
                    x_prec = x;
                }
            }
        }
    }
    // La garde : l'épreuve a vraiment posé du texte, elle n'a pas tourné à vide.
    assert!(formules > 1000, "seulement {formules} formules en ligne");
    assert!(fragments > 100_000, "seulement {fragments} fragments");
}
