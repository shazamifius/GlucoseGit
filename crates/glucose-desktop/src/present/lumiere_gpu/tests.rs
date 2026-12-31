//! **Ce que la carte graphique éclaire est la loi**, à un écart borné : une somme de trois gaussiennes de la lumière vraie de chaque
//! ligne, calculée ici sans aucune image.

use super::*;
use crate::present::banc_gpu;
use tiny_skia::Pixmap;

const TAILLE: (u32, u32) = (400, 300);

/// La lumière d'un écran noir où ces lignes éclairent, à pleine parole ; `None` sans carte graphique.
fn eclairer(taille: (u32, u32), lumiere: &Lumiere) -> Option<Pixmap> {
    let (peripherique, file) = banc_gpu::carte()?;
    let mut passe = LumiereGpu::nouvelle(&peripherique, banc_gpu::FORMAT);
    let ecran = (taille.0 as f32, taille.1 as f32);
    let parole = passe.preparer((&peripherique, &file), ecran, lumiere);
    assert_eq!(parole, lumiere.parole, "cette carte refuse la lumière");
    let cible = banc_gpu::cible(&peripherique, taille);
    let vue = cible.create_view(&Default::default());
    let mut encodeur = peripherique.create_command_encoder(&Default::default());
    passe.illuminer(&mut encodeur);
    banc_gpu::passe(&mut encodeur, &vue, wgpu::Color::BLACK, |p| passe.poser(p));
    file.submit(Some(encodeur.finish()));
    banc_gpu::relire(&peripherique, &file, &cible, taille)
}

fn une_ligne(boite: [f32; 4], force: f32, densite: f32) -> Lumiere {
    Lumiere {
        parole: 1.0,
        densite,
        encres: vec![Encre {
            boite,
            lumiere: [force; 3],
        }],
        ..Default::default()
    }
}

fn erf(x: f64) -> f64 {
    let a = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * a);
    let p = t
        * (0.254_829_592
            + t * (-0.284_496_736
                + t * (1.421_413_741 + t * (-1.453_152_027 + t * 1.061_405_429))));
    x.signum() * (1.0 - p * (-a * a).exp())
}

/// **La loi, au centre du pixel `(x, y)`** : ce que cette ligne y éclaire, en niveaux.
fn la_loi([g, h, d, b]: [f32; 4], force: f64, (x, y): (u32, u32)) -> f64 {
    let (x, y) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
    let somme: f64 = LARGEURS
        .iter()
        .map(|&s| {
            let k = f64::from(s) * std::f64::consts::SQRT_2;
            let part = |a: f32, b: f32, p: f64| {
                (erf((f64::from(b) - p) / k) - erf((f64::from(a) - p) / k)) / 2.0
            };
            f64::from(LARGEURS[0] / s) * part(g, d, x) * part(h, b, y)
        })
        .sum();
    let l = 1.0 - (-f64::from(EXPOSITION) * force * somme).exp();
    let montree = match l <= 0.003_130_8 {
        true => 12.92 * l,
        false => 1.055 * l.powf(1.0 / 2.4) - 0.055,
    };
    montree * 255.0
}

/// Un paragraphe, une ligne seule, un bloc de deux pixels vu de très loin, un autre juste hors de l'écran : partout la loi.
#[test]
fn lumiere_675_la_carte_eclaire_comme_la_loi() {
    // L'écart admis, en niveaux sur 255 : une imitation de ces passes en Python en donne 1,7 au plus, et 7,5 au cœur d'un seul
    // point, que quatre pixels par point écrasent un peu (fiche 675). Le grain en ajoute un demi.
    let cas = [
        ("un paragraphe", [120.0, 100.0, 280.0, 200.0], 0.12, 3.0),
        ("une ligne", [100.3, 150.2, 300.7, 157.9], 0.1, 3.0),
        ("un point", [200.4, 150.7, 202.1, 151.4], 8.0, 9.0),
        ("hors de l'écran", [-60.0, 100.0, -10.0, 200.0], 0.12, 3.0),
    ];
    for (nom, boite, force, admis) in cas {
        let Some(image) = eclairer(TAILLE, &une_ligne(boite, force, 1.0)) else {
            return;
        };
        let (mut pire, mut plus_fort) = (0.0f64, 0.0f64);
        for y in 0..TAILLE.1 {
            for x in 0..TAILLE.0 {
                let attendu = la_loi(boite, f64::from(force), (x, y));
                let vu = f64::from(image.pixel(x, y).expect("dans l'écran").red());
                pire = pire.max((vu - attendu).abs());
                plus_fort = plus_fort.max(attendu);
            }
        }
        eprintln!("MESURE lumiere-675 : {nom}, écart {pire:.2}, plus fort {plus_fort:.0}");
        assert!(plus_fort > 25.0, "aveugle : {nom} n'éclaire presque rien");
        assert!(pire <= admis, "{nom} : {pire:.2} niveaux de la loi");
    }
}

/// **Sur un écran deux fois plus dense, la même lumière**, deux fois plus de pixels, et pas une petite image de plus.
#[test]
fn lumiere_675_un_ecran_dense_montre_la_meme() {
    let boite = [120.0, 100.0, 280.0, 200.0];
    assert_eq!(tailles((400.0, 300.0), 1.0), tailles((800.0, 600.0), 2.0));
    let simple = eclairer(TAILLE, &une_ligne(boite, 0.12, 1.0));
    let double = eclairer((800, 600), &une_ligne(boite.map(|v| v * 2.0), 0.12, 2.0));
    let (Some(simple), Some(double)) = (simple, double) else {
        return crate::present::banc_gpu::sans_carte();
    };
    for (x, y) in [(200, 150), (100, 150), (290, 210), (60, 60)] {
        let a = simple.pixel(x, y).expect("dans l'écran").red();
        let b = double.pixel(x * 2, y * 2).expect("dans l'écran").red();
        assert!(a.abs_diff(b) <= 3, "en ({x}, {y}) : {a} et {b}");
    }
}

/// **Trois étages, trois largeurs** : ce qu'une image réduite étale déjà ne s'étale pas deux fois.
#[test]
fn lumiere_675_chaque_etage_ajoute_ce_qui_manque_au_precedent() {
    // Les carrés des écarts-types s'ajoutent : au bout de chaque étage, la largeur annoncée.
    let mut etale = PAS * PAS / 12.0;
    for (i, ecart) in ecarts().into_iter().enumerate() {
        let pas = PAS * (1u32 << i) as f32;
        if i > 0 {
            etale += pas * pas / 16.0;
        }
        etale += (ecart * pas).powi(2);
        let large = (etale + pas * pas / 6.0).sqrt();
        assert!((large - LARGEURS[i]).abs() < 1e-3, "étage {i} : {large}");
    }
}

/// **Muette, elle ne coûte rien** : aucune image réservée, rien de posé.
#[test]
fn lumiere_675_muette_elle_ne_reserve_rien() {
    let Some((peripherique, file)) = banc_gpu::carte() else {
        return;
    };
    let mut passe = LumiereGpu::nouvelle(&peripherique, banc_gpu::FORMAT);
    let muette = Lumiere {
        parole: 0.0,
        ..une_ligne([0.0, 0.0, 50.0, 50.0], 1.0, 1.0)
    };
    assert_eq!(
        passe.preparer((&peripherique, &file), (400.0, 300.0), &muette),
        0.0
    );
    assert!(passe.calques.is_none() && passe.traces.is_none());
}
