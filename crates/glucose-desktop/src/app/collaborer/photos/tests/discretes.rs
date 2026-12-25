//! **🐞 323 — une photo partagée ne dit que son image** : de vraies photos, avec un lieu et un nom qu'on cherche octet pour
//! octet dans ce qui part ; et l'original de celui qui l'a posée, qui ne change jamais.

use super::*;
use crate::persist::disque::tests::{application, dossier};
use crate::ui::question::{Reponse, Suite};
use image::{ImageDecoder, ImageEncoder};

const COTE: u32 = 24;

/// Un EXIF de téléphone : tourné d'un quart, avec un auteur ; `SECRET` est ce qui ne doit pas partir.
fn exif() -> Vec<u8> {
    let mut o = b"II*\0\x08\0\0\0\x02\0".to_vec();
    o.extend([0x12, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0]);
    o.extend([0x3B, 1, 2, 0, 7, 0, 0, 0, 38, 0, 0, 0]);
    o.extend(b"\0\0\0\0SECRET\0");
    o
}

fn points() -> Vec<u8> {
    let point = |i: u32| (i * 37 + i / 11) as u8;
    (0..COTE * (COTE / 2) * 3).map(point).collect()
}

fn encodee(par: impl FnOnce(&mut Vec<u8>, &[u8])) -> Vec<u8> {
    let mut o = Vec::new();
    par(&mut o, &points());
    o
}

pub(crate) fn jpeg() -> Vec<u8> {
    let nue = encodee(|o, p| {
        let e = image::codecs::jpeg::JpegEncoder::new_with_quality(o, 90);
        e.write_image(p, COTE, COTE / 2, image::ExtendedColorType::Rgb8)
            .unwrap();
    });
    let corps = [b"Exif\0\0", &exif()[..]].concat();
    let l = (corps.len() as u16 + 2).to_be_bytes();
    [
        &nue[..2],
        &[0xFF, 0xE1],
        &l,
        &corps,
        &nue[2..],
        b"SECRET, une video",
    ]
    .concat()
}

fn png() -> Vec<u8> {
    let nue = encodee(|o, p| {
        let e = image::codecs::png::PngEncoder::new(o);
        e.write_image(p, COTE, COTE / 2, image::ExtendedColorType::Rgb8)
            .unwrap();
    });
    let morceau = |nom: &[u8], corps: &[u8]| {
        let dit = [nom, corps].concat();
        let somme = !dit.iter().fold(!0u32, |s, o| {
            (0..8).fold(s ^ u32::from(*o), |s, _| (s >> 1) ^ (0xEDB8_8320 * (s & 1)))
        });
        [
            &(corps.len() as u32).to_be_bytes(),
            &dit[..],
            &somme.to_be_bytes(),
        ]
        .concat()
    };
    // Après l'en-tête : huit octets de signature, vingt-cinq d'IHDR.
    let plus = [
        morceau(b"eXIf", &exif()),
        morceau(b"tEXt", b"Author\0SECRET"),
    ];
    [&nue[..33], &plus.concat(), &nue[33..]].concat()
}

fn webp() -> Vec<u8> {
    let nue = encodee(|o, p| {
        let e = image::codecs::webp::WebPEncoder::new_lossless(o);
        e.write_image(p, COTE, COTE / 2, image::ExtendedColorType::Rgb8)
            .unwrap();
    });
    let boite = |nom: &[u8], corps: &[u8]| {
        let mut o = [nom, &(corps.len() as u32).to_le_bytes(), corps].concat();
        o.resize(o.len().next_multiple_of(2), 0);
        o
    };
    let taille = [COTE as u8 - 1, 0, 0, COTE as u8 / 2 - 1, 0, 0];
    let points = nue[12..].to_vec();
    let dedans = [
        b"WEBP".to_vec(),
        boite(b"VP8X", &[&[0x0C, 0, 0, 0], &taille[..]].concat()),
        points,
        boite(b"EXIF", &exif()),
        boite(b"XMP ", b"<dc:creator>SECRET</dc:creator>"),
    ]
    .concat();
    [b"RIFF", &(dedans.len() as u32).to_le_bytes(), &dedans[..]].concat()
}

/// Ses points, et comment les tourner.
fn decodee(o: &[u8]) -> (image::DynamicImage, image::metadata::Orientation) {
    let lecteur = image::ImageReader::new(std::io::Cursor::new(o));
    let mut d = (lecteur.with_guessed_format().unwrap())
        .into_decoder()
        .expect("une image");
    let sens = d.orientation().unwrap();
    (image::DynamicImage::from_decoder(d).unwrap(), sens)
}

fn dit_un_texte_cache(o: &[u8]) -> bool {
    o.windows(6).any(|f| f == b"SECRET")
}

/// Les octets de la photo que le facteur vient de confier.
fn octets_partis(ordres: &mpsc::Receiver<Passe>) -> Vec<u8> {
    loop {
        if let (Corps::Objet { octets, .. }, _) = lettre_partie(ordres, AU_PLUS).expect("elle part")
        {
            return octets;
        }
    }
}

/// **Les trois formats** : ce qui part ne dit plus rien de caché, et se décode au point près, tourné du même quart. Le réglage
/// allumé, tout part tel quel.
#[test]
fn discret_323_ce_qui_part_ne_dit_que_l_image() {
    for (quoi, entiere) in [("jpeg", jpeg()), ("png", png()), ("webp", webp())] {
        assert!(dit_un_texte_cache(&entiere), "{quoi}");
        let objets = Objets::nouveau();
        objets.poser(CLE, Source::Memoire(Arc::new(entiere.clone())));
        let (expediteur, ordres) = mpsc::sync_channel(8);
        let photos = Photos::lancer(objets, expediteur, qui());
        photos.porter(CLE.into(), false);
        let legere = octets_partis(&ordres);
        assert!(!dit_un_texte_cache(&legere), "{quoi}");
        let (avant, apres) = (decodee(&entiere), decodee(&legere));
        assert_eq!(avant.1, image::metadata::Orientation::Rotate90, "{quoi}");
        assert!(avant == apres, "{quoi} : la même image, tournée pareil");
        photos.porter(CLE.into(), true);
        assert_eq!(octets_partis(&ordres), entiere, "{quoi}, réglage allumé");
    }
}

/// **L'original ne se remplace jamais** : la version légère, renvoyée par un autre sous la même clé, n'entre pas chez celui qui
/// l'a posée — pendant le partage, rouvert, ni quand on la lui redemande. Son document la garde à l'octet près.
#[test]
fn discret_323_l_original_reste_entier_chez_lui() {
    let d = dossier("discret-323-original");
    let (photo, chemin) = (d.join("photo.jpg"), d.join("canevas.glucose"));
    let entiere = jpeg();
    std::fs::write(&photo, &entiere).unwrap();
    let mut app = application(&d);
    app.importer_des_fichiers(std::slice::from_ref(&photo));
    app.save_to(chemin.clone());
    std::fs::remove_file(&photo).unwrap();
    let cle = app.store.project.toutes_les_images().next().unwrap();
    let cle = cle.src.clone().unwrap();
    for tour in ["partagé", "rouvert"] {
        let ordres = partage(&mut app, ecrivain(), Entree::Dedans);
        app.une_lettre_qui_passe(d_alice(demande(&[&cle], false)));
        let legere = octets_partis(&ordres);
        assert!(!dit_un_texte_cache(&legere), "{tour}");
        app.une_lettre_qui_passe(d_alice(Corps::Objet {
            cle: cle.clone(),
            octets: legere,
        }));
        app.consigner();
        assert_eq!(
            app.disque.objets.lire(&cle).as_ref(),
            Some(&entiere),
            "{tour}"
        );
        assert!(app.fermer_le_document());
        let fichier = std::fs::read(&chemin).unwrap();
        assert!(
            fichier.windows(entiere.len()).any(|f| f == entiere),
            "{tour}"
        );
        app = application(&d);
        app.open_from(chemin.clone());
        assert_eq!(
            app.disque.objets.lire(&cle).as_ref(),
            Some(&entiere),
            "{tour}"
        );
    }
}

/// **Le réglage** : éteint d'origine ; sa page dit ce qui part, et la réponse vaut pour la photo suivante.
#[test]
fn discret_323_le_reglage_se_dit_et_se_retient() {
    let mut app = app_sans_les_octets();
    app.lancement.reglages = dossier("discret-323-reglage").join("reglages");
    let entiere = jpeg();
    let octets = Arc::new(entiere.clone());
    app.disque.objets.poser(CLE, Source::Memoire(octets));
    let ordres = partage(&mut app, ecrivain(), Entree::Dedans);
    let cliquer = |app: &mut GlucoseApp, debut: &str| {
        let (q, suite) = app.ui.question.as_ref().expect("une fenêtre");
        assert!(matches!(suite, Suite::Collaborer));
        let bouton = q.choix.iter().find(|(l, _)| l.starts_with(debut));
        let reponse: Reponse = bouton.unwrap_or_else(|| panic!("« {debut} »")).1;
        app.repondre_a_la_question(Some(reponse));
        app.ui.question.as_ref().unwrap().0.texte.clone()
    };
    app.montrer_collaborer();
    let dit = cliquer(&mut app, "Ce que disent tes photos");
    assert!(dit.contains("partent sans le lieu"), "{dit}");
    let dit = cliquer(&mut app, "Envoyer les photos avec");
    assert!(dit.contains("partent entières"), "{dit}");
    app.une_lettre_qui_passe(d_alice(demande(&[CLE], false)));
    assert_eq!(octets_partis(&ordres), entiere);
    let dit = cliquer(&mut app, "Envoyer les photos sans");
    assert!(dit.contains("partent sans le lieu"), "{dit}");
    app.une_lettre_qui_passe(d_alice(demande(&[CLE], false)));
    assert!(!dit_un_texte_cache(&octets_partis(&ordres)));
}

/// **Un vrai HEIC**, fait par l'encodeur de `heifer` avec l'EXIF d'un téléphone : ses points sont les mêmes, et son lecteur ne
/// retrouve que le sens.
#[test]
fn discret_323_un_heic_part_leger_et_se_decode_pareil() {
    let image = heifer::Image {
        width: COTE,
        height: COTE,
        bit_depth: 8,
        has_alpha: false,
        data: (0..COTE * COTE * 4).map(|i| (i % 251) as u16).collect(),
    };
    let metadata = heifer::Metadata {
        exif: Some(exif()),
        xmp: Some(b"<dc:creator>SECRET</dc:creator>".to_vec()),
        ..Default::default()
    };
    let options = heifer::EncodeOptions::new();
    let entiere = heifer::encode_with_metadata(&image, &metadata, &options).unwrap();
    assert!(dit_un_texte_cache(&entiere));
    let legere = crate::persist::photo_discrete::ce_qui_sort(entiere.clone(), false).unwrap();
    assert!(!dit_un_texte_cache(&legere));
    let lire = |o: &[u8]| heifer::decode_srgb_rgba8(o, &heifer::Options::new()).unwrap();
    assert_eq!(lire(&entiere).data, lire(&legere).data);
    assert_eq!(legere.len(), entiere.len());
}

/// Un HEIC abîmé au point qu'on ne sait pas ce qu'il dit ne part pas ; le facteur continue sa tournée.
#[test]
fn discret_323_un_heic_illisible_ne_part_pas() {
    let objets = Objets::nouveau();
    let abime = b"\0\0\0\x10ftypheic\0\0\0\0\0\0\0\x7FSECRET";
    objets.poser(CLE, Source::Memoire(Arc::new(abime.to_vec())));
    let (expediteur, ordres) = mpsc::sync_channel(8);
    let photos = Photos::lancer(objets, expediteur, qui());
    photos.porter(CLE.into(), false);
    photos.porter(CLE.into(), true);
    assert_eq!(
        octets_partis(&ordres),
        abime,
        "le réglage allumé, elle part"
    );
}

/// Ce que je pose part aussitôt, léger lui aussi.
#[test]
fn discret_323_ce_que_je_pose_part_leger() {
    let d = dossier("discret-323-pose");
    let mut app = application(&d);
    let ordres = partage(&mut app, ecrivain(), Entree::Dedans);
    assert!(app.store.partager_ce_canevas("b0b"));
    let photo = d.join("photo.jpg");
    std::fs::write(&photo, jpeg()).unwrap();
    app.importer_des_fichiers(std::slice::from_ref(&photo));
    app.consigner();
    app.faire_partir();
    assert!(!dit_un_texte_cache(&octets_partis(&ordres)));
}
