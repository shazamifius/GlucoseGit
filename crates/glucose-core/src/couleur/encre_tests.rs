//! Les épreuves de l'encre (fiche 683).

use super::*;

const NUIT: Rgb = (13, 13, 13);
const FEUILLE: Rgb = (255, 255, 255);

/// Tout le cube des couleurs, par pas de 51.
fn toutes() -> impl Iterator<Item = Rgb> {
    let pas = || (0..=5u8).map(|i| i * 51);
    pas().flat_map(move |r| pas().flat_map(move |g| pas().map(move |b| (r, g, b))))
}

#[test]
fn encre_683_le_contraste_est_celui_de_wcag() {
    assert!((contraste((0, 0, 0), FEUILLE) - 21.0).abs() < 1e-9);
    assert!((contraste(NUIT, NUIT) - 1.0).abs() < 1e-9);
    // Le gris #767676, le plus clair qui tienne 4,5 pour 1 sur du blanc.
    let g = contraste((0x76, 0x76, 0x76), FEUILLE);
    assert!((4.5..4.6).contains(&g), "{g}");
}

/// **Toute couleur se lit**, à 7 pour 1 sur chaque fond, de nuit comme sur une feuille, et garde sa nuance.
#[test]
fn encre_683_toute_couleur_se_lit_et_garde_sa_nuance() {
    for fonds in [[NUIT, (40, 40, 40)], [FEUILLE, (226, 226, 226)]] {
        for teinte in toutes() {
            let e = encre(teinte, &fonds);
            for f in fonds {
                let c = contraste(e, f);
                assert!(c >= CONTRASTE_DE_LECTURE, "{teinte:?} → {e:?} : {c}");
            }
            let (avant, apres) = (Oklch::des_octets(teinte), Oklch::des_octets(e));
            // Au même point du cercle : l'écart de nuance, à la chroma qui reste, ne se voit pas.
            let tournee = Oklch {
                h: avant.h,
                ..apres
            };
            let ecart = apres.distance(tournee);
            assert!(
                ecart < DIFFERENCE_A_PEINE_VISIBLE,
                "{teinte:?} → {e:?} : {ecart}"
            );
        }
    }
}

/// **Elle ne bouge que s'il le faut, et de pas plus qu'il ne faut** : une couleur lisible reste elle-même ; une autre s'arrête au seuil.
#[test]
fn encre_683_elle_ne_bouge_que_du_necessaire() {
    let clair = (0xfb, 0xbf, 0x24);
    assert_eq!(encre(clair, &[NUIT]), clair);
    let bleu = encre((0x1e, 0x3a, 0x8a), &[NUIT]);
    let c = contraste(bleu, NUIT);
    assert!((7.0..7.2).contains(&c), "{bleu:?} : {c}");
    // Aussi vive que l'écran le permet : un bleu de nuit reste un bleu.
    assert!(Oklch::des_octets(bleu).c > 0.09, "{bleu:?}");
}

/// Sur un gris moyen, rien n'atteint 7 pour 1 : le bout qui s'y lit le mieux, blanc ou noir, sans tourner sans fin.
#[test]
fn encre_683_un_fond_moyen_recoit_le_meilleur_des_deux_bouts() {
    assert_eq!(encre((200, 40, 40), &[(100, 100, 100)]), (255, 255, 255));
    assert_eq!(encre((200, 40, 40), &[(140, 140, 140)]), (0, 0, 0));
}
