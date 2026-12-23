//! **La taille de la minicarte, qu'il choisit** (demande du 11/12 ; fiche 455).
//!
//! Un nombre de crans autour de la taille d'origine, chacun un quart de plus que le précédent. Il
//! n'y a ni plus petite ni plus grande taille écrite ici : l'écran les donne. La minicarte ne passe
//! jamais sous la cible d'un doigt (on y clique), ne sort jamais de l'écran entre ses bords, et
//! laisse au canevas la moitié de la hauteur.

use super::BORD;
use crate::theme::CIBLE_DU_DOIGT;
use crate::ui::visible::Visible;

/// La minicarte à sa taille d'origine, en points (fiche 06 § 9).
const ORIGINE: (f32, f32) = (180.0, 120.0);
/// D'un cran au suivant. Nombre de ressenti : un quart de plus se voit d'un coup d'œil, et la plus
/// petite est à quatre crans de l'origine, la plus grande à six sur un écran d'ordinateur.
const CRAN: f32 = 1.25;

/// Les crans choisis : zéro, la taille d'origine ; en dessous, plus petite.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Taille(pub i8);

/// Vers où l'on change la taille.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sens {
    PlusPetite,
    PlusGrande,
}

/// **La minicarte à l'écran** `(largeur, hauteur)`, en pixels : la taille choisie, ramenée à ce que
/// cet écran permet. Le choix, lui, reste : une fenêtre rétrécie puis rendue retrouve le sien.
pub fn cotes(visible: Visible, s: f32) -> (f32, f32) {
    let (l, h) = (ORIGINE.0 * s, ORIGINE.1 * s);
    let en_large = (visible.w - 2.0 * BORD * s) / l;
    let en_haut = visible.h / 2.0 / h;
    // Sur un écran trop petit pour elle, la taille d'origine tient quand même : celle d'avant.
    let plafond = en_large.min(en_haut).max(1.0);
    let plancher = CIBLE_DU_DOIGT / ORIGINE.1;
    let facteur = CRAN
        .powi(i32::from(visible.minicarte.0))
        .clamp(plancher, plafond);
    (l * facteur, h * facteur)
}

/// **La taille suivante dans ce sens**, si elle se voit ; rien au bout. Des crans que cet écran
/// ramenait à la même taille se passent d'un coup : un bouton qui paraît change toujours l'image.
pub fn voisine(visible: Visible, s: f32, sens: Sens) -> Option<Taille> {
    let pas = match sens {
        Sens::PlusPetite => -1,
        Sens::PlusGrande => 1,
    };
    let ici = cotes(visible, s).0;
    std::iter::successors(visible.minicarte.0.checked_add(pas), |n| n.checked_add(pas))
        .map(Taille)
        .find(|&minicarte| {
            let la = cotes(
                Visible {
                    minicarte,
                    ..visible
                },
                s,
            )
            .0;
            match sens {
                Sens::PlusPetite => la < ici,
                Sens::PlusGrande => la > ici,
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(cotes: (f32, f32), crans: i8) -> Visible {
        Visible {
            minicarte: Taille(crans),
            ..Visible::nu(cotes)
        }
    }

    /// Les écrans : un ordinateur, un téléphone debout puis couché, une fenêtre minuscule.
    const ECRANS: [((f32, f32), f32); 4] = [
        ((1_440.0, 900.0), 1.0),
        ((1_080.0, 2_400.0), 2.75),
        ((2_400.0, 1_080.0), 2.75),
        ((320.0, 240.0), 1.0),
    ];

    #[test]
    fn minicarte_455_sans_choix_elle_garde_sa_taille_d_origine() {
        for (ecran, s) in ECRANS {
            assert_eq!(cotes(a(ecran, 0), s), (180.0 * s, 120.0 * s), "{ecran:?}");
        }
    }

    #[test]
    fn minicarte_455_toute_taille_se_clique_et_laisse_le_canevas() {
        for (ecran, s) in ECRANS {
            for crans in i8::MIN..=i8::MAX {
                let (l, h) = cotes(a(ecran, crans), s);
                assert!(h >= CIBLE_DU_DOIGT * s - 0.01, "{ecran:?} {crans} : {h}");
                assert!(l <= (ecran.0 - 2.0 * BORD * s).max(180.0 * s) + 0.01);
                assert!(h <= (ecran.1 / 2.0).max(120.0 * s) + 0.01);
                assert!((l / h - 1.5).abs() < 1e-3, "sa forme ne change pas");
            }
        }
    }

    /// **Les barres et les messages évitent la minicarte agrandie** : posés là où elle n'était pas,
    /// ils montent au-dessus d'elle.
    #[test]
    fn minicarte_455_une_barre_monte_au_dessus_d_elle_agrandie() {
        let (barre, sol) = ((700.0, 40.0), 880.0);
        let poser = |crans| crate::ui::bas::poser(a((1_440.0, 900.0), crans), 1.0, barre, sol);
        assert_eq!(
            poser(0).1,
            sol - barre.1,
            "d'origine, elle ne la touche pas"
        );
        let haut = crate::ui::minimap::emprise(a((1_440.0, 900.0), 6), 1.0)
            .expect("la carte")
            .1;
        assert!(poser(6).1 + barre.1 < haut, "agrandie, elle la cachait");
    }

    /// Chaque pas se voit, et le chemin a un bout de chaque côté.
    #[test]
    fn minicarte_455_un_pas_propose_change_toujours_l_image() {
        for (ecran, s) in ECRANS {
            // Un choix fait sur un plus grand écran, puis relu ici : au-delà de ce qui tient.
            for depart in [-60, 0, 60] {
                let mut v = a(ecran, depart);
                while let Some(t) = voisine(v, s, Sens::PlusGrande) {
                    let avant = cotes(v, s).0;
                    v.minicarte = t;
                    assert!(cotes(v, s).0 > avant, "{ecran:?} {t:?}");
                }
                while let Some(t) = voisine(v, s, Sens::PlusPetite) {
                    let avant = cotes(v, s).0;
                    v.minicarte = t;
                    assert!(cotes(v, s).0 < avant, "{ecran:?} {t:?}");
                }
                assert!((cotes(v, s).1 - CIBLE_DU_DOIGT * s).abs() < 0.01);
            }
        }
    }
}
