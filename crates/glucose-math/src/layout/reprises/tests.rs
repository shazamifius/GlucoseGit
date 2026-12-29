//! La profondeur permise se dessine, sur une petite pile ; un peu plus loin, la formule est refusée.

use crate::{layout, MathError, MathLayout, Mode};

/// Quatre fois moins que le plus petit fil où Glucose dessine (1 Mo) : la marge se garde.
const PETITE_PILE: usize = 256 << 10;

/// Ce qui ouvre, ce qui ferme, et le dernier nombre de niveaux qui se dessine.
const FORMES: &[(&str, &str, usize)] = &[
    ("{", "}", 31),
    ("\\frac{", "}{y}", 15),
    ("\\boxed{", "}", 4),
];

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

#[test]
fn la_derniere_profondeur_permise_se_dessine() {
    for (ouvre, ferme, niveaux) in FORMES {
        let rendu = sur_une_petite_pile(imbriquee(ouvre, ferme, *niveaux));
        assert!(rendu.is_ok(), "« {ouvre} » {niveaux} fois");
    }
}

#[test]
fn une_formule_trop_imbriquee_se_refuse_et_les_suivantes_se_dessinent() {
    for (ouvre, ferme, niveaux) in FORMES {
        for trop in [niveaux + 1, 40] {
            let rendu = sur_une_petite_pile(imbriquee(ouvre, ferme, trop));
            assert!(rendu.is_err(), "« {ouvre} » {trop} fois");
        }
    }
    assert!(layout(r"\frac{a}{b}", Mode::Inline).is_ok());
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
