//! La cascade sans carte graphique : ses décisions, sur des durées simulées.

use super::{apprendre, prendre_la_suivante, Droite};
use crate::cadence::{Cadence, BUDGET_TOTAL, PART_TOLEREE};
use crate::chronique::histogramme::Histogramme;
use std::time::Duration;

/// Un générateur congruentiel : la même suite à chaque passage.
struct Hasard(u64);

impl Hasard {
    fn u(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn us(x: f64) -> Duration {
    Duration::from_secs_f64(x * 1e-6)
}

/// Combien d'images, sur `n`, dépassent la charte : chacune a un rendu de 3 à 6 ms, puis la
/// cascade décide comme la vraie — la droite des textures, celle de la fin, la marge apprise —
/// (`prendre_la_suivante`, la décision même de la cascade) sur des textures dont le coût réel est
/// bruité, et une fin d'image à la queue lourde.
fn images_qui_depassent(n: usize) -> usize {
    let mut h = Hasard(0x9e37_79b9_7f4a_7c15);
    let (mut debit, mut queue) = (Droite::default(), Droite::default());
    let mut ecart = Histogramme::nouveau();
    let mut depassent = 0;
    for _ in 0..n {
        let rendu = us(3_000.0 + 3_000.0 * h.u());
        let part = Cadence::depuis_millihertz(100_000).tranche_de_la_cascade(rendu);
        let (mut ecoule, mut faites, mut promesse) = (Duration::ZERO, 0u64, None);
        while faites < 400 {
            let surface = 2_000 + (6_000.0 * h.u()) as u64;
            let appris = (&debit, &queue, &ecart);
            match prendre_la_suivante(appris, (surface, faites, ecoule, part)) {
                Some(p) => promesse = Some(p),
                None => break,
            }
            let cout = us((8.0 + surface as f64 * 0.003) * (0.7 + 0.6 * h.u()));
            debit.noter(surface, cout);
            ecoule += cout;
            faites += 1;
        }
        let fin_reelle = us(300.0 + 3.0 * faites as f64 + 900.0 * h.u().powi(4));
        queue.noter(faites, fin_reelle);
        let fin_de_l_image = ecoule + fin_reelle;
        if let Some(promesse) = promesse {
            apprendre(&mut ecart, fin_de_l_image.saturating_sub(promesse));
        }
        if rendu + fin_de_l_image > BUDGET_TOTAL {
            depassent += 1;
        }
    }
    depassent
}

/// **La cascade ne fait dépasser la charte qu'une image sur cent au plus** (fiche 282, sa
/// demande du 08/12). Vingt mille images aux durées bruitées, la même suite à chaque passage :
/// la marge apprise — l'erreur des promesses au centile de la charte — tient la part. La
/// moyenne seule (aucune marge) se trompe par défaut une fois sur deux, et l'épreuve tombe.
#[test]
fn test_la_marge_apprise_tient_la_charte_une_image_sur_cent() {
    let n = 20_000;
    let depassent = images_qui_depassent(n);
    let part = depassent as f64 / n as f64;
    assert!(
        part <= PART_TOLEREE,
        "{depassent} images sur {n} dépassent la charte ({:.2} %)",
        part * 100.0
    );
}

/// **À l'arrêt, tout est net en six images au plus** (🐞 423) : cinquante textes à l'écran, un cran de
/// zoom, un écran à 60 Hz, un rendu de 4 à 20 ms. La décision est la vraie ; ce que coûte une texture
/// suit le modèle ci-dessus. La première image paie le rendu entier ; les suivantes ne repeignent
/// presque rien : la moitié est plus que le pire mesuré (fiche 620). L'épreuve est de Nova.
#[test]
fn cinquante_textes_redeviennent_nets_en_six_images() {
    let surface = |i: u64| (240 + (i * 37) % 320) * (60 + (i * 53) % 120);
    let cout = |s: u64| us(8.0 + s as f64 * 0.003);
    let ecran = Cadence::depuis_millihertz(60_000);
    for rendu_ms in [4u64, 8, 12, 15, 20] {
        let (mut debit, mut queue) = (Droite::default(), Droite::default());
        let mut ecart = Histogramme::nouveau();
        for i in 0..2_000u64 {
            debit.noter(surface(i % 50), cout(surface(i % 50)));
            queue.noter(i % 40, us(300.0 + 3.0 * (i % 40) as f64));
            apprendre(&mut ecart, us(200.0));
        }
        let (mut faits, mut images) = (0, 0);
        while faits < 50 {
            let rendu = Duration::from_millis(rendu_ms) / if images == 0 { 1 } else { 2 };
            let part = ecran.tranche_de_la_cascade(rendu);
            let (mut ecoule, mut ici) = (Duration::ZERO, 0);
            while faits < 50 {
                let s = surface(faits);
                let appris = (&debit, &queue, &ecart);
                if prendre_la_suivante(appris, (s, ici, ecoule, part)).is_none() {
                    break;
                }
                ecoule += cout(s);
                ici += 1;
                faits += 1;
            }
            images += 1;
        }
        assert!(images <= 6, "{rendu_ms} ms de rendu : {images} images");
    }
}
