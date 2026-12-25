//! Ce que garantit le partage vers Glucose (PARTAGE-1).

use super::*;
use std::io::Cursor;

/// Un PNG d'un pixel : de vrais octets d'image.
fn png() -> Vec<u8> {
    let mut octets = Vec::new();
    image::RgbaImage::new(1, 1)
        .write_to(&mut Cursor::new(&mut octets), image::ImageFormat::Png)
        .expect("un pixel s'encode");
    octets
}

/// Lu en mémoire, sans dossier où copier une vidéo : ce que les épreuves d'avant VIDEO-ANDROID-2
/// éprouvent.
fn en_memoire(fichier: impl Read + Seek, debut: u64, longueur: Option<u64>) -> Option<Recu> {
    match lire(fichier, (debut, longueur), None, None, OCTETS_MAX)? {
        Lu::Octets(recu) => Some(recu),
        Lu::Fichier(chemin) | Lu::Deborde(chemin) => panic!("copié sans dossier : {chemin:?}"),
    }
}

/// **Un fichier entier se lit entier**, sous un nom qui ne décide de rien.
#[test]
fn test_a_whole_shared_file_is_read_whole() {
    let recu = en_memoire(Cursor::new(png()), 0, None).expect("le fichier se lit");
    assert_eq!(recu.octets, png());
    assert_eq!(recu.nom, NOM);
}

/// **Un morceau de fichier se lit à sa place** : un fournisseur peut ne donner qu'un morceau
/// d'un fichier plus grand (`AssetFileDescriptor`), et lire depuis le début lirait autre chose.
#[test]
fn test_a_section_is_read_at_its_offset_and_length() {
    let mut fichier = b"ENTETE".to_vec();
    fichier.extend(png());
    fichier.extend(b"QUEUE");
    let recu = en_memoire(Cursor::new(fichier), 6, Some(png().len() as u64)).expect("le morceau");
    assert_eq!(
        recu.octets,
        png(),
        "exactement le morceau, ni l'en-tête ni la queue"
    );
}

/// **Un fichier vide n'est pas une image partagée**, et ne pose pas une tuile vide.
#[test]
fn test_an_empty_shared_file_is_nothing() {
    assert_eq!(en_memoire(Cursor::new(Vec::new()), 0, None), None);
}

/// **Au-delà de la borne, rien** : un fournisseur peut annoncer autant qu'il veut.
#[test]
fn test_a_file_beyond_the_bound_is_refused() {
    struct Infini;
    impl Read for Infini {
        fn read(&mut self, tampon: &mut [u8]) -> std::io::Result<usize> {
            tampon.fill(7);
            Ok(tampon.len())
        }
    }
    impl Seek for Infini {
        fn seek(&mut self, _: SeekFrom) -> std::io::Result<u64> {
            Ok(0)
        }
    }
    assert_eq!(en_memoire(Infini, 0, None), None);
}

/// Un document plein de photos dépasse la borne d'un fichier lu : il se copie entier, comme une vidéo.
#[test]
fn arrive_6_un_document_ne_connait_pas_de_borne() {
    assert!(se_garde_entier(false, Some(" Carnet.glucose ")));
    assert!(se_garde_entier(true, None));
    assert!(!se_garde_entier(false, Some("archive.zip")));
    assert!(!se_garde_entier(false, None));
}

/// 🐞 306 : **vingt grandes photos partagées ensemble** ne tiennent pas toutes en mémoire. Celles qui n'y ont plus de
/// place se copient sur le disque, entières ; sans dossier, elles se comptent.
#[test]
fn bug_306_les_photos_partagees_ne_tiennent_pas_toutes_en_memoire() {
    let dossier = std::env::temp_dir().join(format!("glucose-306-photos-{}", std::process::id()));
    let ouvert = || Some((Cursor::new(png()), 0, None));
    for (place, en_memoire) in [(png().len(), true), (png().len() - 1, false), (0, false)] {
        let mut p = Partage {
            recus: vec![Recu::nouveau("voisine", vec![0; OCTETS_MAX - place]).expect("pleine")],
            ..Partage::default()
        };
        p.ajouter_dans(ouvert(), Some("photo.png"), Some(&dossier));
        assert_eq!(
            (p.recus.len(), p.illisibles),
            (1 + usize::from(en_memoire), 0)
        );
        if let [chemin] = p.chemins.as_slice() {
            assert_eq!(std::fs::read(chemin).expect("copiée"), png(), "entière");
        }
        assert_eq!(p.chemins.len(), usize::from(!en_memoire));
        if !en_memoire {
            p.ajouter_dans(ouvert(), Some("photo.png"), None);
            assert_eq!(p.illisibles, 1, "sans dossier, elle se compte");
        }
    }
    let _ = std::fs::remove_dir_all(dossier);
}

/// 🐞 306 : **des photos partagées ensemble se posent dans l'ordre du partage**, même quand la mémoire n'en tient qu'une
/// part. La troisième y tiendrait encore ; elle passerait devant la deuxième.
#[test]
fn bug_306_des_photos_partagees_gardent_leur_ordre() {
    let dossier = std::env::temp_dir().join(format!("glucose-306-ordre-{}", std::process::id()));
    let photo = |largeur: u32, cote: u32| {
        let mut points = tiny_skia::Pixmap::new(largeur, cote).expect("des points");
        for (i, octet) in points.data_mut().iter_mut().enumerate() {
            *octet = if i % 4 == 3 {
                255
            } else {
                (i * i / 7 % 251) as u8
            };
        }
        points.encode_png().expect("png")
    };
    let photos = [photo(11, 4), photo(12, 400), photo(13, 4), photo(14, 4)];
    let place = photos[0].len() + photos[2].len() + photos[3].len();
    assert!(photos[1].len() > place, "la deuxième ne tient pas");
    let mut p = Partage {
        recus: vec![Recu::nouveau("voisine", vec![0; OCTETS_MAX - place]).expect("pleine")],
        ..Partage::default()
    };
    for octets in photos {
        let ouvert = Some((Cursor::new(octets), 0, None));
        p.ajouter_dans(ouvert, Some("photo.png"), Some(&dossier));
    }
    p.recus.remove(0);
    assert_eq!((p.recus.len(), p.chemins.len(), p.illisibles), (1, 3, 0));
    let Route::Poser(moisson) = router(p) else {
        panic!("des photos se posent");
    };
    let mut app = crate::app::GlucoseApp::new();
    app.poser_le_depot(None, &moisson);
    let mut posees: Vec<_> = (app.store.active_board().expect("un tableau").images.iter())
        .map(|i| (i.x, i.original_width))
        .collect();
    posees.sort_by(|a, b| a.0.total_cmp(&b.0));
    let largeurs: Vec<_> = posees.iter().map(|(_, l)| *l as u32).collect();
    assert_eq!(largeurs, [11, 12, 13, 14]);
    let _ = std::fs::remove_dir_all(dossier);
}

/// **Les adresses d'un texte** : seules, entourées d'une phrase ou de ponctuation, sans
/// doublon, et rien qui ne soit `http` ou `https`.
#[test]
fn test_the_addresses_of_a_shared_text() {
    assert_eq!(adresses("https://pin.it/4xYz"), vec!["https://pin.it/4xYz"]);
    assert_eq!(
        adresses("Regarde cette épingle : https://pin.it/4xYz."),
        vec!["https://pin.it/4xYz"]
    );
    assert_eq!(
        adresses("(https://a.fr/x) « http://b.fr/y » https://a.fr/x"),
        vec!["https://a.fr/x", "http://b.fr/y"]
    );
    assert!(adresses("javascript:alert(1) file:///etc/passwd bonjour").is_empty());
}

/// **Des images se posent**, et le texte qui les accompagne n'est qu'une légende.
#[test]
fn test_images_are_posed_and_their_caption_ignored() {
    let recu = en_memoire(Cursor::new(png()), 0, None).expect("l'image");
    let route = router(Partage {
        recus: vec![recu.clone()],
        illisibles: 1,
        texte: Some("https://pin.it/4xYz".into()),
        ..Partage::default()
    });
    assert_eq!(
        route,
        Route::Poser(Moisson {
            recus: vec![recu],
            illisibles: 1,
            ..Moisson::default()
        })
    );
}

/// **Un collage se pose au point du geste** (fiche 171) : le partage porte son point jusqu'au
/// dépôt.
#[test]
fn test_presse_android_un_partage_porte_son_point_jusqu_au_depot() {
    let recu = en_memoire(Cursor::new(png()), 0, None).expect("l'image");
    let Route::Poser(moisson) = router(Partage {
        recus: vec![recu],
        ou: Some((12.0, 34.0)),
        ..Partage::default()
    }) else {
        panic!("une image se pose");
    };
    assert_eq!(moisson.ou, Some((12.0, 34.0)));
}

/// **Sans image, les adresses vont chercher la leur**, et se posent en liens si elles ne la
/// trouvent pas.
#[test]
fn test_a_link_alone_goes_to_fetch_its_page() {
    let route = router(Partage {
        texte: Some("https://pin.it/4xYz".into()),
        ..Partage::default()
    });
    assert_eq!(
        route,
        Route::Adresse("https://pin.it/4xYz".into(), None, None),
        "comme si on la collait (fiche 523)"
    );
}

/// **Un partage vide le dit** — un partage sans effet visible serait un bouton qui ment.
#[test]
fn test_an_empty_share_says_why_nothing_is_posed() {
    let Route::Poser(moisson) = router(Partage {
        texte: Some(" \n".into()),
        ..Partage::default()
    }) else {
        panic!("rien à rapatrier");
    };
    assert_eq!(moisson.echec.as_deref(), Some(RIEN));
    assert_eq!(moisson.texte, None);
    // Un partage dont tout est illisible ne dit pas « vide » : le compte-rendu
    // dira que le fichier n'a pas pu être posé.
    let Route::Poser(moisson) = router(Partage {
        illisibles: 1,
        ..Partage::default()
    }) else {
        panic!("rien à rapatrier");
    };
    assert_eq!(moisson.echec, None);
    assert!(!moisson.est_vide(), "un illisible se compte");
}

/// **La boîte aux lettres** : un partage arrivé avant la fenêtre l'attend, part quand elle
/// se branche, réveille la boucle ; débranchée, la boîte attend la suivante.
///
/// Une seule épreuve pour toute la boîte : elle est unique dans le processus, et deux
/// épreuves parallèles s'y croiseraient.
#[test]
fn test_the_mailbox_waits_for_the_window() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    let image = || Partage {
        recus: vec![en_memoire(Cursor::new(png()), 0, None).expect("l'image")],
        ..Partage::default()
    };
    recevoir(image());
    let (vers, recus) = std::sync::mpsc::channel();
    let reveils = Arc::new(AtomicUsize::new(0));
    let compte = reveils.clone();
    let reveil: Reveil = Arc::new(move || {
        compte.fetch_add(1, Ordering::Relaxed);
    });
    let branchement = brancher(vers, reveil);
    assert_eq!(
        recus.try_iter().count(),
        1,
        "le partage qui attendait est parti"
    );
    assert_eq!(
        reveils.load(Ordering::Relaxed),
        1,
        "et la boucle est réveillée"
    );
    recevoir(image());
    assert_eq!(
        recus.try_iter().count(),
        1,
        "branchée, la boîte livre aussitôt"
    );
    drop(branchement);
    recevoir(image());
    assert_eq!(
        recus.try_iter().count(),
        0,
        "débranchée, rien ne part vers l'ancien pont"
    );
    let (vers, recus) = std::sync::mpsc::channel();
    let _branchement = brancher(vers, Arc::new(|| {}));
    assert_eq!(
        recus.try_iter().count(),
        1,
        "le nouveau pont reçoit ce qui attendait"
    );
}

/// **Un partage s'annonce avant de se lire**, et sa livraison porte le même numéro : c'est ainsi qu'il se pose là où
/// l'on était, même si le lire a duré.
#[test]
fn endroit_un_partage_porte_le_numero_de_son_annonce() {
    let (vers, recus) = std::sync::mpsc::channel();
    let pont = || -> (_, Reveil) { (vers.clone(), std::sync::Arc::new(|| {})) };
    let textes = ["des mots", "https://exemple.fr/page"];
    for (numero, texte) in textes.into_iter().enumerate() {
        let numero = numero as u64;
        livrer(Arrivant::Annonce(numero), pont());
        let partage = Partage {
            numero: Some(numero),
            texte: Some(texte.into()),
            ..Partage::default()
        };
        livrer(Arrivant::Partage(partage), pont());
        let depots: Vec<Depot> = recus.try_iter().collect();
        assert!(
            matches!(&depots[..], [
                Depot::EnChemin { numero: a, hote: None, .. },
                Depot::Pose { numero: Some(b), .. } | Depot::Adresse { numero: Some(b), .. },
            ] if a == b && *a == numero),
            "{depots:?}"
        );
    }
}

// ── De bout en bout : un partage, tel que l'application le pose ─────────────────────────

/// Glucose sans document : le canevas vide, l'histoire vide.
fn application() -> crate::app::GlucoseApp {
    let mut app = crate::app::GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    app.store.journal.clear();
    app
}

/// Ce qu'un partage devient dans l'application : le chemin du dépôt, par la route qu'il prend.
fn partager(app: &mut crate::app::GlucoseApp, partage: Partage) {
    app.recevoir_le_depot(match router(partage) {
        Route::Poser(moisson) => Depot::Pose {
            numero: None,
            moisson: moisson.into(),
        },
        Route::Adresse(adresse, mots, ou) => Depot::Adresse {
            numero: None,
            adresse,
            mots,
            ou,
        },
        Route::Rapatrier(..) => panic!("ce partage se pose sans réseau"),
    });
}

fn message(app: &crate::app::GlucoseApp) -> Option<String> {
    app.ui.current_toast.as_ref().map(|t| t.message.clone())
}

/// **Deux images partagées se posent en un geste**, et l'illisible se compte : un seul
/// `Ctrl+Z` les retire, un seul message le dit.
#[test]
fn test_shared_images_are_one_gesture_and_the_unreadable_is_counted() {
    let mut app = application();
    let image = || en_memoire(Cursor::new(png()), 0, None).expect("l'image");
    partager(
        &mut app,
        Partage {
            recus: vec![image(), image()],
            illisibles: 1,
            ..Partage::default()
        },
    );
    let posees =
        |app: &crate::app::GlucoseApp| app.store.active_board().map_or(0, |b| b.images.len());
    assert_eq!(posees(&app), 2, "les deux images sont sur le canevas");
    assert_eq!(
        message(&app).as_deref(),
        Some("2 éléments posés, 1 illisible")
    );
    app.store.undo();
    assert_eq!(posees(&app), 0, "un seul geste les retire toutes");
}

/// **Un seul fichier illisible le dit au singulier.**
#[test]
fn test_a_single_unreadable_file_says_so() {
    let mut app = application();
    partager(
        &mut app,
        Partage {
            illisibles: 1,
            ..Partage::default()
        },
    );
    assert_eq!(
        message(&app).as_deref(),
        Some("Le fichier n'a pas pu être posé")
    );
}

/// **Chaque bouton ouvre son sélecteur**, celui des photos ou celui des fichiers.
#[test]
fn test_each_button_opens_its_picker() {
    use std::sync::Arc;
    let ouverts = Arc::new(Mutex::new(Vec::new()));
    let note = ouverts.clone();
    installer_le_selecteur(Box::new(move |quoi| note.lock().unwrap().push(quoi)));
    assert!(
        choisir(Choix::Photos) && choisir(Choix::Fichiers),
        "branché"
    );
    assert_eq!(*ouverts.lock().unwrap(), [Choix::Photos, Choix::Fichiers]);
}

mod fichiers;

mod video;

mod texte;
