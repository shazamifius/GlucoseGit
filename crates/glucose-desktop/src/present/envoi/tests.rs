//! ENVOI-1 : ce qui part par les tampons qui restent arrive **exactement** où on l'envoie — un
//! rectangle au milieu d'une texture dont les rangées ne tombent pas sur 256 octets, lu dans une
//! source plus large que lui — et rien d'autre ne bouge.
//!
//! Sur une machine sans carte utilisable, l'épreuve se saute : l'absence de matériel n'est pas
//! un défaut du code.

use super::{retenir_le_refus, Envoi, PATIENCE};
use crate::present::banc_gpu;
use std::sync::atomic::{AtomicBool, Ordering};

/// Une texture qu'on peut relire.
fn texture(peripherique: &wgpu::Device, (l, h): (u32, u32)) -> wgpu::Texture {
    peripherique.create_texture(&wgpu::TextureDescriptor {
        label: Some("envoi: épreuve"),
        size: wgpu::Extent3d {
            width: l,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

/// Des octets qui disent d'où ils viennent : chaque texel porte sa colonne, sa rangée et une
/// marque.
fn motif((l, h): (u32, u32), marque: u8) -> Vec<u8> {
    (0..h)
        .flat_map(|y| (0..l).flat_map(move |x| [x as u8, y as u8, marque, 255]))
        .collect()
}

#[test]
fn test_envoi_1_un_rectangle_arrive_ou_on_l_envoie_et_rien_d_autre_ne_bouge() {
    let Some((peripherique, file)) = banc_gpu::carte() else {
        eprintln!("aucune carte graphique : test saute");
        return;
    };
    // 37 texels de large : 148 octets par rangée, loin des 256 qu'une copie exige.
    let (l, h) = (37, 23);
    let cible = texture(&peripherique, (l, h));
    let mut envoi = Envoi::nouveau(&peripherique, &file);
    let fond = motif((l, h), 7);
    envoi.texture(&cible, (0, 0), (l, h), (&fond, l as usize * 4));
    envoi.soumettre(None);

    // Un rectangle de 12 × 8, pris au coin (2, 1) d'une source de 50 texels de large, posé en
    // (5, 3) : la source a son propre pas de rangée, et l'origine porte le décalage.
    let (sl, sh) = (50, 20);
    let source = motif((sl, sh), 200);
    let depart = (sl as usize + 2) * 4;
    envoi.texture(
        &cible,
        (5, 3),
        (12, 8),
        (&source[depart..], sl as usize * 4),
    );
    envoi.soumettre(None);

    let lu = banc_gpu::relire(&peripherique, &file, &cible, (l, h)).expect("relue");
    for y in 0..h {
        for x in 0..l {
            let i = ((y * l + x) * 4) as usize;
            let dedans = (5..17).contains(&x) && (3..11).contains(&y);
            let attendu = if dedans {
                [(x - 5 + 2) as u8, (y - 3 + 1) as u8, 200, 255]
            } else {
                [x as u8, y as u8, 7, 255]
            };
            assert_eq!(lu.data()[i..i + 4], attendu, "le texel ({x}, {y})");
        }
    }
}

#[test]
fn test_envoi_2_l_image_de_la_meme_soumission_voit_ce_qui_vient_d_etre_envoye() {
    let Some((peripherique, file)) = banc_gpu::carte() else {
        eprintln!("aucune carte graphique : test saute");
        return;
    };
    let taille = (9, 5);
    let (source, image) = (
        texture(&peripherique, taille),
        texture(&peripherique, taille),
    );
    let mut envoi = Envoi::nouveau(&peripherique, &file);
    // Deux images de suite : la seconde lit ce que la seconde a envoyé, jamais la première.
    for marque in [7, 200] {
        let octets = motif(taille, marque);
        envoi.texture(&source, (0, 0), taille, (&octets, taille.0 as usize * 4));
        let mut encodeur = peripherique.create_command_encoder(&Default::default());
        encodeur.copy_texture_to_texture(
            source.as_image_copy(),
            image.as_image_copy(),
            image.size(),
        );
        envoi.soumettre(Some(encodeur.finish()));
        let lu = banc_gpu::relire(&peripherique, &file, &image, taille).expect("relue");
        assert!(lu.data() == octets, "l'image d'après l'envoi {marque}");
    }
    // Sans rien d'envoyé, l'image part quand même.
    let vide = texture(&peripherique, taille);
    let mut encodeur = peripherique.create_command_encoder(&Default::default());
    encodeur.copy_texture_to_texture(vide.as_image_copy(), image.as_image_copy(), image.size());
    envoi.soumettre(Some(encodeur.finish()));
    let lu = banc_gpu::relire(&peripherique, &file, &image, taille).expect("relue");
    assert!(
        lu.data().iter().all(|o| *o == 0),
        "une image sans envoi part aussi"
    );
}

/// 🐞 483 : ce qu'on confie n'attend jamais plus de `combien` travaux. Des copies lourdes, envoyées sans attendre, s'empileraient.
#[test]
fn bug_483_la_carte_ne_recoit_jamais_plus_qu_elle_ne_rend() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    let Some((peripherique, file)) = banc_gpu::carte() else {
        eprintln!("aucune carte graphique : test saute");
        return;
    };
    let taille = (2048, 2048);
    let cible = texture(&peripherique, taille);
    let octets = motif(taille, 1);
    let mut envoi = Envoi::nouveau(&peripherique, &file);
    let fini = Arc::new(AtomicUsize::new(0));
    for tour in 1..=12 {
        // La carte d'un Mac virtuel de GitHub met parfois plus d'une seconde : elle dit non, et on redemande, comme Glucose.
        let debut = std::time::Instant::now();
        while !envoi.suit(3) {
            assert!(debut.elapsed().as_secs() < 60, "elle rend ses travaux");
        }
        let en_vol = tour - 1 - fini.load(Ordering::SeqCst);
        assert!(en_vol < 3, "tour {tour} : {en_vol} travaux en vol");
        envoi.texture(&cible, (0, 0), taille, (&octets, taille.0 as usize * 4));
        envoi.soumettre(None);
        let fini = Arc::clone(&fini);
        file.on_submitted_work_done(move || {
            fini.fetch_add(1, Ordering::SeqCst);
        });
    }
}

/// 🐞 483 : une carte perdue pendant l'attente (`wgpu` panique alors) ne ferme pas Glucose, et ne s'attend plus.
#[test]
fn bug_483_une_carte_perdue_ne_ferme_pas_glucose() {
    let Some((peripherique, file)) = banc_gpu::carte() else {
        eprintln!("aucune carte graphique : test saute");
        return;
    };
    let taille = (16, 16);
    let cible = texture(&peripherique, taille);
    let octets = motif(taille, 1);
    let mut envoi = Envoi::nouveau(&peripherique, &file);
    let demandes = std::cell::Cell::new(0);
    for tour in 0..6 {
        let suit = envoi.suit_par(2, |_, _, _| {
            demandes.set(demandes.get() + 1);
            panic!("Parent device is lost")
        });
        assert!(suit, "tour {tour}");
        envoi.texture(&cible, (0, 0), taille, (&octets, taille.0 as usize * 4));
        envoi.soumettre(None);
    }
    assert_eq!(demandes.get(), 1, "perdue, elle ne s'attend plus");
}

/// Dit à l'enfant quelle perte jouer.
const PERTE: &str = "GLUCOSE_EPREUVE_PERTE";

/// 🐞 483 : la carte se perd entre deux envois d'une image, de trois façons. Ce qui devait encore y partir ne part pas, et
/// Glucose l'apprend au plus tard en l'attendant : `wgpu` ne dit la perte qu'une fois la file vide.
/// **Chacune dans un processus à elle** : la carte des épreuves est une seule pour toutes (COURSE-1), la perdre ici les faisait
/// tomber avec elle.
#[test]
fn bug_483_une_carte_perdue_au_milieu_d_une_image_ne_ferme_pas_glucose() {
    if let Ok(perte) = std::env::var(PERTE) {
        return perdre_au_milieu(&perte);
    }
    let moi = std::env::current_exe().expect("l'épreuve");
    let nom = "present::envoi::tests::bug_483_une_carte_perdue_au_milieu_d_une_image_ne_ferme_pas_glucose";
    for perte in ["muette", "tampon", "dite"] {
        let joue = std::process::Command::new(&moi)
            .args([nom, "--exact", "--nocapture", "--test-threads=1"])
            .env(PERTE, perte)
            .output()
            .expect("un enfant");
        let dit = String::from_utf8_lossy(&joue.stdout);
        assert!(
            joue.status.success() && dit.contains("1 passed"),
            "perte {perte} : {dit}{}",
            String::from_utf8_lossy(&joue.stderr)
        );
    }
}

/// `muette` : les tampons déjà ouverts servent encore, rien ne le dit. `tampon` : l'envoi suivant en veut un neuf, que la carte
/// perdue refuse. `dite` : la perte est connue avant lui.
fn perdre_au_milieu(perte: &str) {
    let taille = (16, 16);
    let Some((peripherique, file)) = banc_gpu::carte() else {
        eprintln!("aucune carte graphique : test saute");
        return;
    };
    let grande = (256, 256);
    let cible = texture(&peripherique, grande);
    let octets = motif(grande, 1);
    let mut envoi = Envoi::nouveau(&peripherique, &file);
    for tour in 0..6 {
        // Avant la perte, la carte d'un Mac virtuel de GitHub met parfois plus d'une seconde ; perdue, elle ne retient plus rien.
        let debut = std::time::Instant::now();
        while !envoi.suit(2) {
            assert!(tour <= 2, "tour {tour} : une carte perdue ne retient rien");
            assert!(debut.elapsed().as_secs() < 60, "elle rend ses travaux");
        }
        envoi.texture(&cible, (0, 0), taille, (&octets, taille.0 as usize * 4));
        let mut suivante = taille;
        if tour == 2 {
            peripherique.destroy();
            match perte {
                "tampon" => suivante = grande,
                "dite" => envoi
                    .perdue
                    .store(true, std::sync::atomic::Ordering::Release),
                _ => {}
            }
        }
        envoi.texture(&cible, (0, 0), suivante, (&octets, suivante.0 as usize * 4));
        if tour == 2 && perte == "tampon" {
            assert!(envoi.perdue(), "le tampon refusé dit la perte");
        }
        envoi.soumettre(None);
    }
    assert!(envoi.perdue(), "la perte finit par se savoir");
    let attendue = std::cell::Cell::new(false);
    assert!(envoi.suit_par(1, |_, _, _| {
        attendue.set(true);
        Ok(wgpu::PollStatus::QueueEmpty)
    }));
    assert!(!attendue.get(), "perdue, elle ne s'attend plus");
}

/// 🐞 510 : une carte bloquée retient le fil de la fenêtre une fois ; elle rend un travail, et la patience revient.
#[test]
fn bug_510_une_carte_bloquee_ne_s_attend_qu_une_fois() {
    let Some((peripherique, file)) = banc_gpu::carte() else {
        eprintln!("aucune carte graphique : test saute");
        return;
    };
    let taille = (16, 16);
    let cible = texture(&peripherique, taille);
    let octets = motif(taille, 1);
    let mut envoi = Envoi::nouveau(&peripherique, &file);
    for _ in 0..2 {
        envoi.texture(&cible, (0, 0), taille, (&octets, taille.0 as usize * 4));
        envoi.soumettre(None);
    }
    let patiences = std::cell::RefCell::new(Vec::new());
    let mut demander = |bloquee: bool| {
        envoi.suit_par(2, |_, _, patience| {
            patiences.borrow_mut().push(patience);
            match bloquee {
                true => Err(wgpu::PollError::Timeout),
                false => Ok(wgpu::PollStatus::QueueEmpty),
            }
        })
    };
    assert!(!demander(true) && !demander(true) && !demander(true));
    assert!(demander(false), "elle rend enfin");
    let rien = std::time::Duration::ZERO;
    assert_eq!(*patiences.borrow(), [PATIENCE, rien, rien, rien]);
    envoi.texture(&cible, (0, 0), taille, (&octets, taille.0 as usize * 4));
    envoi.soumettre(None);
    envoi.suit_par(2, |_, _, patience| {
        assert_eq!(patience, PATIENCE, "repartie, elle s'attend de nouveau");
        Ok(wgpu::PollStatus::QueueEmpty)
    });
}

/// 🐞 532 : une place refusée se retient ; une commande refusée se dit, sans plus.
#[test]
fn bug_532_une_place_refusee_se_retient() {
    let retient = |e: wgpu::Error| {
        let sans_place = AtomicBool::new(false);
        retenir_le_refus(&e, &sans_place);
        sans_place.load(Ordering::Acquire)
    };
    let source = || Box::new(std::io::Error::other("essai"));
    assert!(retient(wgpu::Error::OutOfMemory { source: source() }));
    assert!(!retient(wgpu::Error::Validation {
        source: source(),
        description: "essai".into(),
    }));
}
