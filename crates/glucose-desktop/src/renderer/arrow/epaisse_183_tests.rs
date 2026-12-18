//! **🐞 183 — une flèche courbe très épaisse, vue de près** (fiche 419) : son cadre est l'écran
//! grossi de sa demi-largeur. D'épaisseur 10¹², il fait 10¹⁴ pixels : toute la courbe y était
//! « vue » et se coupait jusqu'à la taille de l'écran, en millions de morceaux, et l'image gelait.
//! Une part qui couvre tout l'écran se réduit désormais à sa corde : la même image.

use super::*;
use crate::renderer::scale::WorldScale;
use glucose_core::arrow::champ;
use glucose_core::arrow::trace::{ecran_du_monde, morceaux, points_admis, quart_de_pixel};
use glucose_core::types::Viewport;

const ECRAN: (f32, f32) = (800.0, 600.0);

/// Un V courbe dont la pointe est à l'origine et les branches montent à `l`, d'épaisseur `sw`.
fn v(l: f64, sw: f64) -> Fleche {
    Fleche {
        morceaux: morceaux(&[(-l, -l), (0.0, 0.0), (l, -l)], true),
        teintes: aspect::teintes((237, 94, 94), (94, 94, 237)),
        epaisseur: sw,
        selectionnee: false,
        en_lumiere: false,
        presence: 1.0,
        estompe: 1.0,
        double_sens: false,
    }
}

/// La vue centrée dans le V, à `d` pixels au-dessus de sa pointe, à l'échelle `z`.
fn vue(d: f64, z: f64) -> Viewport {
    Viewport {
        x: f64::from(ECRAN.0) / 2.0,
        y: f64::from(ECRAN.1) / 2.0 + d,
        scale: z,
    }
}

/// Ce que la flèche pose, un pixel sur huit.
fn echantillons(c: &Champ) -> Vec<[f32; 4]> {
    (0..600 / 8)
        .flat_map(|j| (0..800 / 8).map(move |i| (i * 8, j * 8)))
        .map(|(i, j)| c.couleur(i as f32 + 0.5, j as f32 + 0.5))
        .collect()
}

/// **Une flèche d'épaisseur 10¹² vue à l'échelle 256** : son champ se calcule sans geler, en
/// quelques segments, la ligne brisée sous ce que la loi du 177 admet — et l'écran entier a la
/// couleur qu'il doit avoir (🐞 187, fiche 421).
///
/// Deux V. Le premier, aux branches de 10⁶, est celui du document du pilote : sa pastille
/// d'arrivée a 1,5 × 10¹² unités de rayon ([`aspect::POINTE`]), elle couvre tout le
/// monde, et l'écran a son fond, `#111` — l'écran uni du pilote. Le second, aux branches de
/// 10¹³, met sa pastille hors de la vue : c'est le trait qui couvre l'écran, et sa couleur n'est
/// pas celle de la pastille. Sans ce second V, l'épreuve ne regardait que la pastille : un trait
/// perdu par la loi du 183 y passait.
#[test]
fn bug_183_une_fleche_tres_epaisse_ne_gele_pas() {
    let pointe = aspect::FOND_DE_LA_POINTE;
    let fond = [pointe.0, pointe.1, pointe.2].map(|c| f32::from(c) / 255.0);
    for (l, sur_la_pastille) in [(1.0e6, true), (1.0e13, false)] {
        let (envoi, fin) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (f, vp) = (v(l, 1.0e12), vue(0.0, 256.0));
            let champ = f
                .champ(&vp, WorldScale::new(256.0, 1.0), ECRAN)
                .expect("un champ");
            let p = f64::from(champ.portee());
            let cadre = [-p, -p, f64::from(ECRAN.0) + p, f64::from(ECRAN.1) + p];
            let calcules = f.brisee(&vp, cadre, ECRAN, champ.plein()).len();
            let cote = ecran_du_monde(800.0, 256.0);
            let admis = points_admis(&f.morceaux, quart_de_pixel(256.0), cote);
            let _ = envoi.send((champ.segments.len(), calcules, admis, echantillons(&champ)));
        });
        let (segments, calcules, admis, pixels) = fin
            .recv_timeout(std::time::Duration::from_secs(20))
            .expect("le champ d'une flèche très épaisse se calcule sans geler");
        // Sur la pastille, la courbe entière tient sous le rayon plein : quelques segments. Loin
        // d'elle, les branches de 10¹³ sont plus longues que lui, et se coupent à sa mesure.
        assert!(
            !sur_la_pastille || segments <= 16,
            "{segments} segments pour un écran plein"
        );
        assert!(
            calcules <= admis,
            "{calcules} points calculés, {admis} admis"
        );
        let premier = pixels[0];
        assert!(
            premier[3] > 0.5
                && pixels
                    .iter()
                    .all(|p| (0..4).all(|k| (p[k] - premier[k]).abs() < 1.0 / 255.0)),
            "branches de {l} : l'écran entier est d'une seule couleur, au 1/255 près : {premier:?}, {:?}",
            pixels.iter().map(|p| p[0]).fold(f32::NAN, f32::max) - pixels.iter().map(|p| p[0]).fold(f32::NAN, f32::min)
        );
        let est_le_fond = (0..3).all(|k| (premier[k] - fond[k] * premier[3]).abs() < 1.5 / 255.0);
        assert_eq!(
            est_le_fond, sur_la_pastille,
            "branches de {l} : {premier:?} contre le fond de la pastille {fond:?}"
        );
    }
}

/// **La même image qu'avant** : un trait de 4 000 px de demi-largeur (le trait d'une flèche ne
/// grandit pas avec le zoom), la vue dans le V, de l'écran plein jusqu'au-delà du halo. Avec ou sans la réduction à la corde, chaque
/// pixel reçoit la même couleur ; et une des vues est bien à cheval sur un bord.
#[test]
fn bug_183_la_corde_ne_change_aucun_pixel() {
    let (f, z) = (v(1.0e4, 8000.0), 256.0);
    let mut a_cheval = false;
    for d in [2000.0, 2500.0, 3000.0, 3500.0, 4000.0, 5000.0] {
        let vp = vue(d, z);
        let champ = f
            .champ(&vp, WorldScale::new(z, 1.0), ECRAN)
            .expect("un champ");
        let p = f64::from(champ.portee());
        let cadre = [-p, -p, f64::from(ECRAN.0) + p, f64::from(ECRAN.1) + p];
        // Le champ sans la loi du 183 : toute la ligne brisée vue, découpée au même cadre.
        let points: Vec<(f64, f64)> = (f.brisee(&vp, cadre, ECRAN, f32::NEG_INFINITY))
            .into_iter()
            .map(|q| vp.vers_l_ecran(q))
            .collect();
        let segments: Vec<[f64; 4]> = (points.windows(2))
            .map(|w| [w[0].0, w[0].1, w[1].0, w[1].1])
            .collect();
        let avant = Champ {
            segments: champ::decouper(&segments, cadre),
            ..champ.clone()
        };
        let (neuf, ancien) = (echantillons(&champ), echantillons(&avant));
        assert_eq!(neuf, ancien, "à {d} px de la pointe, l'image a changé");
        let alphas: Vec<f32> = neuf.iter().map(|p| p[3]).collect();
        a_cheval |= alphas.iter().any(|a| *a != alphas[0]);
    }
    assert!(a_cheval, "une des vues montre un bord du trait ou du halo");
}

/// **Le rayon plein est la plus fine couche, moins le demi-pixel du filtre** : en deçà seulement,
/// un pixel reçoit tout le halo et tout le trait.
#[test]
fn bug_183_le_rayon_plein_est_la_plus_fine_couche() {
    let f = v(1.0e4, 80.0);
    let champ = f
        .champ(&vue(0.0, 256.0), WorldScale::new(256.0, 1.0), ECRAN)
        .expect("un champ");
    assert!(champ.ame[0] < champ.halo[0], "le halo déborde du trait");
    assert_eq!(champ.plein(), champ.ame[0] - 0.5);
}
