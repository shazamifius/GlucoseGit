// Les émojis s'écrivent ici par leur code : FONT-1 veut que chaque lettre des chaînes du bureau soit dans Inter.
use super::*;
use crate::typography::choix::COULEUR;
use crate::typography::{Face, Typography};

const FAMILLE: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";

fn caracteres(texte: &str) -> Vec<char> {
    signes(texte).map(|(_, c)| c).collect()
}

/// **Une famille, un drapeau, un ton de peau, une touche : un signe chacun**, de la largeur d'un émoji,
/// avec ou sans le sélecteur « en émoji ». Un texte ordinaire ne change pas.
#[test]
fn test_signes_1_une_suite_est_un_seul_dessin() {
    let typo = Typography::new();
    let un = typo.measure_text("\u{1F600}", 20.0, Face::Regular).0;
    for suite in [
        FAMILLE,
        "\u{1F1EB}\u{1F1F7}",
        "\u{1F44D}\u{1F3FD}",
        "1\u{FE0F}\u{20E3}",
        "1\u{20E3}",
        "❤\u{FE0F}\u{200D}\u{1F525}",
    ] {
        assert_eq!(signes(suite).count(), 1, "{suite}");
        assert_eq!(
            typo.measure_text(suite, 20.0, Face::Regular).0,
            un,
            "{suite}"
        );
        let entoure = format!("é{suite}{suite}b");
        let ou: Vec<usize> = signes(&entoure).map(|(i, _)| i).collect();
        assert_eq!(ou, [0, 2, 2 + suite.len(), 2 + 2 * suite.len()]);
    }
    let courant = "L'été, « déjà » : 1 #\nfin \u{1F600} ❤ é";
    assert!(signes(courant).eq(courant.char_indices()));
}

/// **Chaque suite de la liste a son dessin en couleur**, et la liste est triée : la recherche la trouve.
#[test]
fn test_signes_2_chaque_suite_a_son_dessin() {
    let typo = Typography::new();
    assert!(composes().is_sorted() && composes().len() > 2_500);
    let mut vus = std::collections::HashSet::new();
    for suite in composes() {
        let [dessin] = caracteres(suite)[..] else {
            panic!("{suite} : plusieurs signes");
        };
        let glyphe = typo.choix(dessin, Face::Regular);
        assert_eq!(glyphe.0, COULEUR, "{suite}");
        assert!(
            typo.couches(dessin, Face::Regular)
                .iter()
                .all(|c| c.couleur.is_some()),
            "{suite} : sans couleur"
        );
        assert!(vus.insert(glyphe), "{suite} : le dessin d'une autre");
    }
}

/// **Une suite inconnue garde ses caractères**, et un caractère d'usage privé écrit dans un texte ne se
/// déguise pas en drapeau.
#[test]
fn test_signes_3_l_inconnu_reste_ce_qu_il_est() {
    for inconnue in [
        "\u{1F600}\u{200D}\u{1F680}",
        "\u{1F1EB}",
        "e\u{301}",
        "\u{1F1FF}\u{1F1FF}",
    ] {
        assert!(signes(inconnue).eq(inconnue.char_indices()), "{inconnue}");
    }
    for prive in ["\u{F0000}", "\u{102764}"] {
        assert_eq!(caracteres(prive), [char::REPLACEMENT_CHARACTER]);
    }
}

/// **Un clic, une coupe, un mot tronqué ne tombent jamais au milieu d'une famille.**
#[test]
fn test_signes_4_rien_ne_coupe_une_famille() {
    let texte = FAMILLE.repeat(6);
    let typo = Typography::new();
    let avance = |_: usize, c: char| typo.advance(c, 20.0, Face::Regular);
    let lignes = crate::renderer::wrap::wrap_paragraph(&texte, 60.0, avance);
    assert!(lignes.len() > 1);
    for (a, b) in lignes {
        assert_eq!((a % FAMILLE.len(), b % FAMILLE.len()), (0, 0));
    }
    let court = crate::renderer::wrap::tronquer(&texte, 80.0, |c| avance(0, c));
    let garde = court.strip_suffix('…').expect("coupé");
    assert!(
        !garde.is_empty() && garde.len() % FAMILLE.len() == 0,
        "{court}"
    );
}

/// **« ❤️ » demande l'émoji** : il se dessine en couleur ; sans le sélecteur, c'est la lettre du visage,
/// à l'encre du texte. Un chiffre suivi du sélecteur reste un chiffre.
#[test]
fn test_signes_5_le_selecteur_demande_la_couleur() {
    let typo = Typography::new();
    let glyphe = |t: &str| {
        let lus = caracteres(t);
        assert_eq!(lus.len(), 1, "{t}");
        typo.choix(lus[0], Face::Regular)
    };
    assert_eq!(glyphe("❤\u{FE0F}").0, COULEUR);
    assert_eq!(glyphe("❤").0, Face::Regular.index());
    assert_eq!(glyphe("1\u{FE0F}"), glyphe("1"));
}
