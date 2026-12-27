//! Ce que l'atelier promet : décoder ailleurs, ne pas mentir, ne pas redemander.

use super::*;

/// Écrit une image de test sur le disque et rend son chemin.
fn photo_temoin(nom: &str, w: u32, h: u32) -> std::path::PathBuf {
    let dossier = std::env::temp_dir().join("glucose-atelier-tests");
    std::fs::create_dir_all(&dossier).expect("dossier de test");
    let chemin = dossier.join(nom);
    if !chemin.exists() {
        let mut brute = image::RgbaImage::new(w, h);
        for (x, y, px) in brute.enumerate_pixels_mut() {
            *px = image::Rgba([(x % 256) as u8, (y % 256) as u8, 200, 255]);
        }
        brute.save(&chemin).expect("écriture de la photo témoin");
    }
    chemin
}

/// Attend que l'atelier ait rendu tout son travail, sans jamais boucler indéfiniment.
fn moisson_complete(atelier: &mut Atelier) -> Vec<Decodee> {
    let mut tout = Vec::new();
    let depart = std::time::Instant::now();
    let decodees = |faits: Vec<Fait>| {
        faits.into_iter().filter_map(|f| match f {
            Fait::Decodee(d) => Some(d),
            Fait::Deplace(_) => None,
        })
    };
    while atelier.en_travail() > 0 && depart.elapsed() < std::time::Duration::from_secs(30) {
        tout.extend(decodees(atelier.recolter()));
        std::thread::yield_now();
    }
    tout.extend(decodees(atelier.recolter()));
    tout
}

#[test]
fn test_une_image_se_decode_sur_un_fil_de_fond() {
    let chemin = photo_temoin("temoin-64.png", 64, 48);
    let src = chemin.to_string_lossy().to_string();

    let mut atelier = Atelier::nouveau();
    assert!(atelier.demander(&src), "la demande doit partir");
    assert_eq!(atelier.en_travail(), 1);

    let moisson = moisson_complete(&mut atelier);
    assert_eq!(moisson.len(), 1, "une demande, une réponse");
    let (rendu, image, cout, _) = &moisson[0];
    assert_eq!(rendu, &src);
    let pyramide = image.as_ref().expect("l'image témoin est lisible");
    assert_eq!(pyramide.dimensions_natives(), (64, 48));
    // Ce qui revient est PRÊT À POSER : la pyramide est faite, pas seulement le décodage.
    // Sans cela, le fil de rendu la construisait lui-même — 73 ms mesurés en pleine image.
    assert!(
        pyramide.niveaux_construits() > 1,
        "l'ouvrier rend une pyramide complète, pas un seul niveau"
    );
    // Le coût du décodage est chronométré : c'est ce qui donne son utilité à l'image dans le
    // cache, et une utilité mesurée vaut mieux qu'une utilité estimée (ADAPT-1).
    assert!(
        *cout > std::time::Duration::ZERO,
        "un décodage réussi a forcément pris du temps"
    );
    assert_eq!(atelier.en_travail(), 0, "le chantier est vide");
}

#[test]
fn test_une_meme_image_ne_part_pas_deux_fois() {
    let chemin = photo_temoin("temoin-double.png", 32, 32);
    let src = chemin.to_string_lossy().to_string();

    let mut atelier = Atelier::nouveau();
    assert!(atelier.demander(&src));
    // Le rendu redemande la même image à chaque passe tant qu'elle n'est pas là. Sans ce
    // garde-fou, quelques dixièmes de seconde suffiraient à empiler des centaines de
    // décodages du même fichier.
    assert!(!atelier.demander(&src), "la deuxième demande est refusée");
    assert!(!atelier.demander(&src));
    assert_eq!(atelier.en_travail(), 1);

    let moisson = moisson_complete(&mut atelier);
    assert_eq!(moisson.len(), 1, "un seul décodage, pas trois");
}

#[test]
fn test_un_fichier_absent_revient_sans_image_et_sans_bloquer() {
    let absent = std::env::temp_dir()
        .join("glucose-atelier-tests")
        .join("ce-fichier-n-existe-pas.png")
        .to_string_lossy()
        .to_string();

    let mut atelier = Atelier::nouveau();
    assert!(atelier.demander(&absent));
    let moisson = moisson_complete(&mut atelier);

    assert_eq!(moisson.len(), 1);
    assert!(moisson[0].1.is_err(), "pas d'image, et c'est un cas normal");
    assert_eq!(atelier.en_travail(), 0, "un échec libère le chantier");
}

#[test]
fn test_un_lot_entier_se_decode_sans_qu_aucune_demande_se_perde() {
    let mut atelier = Atelier::nouveau();
    let mut attendus = Vec::new();
    for i in 0..12 {
        let chemin = photo_temoin(&format!("temoin-lot-{i}.png"), 24, 24);
        let src = chemin.to_string_lossy().to_string();
        assert!(atelier.demander(&src));
        attendus.push(src);
    }
    assert_eq!(atelier.en_travail(), 12);

    let moisson = moisson_complete(&mut atelier);
    assert_eq!(moisson.len(), 12, "douze demandes, douze réponses");
    for src in &attendus {
        assert!(
            moisson
                .iter()
                .any(|(rendu, img, ..)| rendu == src && img.is_ok()),
            "{src} n'est pas revenu"
        );
    }
}

#[test]
fn test_un_pixel_opaque_traverse_la_premultiplication_intact() {
    // Le défaut que ce test ferme : la prémultiplication en flottant tronquait, et un canal
    // à 255 sur un pixel opaque ressortait à 254. Sur une photo, l'écart est invisible ;
    // sur un aplat de couleur voisin d'une bordure, il se voit.
    let dossier = std::env::temp_dir().join("glucose-atelier-tests");
    std::fs::create_dir_all(&dossier).expect("dossier de test");
    let chemin = dossier.join("temoin-opaque.png");
    let mut brute = image::RgbaImage::new(4, 1);
    for (i, px) in brute.pixels_mut().enumerate() {
        let v = [0u8, 1, 128, 255][i];
        *px = image::Rgba([v, v, v, 255]);
    }
    brute.save(&chemin).expect("écriture");

    let pyramide =
        decoder(&chemin.to_string_lossy(), None, admission::de_la_machine()).expect("décodage");
    let natif = pyramide
        .native()
        .expect("une pyramide neuve tient tous ses niveaux");
    let (pixels, _) = natif.data().as_chunks::<4>();
    for (i, attendu) in [0u8, 1, 128, 255].iter().enumerate() {
        assert_eq!(
            pixels[i][0], *attendu,
            "un pixel opaque doit ressortir exactement tel quel"
        );
    }
}

#[test]
fn test_l_atelier_a_toujours_au_moins_un_ouvrier() {
    // Sur une machine qui n'annonce qu'un cœur, « tous sauf un » donnerait zéro — et rien ne
    // serait jamais décodé.
    assert!(
        ouvriers() >= 1,
        "au moins un ouvrier, quelle que soit la machine"
    );
}

/// **Une image collée se pose par l'atelier** (COLLER-1) : sa pyramide vient de ses pixels, et
/// elle arrive comme un décodage — sans que le fil qui dessine ait rien encodé. Ses octets
/// encodés tiennent la **promesse** faite au scribe, sans aucun fichier (COLLER-3) : relus, ils
/// rendent les mêmes pixels.
#[test]
fn test_une_image_collee_s_adopte_et_tient_sa_promesse() {
    let src = "collee:epreuve";
    let rgba: Vec<u8> = (0..40 * 30)
        .flat_map(|i: u32| [(i % 256) as u8, (i / 7 % 256) as u8, 90, 255])
        .collect();
    let (promesse, parole) = crate::persist::objets::Promesse::nouvelle();

    let mut atelier = Atelier::nouveau();
    assert!(atelier.adopter(src, rgba, (40, 30), parole));
    assert!(
        !atelier.demander(src),
        "une image en chantier ne se redemande pas"
    );
    let moisson = moisson_complete(&mut atelier);
    assert_eq!(moisson.len(), 1);
    let adoptee = moisson[0].1.as_ref().expect("l'image est adoptée");
    assert_eq!(adoptee.dimensions_natives(), (40, 30));
    let octets = promesse.deja().expect("la promesse est tenue");
    let objets = crate::persist::objets::Objets::nouveau();
    objets.poser(src, crate::persist::objets::Source::Memoire(octets));
    let relue =
        decoder(src, Some(&objets), admission::de_la_machine()).expect("ses octets se relisent");
    let (a, b) = (
        adoptee.native().expect("tenu"),
        relue.native().expect("tenu"),
    );
    assert!(a.data() == b.data(), "relue, elle rend d'autres pixels");
}

/// **Une adoption refusée abandonne sa promesse** : personne ne l'attend pour rien.
#[test]
fn test_une_adoption_refusee_abandonne_sa_promesse() {
    let mut atelier = Atelier::nouveau();
    let (_, premiere) = crate::persist::objets::Promesse::nouvelle();
    assert!(atelier.adopter("collee:double", vec![0; 4], (1, 1), premiere));
    let (seconde, parole) = crate::persist::objets::Promesse::nouvelle();
    assert!(
        !atelier.adopter("collee:double", vec![0; 4], (1, 1), parole),
        "la même clé est déjà en chantier"
    );
    // Attendue sur un fil : si elle retenait, l'épreuve doit tomber, pas geler.
    let (reponse, recue) = std::sync::mpsc::channel();
    std::thread::spawn(move || reponse.send(seconde.attendre()));
    let rendue = recue
        .recv_timeout(std::time::Duration::from_secs(20))
        .expect("abandonnée, elle ne retient personne");
    assert_eq!(rendue, None);
    let _ = moisson_complete(&mut atelier);
}

/// **Ce qui a été promis passe devant tout** : le scribe peut l'attendre, et `Ctrl+S` avec
/// lui. Derrière trente photos à décoder, une image collée attendrait qu'elles le soient.
#[test]
fn test_une_promesse_passe_devant_les_decodages() {
    let mut files = Files::default();
    for i in 0..30 {
        files.ranger(Travail::Decoder(format!("photo-{i}"), None, None));
    }
    let (_, parole) = crate::persist::objets::Promesse::nouvelle();
    files.ranger(Travail::Adopter(
        "collee:x".into(),
        vec![0; 4],
        (1, 1),
        parole,
    ));
    assert!(
        matches!(files.prochain(), Some(Travail::Adopter(..))),
        "la promesse d'abord"
    );
    assert!(matches!(files.prochain(), Some(Travail::Decoder(..))));
}

/// **MEMOIRE-4 — ce qui rend la mémoire passe devant ce qui en prend** (fiche 82) : derrière
/// trente décodages, l'offre d'un niveau et l'écriture d'un aperçu — qui emportent leurs octets
/// dans la file — passent devant ; une reprise, que l'écran attend, devant elles. À l'envers,
/// l'offre passait en dernier : derrière six mille décodages, le téléphone virtuel est mort.
#[test]
fn test_memoire_4_ce_qui_rend_la_memoire_passe_devant_les_decodages() {
    use crate::plateforme::offre::Tenue;
    use crate::renderer::photo::Transit;
    let page = || Tenue::nouvelle(1 << 16).expect("des pages");
    let deplacement = |charge| Deplacement {
        src: "photo".into(),
        generation: 1,
        rang: 0,
        charge,
    };
    let mut files = Files::default();
    for i in 0..30 {
        files.ranger(Travail::Decoder(format!("photo-{i}"), None, None));
    }
    files.ranger(Travail::Deplacer(deplacement(Transit::AOffrir(page()))));
    let apercu = Apercu {
        natives: (1, 1),
        opaque: true,
        orientation: image::metadata::Orientation::NoTransforms,
        rang: 0,
        niveaux: vec![vec![0; 4]],
    };
    files.ranger(Travail::Ecrire(
        "photo".into(),
        std::sync::Arc::from(std::path::Path::new("apercus")),
        apercu,
        None,
    ));
    files.ranger(Travail::Deplacer(deplacement(Transit::AReprendre(
        page().offrir(),
    ))));
    let ordre: Vec<&str> = std::iter::from_fn(|| files.prochain())
        .take(4)
        .map(|t| match t {
            Travail::Deplacer(d) if matches!(d.charge, Transit::AReprendre(_)) => "reprise",
            Travail::Deplacer(_) => "offre",
            Travail::Ecrire(..) => "aperçu",
            Travail::Jeter(..) => "jet",
            Travail::Decoder(..) => "décodage",
            Travail::Adopter(..) => "promesse",
        })
        .collect();
    assert_eq!(ordre, ["reprise", "offre", "aperçu", "décodage"]);
}

/// **MEMOIRE-3 — le décodage passe par la porte** (fiche 66) : la porte pleine, il attend ;
/// un autre décodage fini, il entre, et rend une pyramide entière. La porte est une machine qui
/// laisse quarante mille octets, et un jeton en tient déjà vingt mille — la moitié. Seule, la photo
/// témoin y tient à sa taille — au fil de ses lignes (un PNG) comme lue d'un bloc (un BMP).
#[test]
fn test_memoire_3_un_decodage_attend_que_la_porte_s_ouvre() {
    for nom in ["temoin-porte.png", "temoin-porte.bmp"] {
        attend_que_la_porte_s_ouvre(nom);
    }
}

fn attend_que_la_porte_s_ouvre(nom: &str) {
    use std::sync::mpsc::channel;
    use std::time::Duration;
    fn quarante_mille() -> Option<crate::memoire::Memoire> {
        Some(crate::memoire::Memoire {
            totale: 100_000,
            disponible: 40_000,
        })
    }
    let porte: &'static admission::Admission =
        Box::leak(Box::new(admission::Admission::avec(quarante_mille)));
    let chemin = photo_temoin(nom, 32, 24);
    // Un autre décodage tient la moitié de ce que la machine laisse, jusqu'à ce qu'on le lâche.
    let (entre, tenu) = channel();
    let (lacher, attendre) = channel::<()>();
    let plein = std::thread::spawn(move || {
        porte.pendant(20_000, || {
            let _ = entre.send(());
            let _ = attendre.recv();
            Some(())
        });
    });
    tenu.recv_timeout(Duration::from_secs(30))
        .expect("le premier décodage est entré");
    let (fini, vu) = channel();
    let ouvrier = std::thread::spawn(move || {
        let p = decoder(&chemin.to_string_lossy(), None, porte);
        fini.send(p.ok().map(|p| p.dimensions_natives()))
            .expect("envoyé");
    });
    assert!(
        vu.recv_timeout(Duration::from_millis(500)).is_err(),
        "{nom}, la porte est pleine : il attend"
    );
    let _ = lacher.send(());
    plein.join().expect("le premier a fini");
    assert_eq!(
        vu.recv_timeout(Duration::from_secs(30)),
        Ok(Some((32, 24))),
        "{nom}, la porte rouverte, il décode"
    );
    ouvrier.join().expect("l'ouvrier a fini");
    assert_eq!(porte.en_vol(), 0, "son jeton est rendu");
}

/// **Une image qui bouge se reconnaît même loin dans son début** (fiche 159 § 9) : un PNG animé
/// dont le profil de couleur, long, repousse `acTL` au-delà de la première lecture.
#[test]
fn gif_4_la_signature_se_lit_aussi_loin_qu_il_faut() {
    let morceau = |nom: &[u8], n: usize| {
        let mut m = u32::try_from(n).expect("court").to_be_bytes().to_vec();
        m.extend_from_slice(nom);
        m.extend(std::iter::repeat_n(0, n + 4));
        m
    };
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    for (nom, n) in [
        (&b"IHDR"[..], 13),
        (b"iCCP", 3000),
        (b"acTL", 8),
        (b"IDAT", 1),
    ] {
        png.extend(morceau(nom, n));
    }
    let chemin = std::env::temp_dir().join(format!("glucose-apng-{}.png", std::process::id()));
    std::fs::write(&chemin, &png).expect("écrit");
    let anime = ouvrier::est_anime(&chemin.to_string_lossy(), None);
    let _ = std::fs::remove_file(&chemin);
    assert!(anime, "acTL après 3 Ko de profil : un PNG animé");
}

/// Une vidéo déposée revient de l'atelier **en vidéo**, à sa signature — même là où le système ne
/// sait pas la lire — et, là où il le sait, avec sa première image pour image fixe (VIDEO-1).
#[test]
fn video_1_une_video_revient_de_l_atelier_en_video_avec_sa_premiere_image() {
    let octets = include_bytes!("../../../tests/donnees/rouge-64x48.mp4");
    let chemin = std::env::temp_dir().join(format!("glucose-video-{}.mp4", std::process::id()));
    std::fs::write(&chemin, octets).expect("écrite");
    let src = chemin.to_string_lossy().to_string();
    let mut atelier = Atelier::nouveau();
    assert!(atelier.demander(&src), "la demande doit partir");
    let moisson = moisson_complete(&mut atelier);
    let _ = std::fs::remove_file(&chemin);
    let (_, image, _, sorte) = moisson.first().expect("une réponse");
    assert_eq!(*sorte, Sorte::Video);
    let dimensions = image.as_ref().map(Pyramide::dimensions_natives);
    // Sur le Mac, la première image passe par la file principale, que le harnais ne sert pas :
    // `tests/videos_mac_suite.rs` l'éprouve, servie (fiche 175 § 9).
    let servie = !cfg!(target_os = "macos");
    let attendu = (crate::renderer::video::presence::present() && servie).then_some((64, 48));
    assert_eq!(
        dimensions.ok(),
        attendu,
        "l'image fixe : la première image, ou rien"
    );
}

#[test]
fn heic_3_une_photo_d_iphone_parait_par_sa_vignette_puis_entiere() {
    use crate::renderer::photo::{heic, Etat};
    heic::enregistrer();
    let dossier = std::env::temp_dir().join(format!("glucose-heic-3-{}", std::process::id()));
    std::fs::create_dir_all(&dossier).unwrap();
    let rgba: Vec<u8> = (0..800 * 600)
        .flat_map(|i| [(i % 251) as u8, 90, 160, 255])
        .collect();
    let octets = heifer::encode_rgba8(800, 600, &rgba, &heifer::EncodeOptions::new()).unwrap();
    let chemin = dossier.join("iphone.heic");
    std::fs::write(&chemin, octets).unwrap();
    let src = chemin.to_string_lossy().to_string();

    let mut atelier = Atelier::nouveau();
    atelier.brancher_les_apercus(dossier.join("apercus"));
    // La première vue : la vignette (320 × 240) couvre le rang 2 ; les plus grands sont perdus.
    assert!(atelier.demander(&src));
    let premiere = moisson_complete(&mut atelier).pop().unwrap().1.unwrap();
    assert_eq!(premiere.dimensions_natives(), (800, 600));
    assert!(!premiere.entiere());
    assert_eq!(
        (premiere.etat(1), premiere.etat(2)),
        (Etat::Perdu, Etat::Tenu)
    );
    // Le redécodage, que l'écran demande pour un niveau perdu : l'image entière.
    assert!(atelier.redecoder(&src));
    let entiere = moisson_complete(&mut atelier).pop().unwrap().1.unwrap();
    assert!(entiere.entiere());
    let _ = std::fs::remove_dir_all(&dossier);
}

/// **Une photo de téléphone tenue en portrait** (EXIF-1, fiche 165) : ses pixels écrits en paysage, sa
/// balise « orientation 6 » ; décodée, elle est debout — le haut de l'image (noir) passe à droite.
#[test]
fn test_une_photo_marquee_d_une_orientation_se_decode_debout() {
    let (l, h) = (40u32, 30u32);
    let marque = crate::renderer::photo::orientation::tests::jpeg_marque((l, h), 6);
    let dir = std::env::temp_dir().join(format!("glucose-debout-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dossier");
    let chemin = dir.join("portrait.jpg");
    std::fs::write(&chemin, &marque).expect("écrit");
    let pyramide = decoder(&chemin.to_string_lossy(), None, admission::de_la_machine());
    let _ = std::fs::remove_dir_all(&dir);
    let pyramide = pyramide.expect("décodée");
    assert_eq!(pyramide.dimensions_natives(), (h, l), "debout : 30 × 40");
    let natif = pyramide.native().expect("tenue");
    let gris = |x: u32, y: u32| natif.pixel(x, y).expect("dedans").red();
    assert!(gris(h - 3, l / 2) < 60, "le haut, noir, est passé à droite");
    assert!(gris(2, l / 2) > 200, "le bas, blanc, à gauche");
    // L'orientation voyage avec les pixels, jusque dans l'aperçu gardé sur le disque.
    let tournee = image::metadata::Orientation::Rotate90;
    assert_eq!(pyramide.orientation(), tournee);
    let apercu = pyramide.apercu(1).expect("tenu");
    let fichier =
        std::env::temp_dir().join(format!("glucose-debout-{}.apercu", std::process::id()));
    crate::renderer::apercu::ecrire(&fichier, &apercu).expect("écrit");
    let relu = crate::renderer::apercu::lire(&fichier);
    let _ = std::fs::remove_file(&fichier);
    let relu = relu.expect("relu");
    assert_eq!(relu.orientation, tournee);
    assert_eq!(
        Pyramide::depuis_apercu(relu)
            .expect("rebâtie")
            .orientation(),
        tournee
    );
}
