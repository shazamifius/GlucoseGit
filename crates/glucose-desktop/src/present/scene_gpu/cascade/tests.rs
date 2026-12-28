//! La cascade sans carte graphique : ses décisions, sur des durées simulées.

use super::{prendre_la_suivante, Droite};
use crate::cadence::Cadence;
use std::time::Duration;

fn us(x: f64) -> Duration {
    Duration::from_secs_f64(x * 1e-6)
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
        let mut queue = Droite::default();
        for i in 0..2_000u64 {
            queue.noter(i % 40, us(300.0 + 3.0 * (i % 40) as f64));
        }
        let (mut faits, mut images) = (0, 0);
        while faits < 50 {
            let rendu = Duration::from_millis(rendu_ms) / if images == 0 { 1 } else { 2 };
            let part = ecran.jusqu_au_balayage(rendu);
            let (mut ecoule, mut ici) = (Duration::ZERO, 0);
            while faits < 50 {
                let s = surface(faits);
                if !prendre_la_suivante((None, &queue), (0, ici, ecoule, part)) {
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

/// **Une copie se prévoit, un dessin se regarde finir.** Deux millisecondes restent : une copie qui en coûte trois attend, un dessin
/// s'entame. La fin de l'image compte pour les deux, et la première passe toujours.
#[test]
fn une_copie_se_prevoit_et_un_dessin_regarde_l_heure() {
    let ms = Duration::from_millis;
    let (mut copie, mut queue) = (Droite::default(), Droite::default());
    copie.noter(1_000, ms(3));
    let moment = |faites| (1_000, faites, ms(8), ms(10));
    assert!(!prendre_la_suivante((Some(&copie), &queue), moment(1)));
    assert!(prendre_la_suivante((None, &queue), moment(1)));
    queue.noter(2, ms(2));
    assert!(
        !prendre_la_suivante((None, &queue), moment(1)),
        "la fin de l'image compte"
    );
    assert!(
        prendre_la_suivante((Some(&copie), &queue), moment(0)),
        "la premiere passe toujours"
    );
}
