//! Ce qui s'imbrique sans fin se refuse, sur une petite pile, sans rien fermer (fiche 624).
//!
//! Ces épreuves tournent sur un fil dont la pile est comptée : une borne qui manque ne les fait
//! pas échouer, elle arrête tout l'exécutable des épreuves. C'est aussi ce qui arrivait à Glucose.

use crate::{layout, MathError, MathLayout, Mode};

/// Quatre fois moins que le plus petit fil où Glucose dessine (1 Mo) : la marge se garde.
const PETITE_PILE: usize = 256 << 10;

/// Bien au-delà de ce qu'une pile de 8 Mo tenait avant la borne.
const SANS_FIN: usize = 5_000;

fn sur_une_petite_pile(source: String) -> Result<MathLayout, MathError> {
    std::thread::Builder::new()
        .name("une_petite_pile".into())
        .stack_size(PETITE_PILE)
        .spawn(move || layout(&source, Mode::Display))
        .expect("un fil")
        .join()
        .expect("aucune panique")
}

fn imbriquee(ouvre: &str, ferme: &str, niveaux: usize) -> String {
    format!("{}x{}", ouvre.repeat(niveaux), ferme.repeat(niveaux))
}

/// Ce qui ouvre, ce qui ferme : avec accolades, sans, et par paires de commandes.
const FORMES: &[(&str, &str)] = &[
    ("{", "}"),
    ("\\frac{", "}{y}"),
    ("\\cfrac{1}{", "}"),
    ("\\sqrt{", "}"),
    ("x^{", "}"),
    ("\\left(", "\\right)"),
    ("\\begin{matrix}", "\\end{matrix}"),
    ("\\begin{cases}", "\\end{cases}"),
    ("\\begingroup ", "\\endgroup "),
    ("\\mathbf{", "}"),
    ("\\text{", "}"),
    ("\\text{$", "$}"),
    ("\\hat{", "}"),
    ("\\boxed{", "}"),
    ("\\underbrace{", "}_{y}"),
    ("\\mathchoice{a}{b}{c}{", "}"),
    ("{a\\over ", "}"),
    ("\\displaystyle ", ""),
    ("\\bf ", ""),
    ("\\large ", ""),
    ("\\color{red}", ""),
    ("\\global", ""),
    ("\\dots", ""),
    ("\\expandafter", ""),
];

/// Ce qui ouvre, ce qui ferme, et le dernier nombre de niveaux qui se dessine.
const PROFONDEURS: &[(&str, &str, usize)] = &[
    ("{", "}", 31),
    ("\\frac{", "}{y}", 15),
    ("\\boxed{", "}", 4),
];

#[test]
fn la_derniere_profondeur_permise_se_dessine() {
    for (ouvre, ferme, niveaux) in PROFONDEURS {
        let rendu = sur_une_petite_pile(imbriquee(ouvre, ferme, *niveaux));
        assert!(rendu.is_ok(), "« {ouvre} » {niveaux} fois");
    }
}

#[test]
fn une_formule_trop_imbriquee_se_refuse_et_les_suivantes_se_dessinent() {
    for (ouvre, ferme, niveaux) in PROFONDEURS {
        for trop in [niveaux + 1, 40] {
            let rendu = sur_une_petite_pile(imbriquee(ouvre, ferme, trop));
            assert!(rendu.is_err(), "« {ouvre} » {trop} fois");
        }
    }
    assert!(layout(r"\frac{a}{b}", Mode::Inline).is_ok());
}

#[test]
fn ce_qui_s_imbrique_sans_fin_se_refuse() {
    for (ouvre, ferme) in FORMES {
        let rendu = sur_une_petite_pile(imbriquee(ouvre, ferme, SANS_FIN));
        assert!(rendu.is_err(), "« {ouvre} » {SANS_FIN} fois");
    }
    let accents = format!("x{}", "\u{301}".repeat(SANS_FIN));
    assert!(sur_une_petite_pile(accents).is_err(), "les accents empilés");
}

#[test]
fn une_definition_qui_s_appelle_se_refuse() {
    for source in [
        r"\def\a{{\a}}\a",
        r"\def\a{\frac{\a}{\a}}\a",
        r"\newcommand\a{\sqrt{\a}}\a",
        r"\def\a#1{\a{{#1}}}\a x",
        r"\def\a{{\b}}\def\b{{\a}}\a",
    ] {
        assert!(sur_une_petite_pile(source.into()).is_err(), "{source}");
    }
}

/// Chaque définition n'écrit que dix niveaux ; c'est leur chaîne qui en fait trois cents.
#[test]
fn une_chaine_de_definitions_compte_une_fois_remplacee() {
    let nom = |i: u8| format!("\\z{}{}", (b'a' + i / 26) as char, (b'a' + i % 26) as char);
    for (ouvre, ferme) in [("{", "}"), ("\\left(", "\\right)")] {
        let mut source = format!("\\def{}{{x}}", nom(0));
        for i in 1..=30 {
            let dedans = imbriquee(ouvre, ferme, 10).replace('x', &nom(i - 1));
            source += &format!("\\def{}{{{dedans}}}", nom(i));
        }
        assert!(
            sur_une_petite_pile(source + &nom(30)).is_err(),
            "« {ouvre} »"
        );
    }
}

#[test]
fn une_vraie_grande_formule_passe_sur_la_meme_pile() {
    let continue_ = (1..=10).fold("x".to_string(), |f, i| format!("\\cfrac{{{i}}}{{1+{f}}}"));
    let longue = vec![r"\frac{\partial^2 u_{i}}{\partial x^{2}}"; 200].join("+");
    let exposants = imbriquee("x^{", "}", 12);
    let systeme = r"\begin{aligned} f(x) &= \begin{cases}
        \left(\frac{1}{\sqrt{1+\left(\frac{x^{2}}{a_{n}}\right)}}\right)^{n} & \text{si } x>0 \\
        0 & \text{sinon} \end{cases} \\ g &= \int_0^\infty e^{-x^2}\,dx \end{aligned}";
    let definie = r"\newcommand{\norme}[1]{\left\lVert #1 \right\rVert}
        \norme{\frac{\norme{x}}{\norme{y}}} \leq \norme{x+\norme{y}}";
    for source in [&continue_, &longue, &exposants, systeme, definie] {
        if let Err(e) = sur_une_petite_pile(source.to_string()) {
            panic!("{e} : {source}");
        }
    }
}

/// Une ligne de points à remplir : plus de points que de reprises permises, et rien ne se refuse.
#[test]
fn une_longue_ligne_de_points_se_dessine() {
    let points = 3 * super::REPRISES;
    let ligne = sur_une_petite_pile("\\dots".repeat(points)).expect("des points");
    let seul = sur_une_petite_pile("\\dots".into()).expect("un point");
    assert_eq!(ligne.items.len(), points * seul.items.len());
}

/// Le compte revient à zéro : une formule refusée n'use pas la place des suivantes.
#[test]
fn une_formule_refusee_n_use_pas_les_suivantes() {
    let sans_fin = imbriquee("\\expandafter", "", SANS_FIN);
    for _ in 0..3 {
        assert!(layout(&sans_fin, Mode::Inline).is_err());
    }
    assert_eq!(super::EN_COURS.get(), 0);
    assert!(layout(r"a \dots b", Mode::Inline).is_ok());
}
