//! La voie de la souris (fiche 51 § 1) : ce qu'elle demande se montre en entier à l'image
//! suivante, et rien ne reste après.
//!
//! Chaque épreuve porte sa **preuve à l'envers** : le même geste, joué par la porte du doigt —
//! celle que la souris empruntait jusqu'à la 2.0.1 —, montre le défaut que l'utilisateur a
//! décrit. Sans elle, une épreuve qui passe ne dirait pas qu'elle sait voir ce défaut.

use super::*;

const DIAGONALE: f64 = 3000.0;
const IMAGE: Duration = Duration::from_nanos(4_166_667);
const CRAN: f64 = 0.125;

/// Ce que l'élan montre pendant `images` images, à partir de `depuis`.
fn montrer(elan: &mut Elan, depuis: Instant, images: u32) -> (f64, f64) {
    let mut total = (0.0, 0.0);
    for n in 1..=images {
        if let Some(m) = elan.avancer(depuis + IMAGE * n, IMAGE, DIAGONALE) {
            total.0 += m.pan.0;
            total.1 += m.octaves;
        }
    }
    total
}

/// **Un cran de molette donne tout son zoom dans l'image suivante, et rien après.** Autour du
/// point visé, et sans laisser l'élan « en cours » : plus rien ne réveille Glucose.
#[test]
fn un_cran_se_montre_tout_entier_a_l_image_suivante() {
    let mut elan = Elan::default();
    let t = Instant::now();
    elan.placer_zoom(CRAN, (300.0, 200.0));
    let m = elan
        .avancer(t + IMAGE, IMAGE, DIAGONALE)
        .expect("le cran se montre");
    assert_eq!(m.octaves, CRAN, "tout le cran, dans cette image");
    assert_eq!(m.ancre, (300.0, 200.0), "autour du point visé");
    assert!(!elan.en_cours(), "plus rien n'est dû");
    assert!(elan.bouge(), "mais cette image est une image de mouvement");
    assert_eq!(
        montrer(&mut elan, t + IMAGE, 480),
        (0.0, 0.0),
        "et rien après"
    );
    assert!(!elan.bouge(), "la vue s'est arrêtée");

    // À l'envers : par la porte du doigt, le même cran ne se montre qu'en partie.
    let mut doigt = Elan::default();
    doigt.pousser_zoom(CRAN, (300.0, 200.0), t);
    let premier = doigt.avancer(t + IMAGE, IMAGE, DIAGONALE).unwrap().octaves;
    assert!(
        premier < CRAN * 0.5,
        "le doigt lisse : {premier} sur {CRAN}"
    );
}

/// **Une série de crans ne laisse aucune glissade.** Huit crans espacés comme une main qui
/// tourne la molette : à la dernière image, la vue a doublé, et elle ne bouge plus.
#[test]
fn une_serie_de_crans_ne_laisse_aucune_glissade() {
    let jouer = || {
        let mut elan = Elan::default();
        let mut t = Instant::now();
        let mut montre = 0.0;
        for _ in 0..8 {
            elan.placer_zoom(CRAN, (0.0, 0.0));
            for _ in 0..6 {
                t += IMAGE;
                montre += elan.avancer(t, IMAGE, DIAGONALE).map_or(0.0, |m| m.octaves);
            }
        }
        (montre, montrer(&mut elan, t, 480).1)
    };
    let (pendant, apres) = jouer();
    assert!(
        (pendant - 1.0).abs() < 1e-12,
        "huit crans, une octave : {pendant}"
    );
    assert_eq!(apres, 0.0, "rien ne glisse après le dernier cran");

    // À l'envers, l'ancienne loi rejouée : la porte du doigt prolongeait le zoom de sa
    // vitesse fois 0,28 s — un cran toutes les six images. Cette glissade a été retirée
    // (fiche 52 § 9), mais c'est elle que la molette héritait.
    let vitesse = CRAN / (6.0 * IMAGE.as_secs_f64());
    let glissade = vitesse * 0.28;
    assert!(
        glissade > 0.1,
        "à l'envers, le doigt glissait encore de {glissade} octave"
    );
}

/// **Un glisser à la souris suit le curseur au pixel, et s'arrête net au lâcher.** Une souris
/// à mille hertz, un écran à deux cent quarante : à chaque image, la vue a montré exactement
/// ce que la main a demandé jusque-là.
#[test]
fn un_glisser_suit_la_main_et_s_arrete_net() {
    let jouer = |souris: bool| {
        let mut elan = Elan::default();
        let debut = Instant::now();
        let (mut demande, mut montre, mut pire_retard) = (0.0, 0.0, 0.0_f64);
        for ms in 1..=300u32 {
            let t = debut + Duration::from_millis(u64::from(ms));
            if souris {
                elan.placer_pan(2.0, 0.0);
            } else {
                elan.pousser_pan(2.0, 0.0, t);
            }
            demande += 2.0;
            if ms % 4 == 0 {
                montre += elan.avancer(t, IMAGE, DIAGONALE).map_or(0.0, |m| m.pan.0);
                pire_retard = pire_retard.max(demande - montre);
            }
        }
        let fin = debut + Duration::from_millis(300);
        (pire_retard, montrer(&mut elan, fin, 480).0)
    };
    let (retard, reste) = jouer(true);
    assert!(
        retard < 1e-9,
        "la vue suit la main sans retard : {retard} px"
    );
    assert_eq!(reste, 0.0, "lâcher ne laisse rien filer");

    let (retard, glissade) = jouer(false);
    assert!(retard > 1.0, "à l'envers, le doigt traîne de {retard} px");
    assert!(
        glissade > 100.0,
        "et file encore de {glissade} px après le lâcher"
    );
}

/// **Un dixième de pixel demandé à la souris est un dixième de pixel montré** — dès qu'ils
/// font un pixel entier (fiche 100). Au doigt, une dette sous le demi-pixel se solde ; à la
/// souris, ce serait une dérive sous le curseur.
#[test]
fn un_glisser_lent_ne_perd_rien() {
    let jouer = |souris: bool| {
        let mut elan = Elan::default();
        let mut t = Instant::now();
        let mut montre = 0.0;
        for _ in 0..40 {
            if souris {
                elan.placer_pan(0.1, 0.0);
            } else {
                elan.pousser_pan(0.1, 0.0, t);
            }
            t += IMAGE;
            montre += elan.avancer(t, IMAGE, DIAGONALE).map_or(0.0, |m| m.pan.0);
        }
        montre
    };
    let souris = jouer(true);
    assert!(
        (souris - 4.0).abs() < 1e-9,
        "quarante dixièmes, quatre pixels : {souris}"
    );
    let doigt = jouer(false);
    assert!(
        doigt < 3.0,
        "à l'envers, le doigt en perd : {doigt} px sur 4"
    );
}

/// **La souris avance la vue par pixels entiers, et ne s'écarte jamais de la main d'un
/// demi-pixel** (fiche 100). Une souris accélérée livre des fractions : la vue qui les suivait
/// changeait la phase sous-pixel de chaque nœud à chaque image, et toutes ses textures se
/// refaisaient au premier mouvement. Pas entiers, donc ; la fraction attend le pas suivant.
#[test]
fn un_glisser_avance_par_pixels_entiers_sans_s_ecarter_de_la_main() {
    let mut elan = Elan::default();
    let debut = Instant::now();
    let (mut demande, mut montre) = (0.0_f64, 0.0_f64);
    for ms in 1..=400u32 {
        elan.placer_pan(0.37, -0.21);
        demande += 0.37;
        if ms % 4 == 0 {
            let t = debut + Duration::from_millis(u64::from(ms));
            if let Some(m) = elan.avancer(t, IMAGE, DIAGONALE) {
                assert_eq!(m.pan.0, m.pan.0.round(), "un pas entier : {}", m.pan.0);
                assert_eq!(m.pan.1, m.pan.1.round(), "un pas entier : {}", m.pan.1);
                montre += m.pan.0;
            }
            assert!(
                (demande - montre).abs() <= 0.5 + 1e-9,
                "la vue s'écarte de la main : {} px",
                demande - montre
            );
        }
    }
    assert!(
        !elan.en_cours(),
        "une fraction en attente n'est pas un mouvement"
    );
}

/// **Main immobile, aucune image ne bouge** (🐞 424), quel que soit le reste : toutes les fractions
/// de 1/256 de pixel, dans les deux sens, sur les deux axes. Un reste d'un demi tout juste faisait
/// sauter la vue d'un pixel à chaque image, sans fin.
#[test]
fn bug_424_main_immobile_aucun_reste_ne_fait_bouger_la_vue() {
    for f in -512..=512 {
        let part = f64::from(f) / 256.0;
        for (dx, dy) in [(part, 0.0), (0.0, part), (part, -part)] {
            let mut elan = Elan::default();
            let t = Instant::now();
            elan.placer_pan(dx, dy);
            elan.avancer(t + IMAGE, IMAGE, DIAGONALE);
            for n in 2..6 {
                let montre = elan.avancer(t + IMAGE * n, IMAGE, DIAGONALE);
                assert_eq!(montre, None, "demandé ({dx}, {dy}), image {n}");
                assert!(!elan.bouge(), "demandé ({dx}, {dy}) : la boucle s'endort");
            }
        }
    }
}

/// **Un reste sur un axe ne bouge pas quand la main tire sur l'autre** (🐞 424).
#[test]
fn bug_424_un_glisser_vertical_ne_tremble_pas_de_cote() {
    let mut elan = Elan::default();
    let t = Instant::now();
    elan.placer_pan(10.5, 0.0);
    elan.avancer(t + IMAGE, IMAGE, DIAGONALE);
    for n in 2..40 {
        elan.placer_pan(0.0, 3.0);
        let montre = elan.avancer(t + IMAGE * n, IMAGE, DIAGONALE);
        assert_eq!(montre.map(|m| m.pan), Some((0.0, 3.0)), "image {n}");
    }
}

/// **La souris arrête net la glissade du doigt**, comme un nouveau geste du doigt le fait :
/// la glissade était une prédiction, la souris vient de dire autre chose.
#[test]
fn la_souris_arrete_la_glissade_du_doigt() {
    let mut elan = Elan::default();
    let mut t = Instant::now();
    for _ in 0..20 {
        elan.pousser_pan(20.0, 0.0, t);
        t += Duration::from_millis(10);
    }
    // La main lâche : la glissade commence.
    montrer(&mut elan, t, 30);
    assert!(elan.en_cours(), "le doigt glisse encore");
    elan.placer_pan(5.0, 0.0);
    let t = t + IMAGE * 31;
    let m = elan
        .avancer(t, IMAGE, DIAGONALE)
        .expect("la souris se montre");
    assert_eq!(
        m.pan.0, 5.0,
        "ce que la souris demande, et rien de la glissade"
    );
    assert_eq!(montrer(&mut elan, t, 480), (0.0, 0.0), "et rien après");
}

/// **Le doigt qui reprend après la souris retrouve sa conduite et son élan** : la voie suit la
/// porte du dernier apport, elle ne se fige pas.
#[test]
fn le_doigt_retrouve_son_elan_apres_la_souris() {
    let mut elan = Elan::default();
    let mut t = Instant::now();
    elan.placer_zoom(CRAN, (0.0, 0.0));
    elan.avancer(t + IMAGE, IMAGE, DIAGONALE);
    for _ in 0..20 {
        elan.pousser_pan(20.0, 0.0, t);
        t += Duration::from_millis(10);
    }
    // Le doigt a demandé quatre cents pixels : la conduite les lisse, puis l'élan les prolonge.
    let premiere = elan
        .avancer(t + IMAGE, IMAGE, DIAGONALE)
        .map_or(0.0, |m| m.pan.0);
    assert!(
        premiere < 400.0,
        "la conduite lisse : {premiere} px d'un coup"
    );
    let total = premiere + montrer(&mut elan, t + IMAGE, 480).0;
    assert!(
        total > 500.0,
        "et l'élan prolonge le geste : {total} px pour 400"
    );
}
