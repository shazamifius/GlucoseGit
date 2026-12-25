//! **La clé d'un fichier posé** (🐞 223) : elle dit quel fichier, dans quel état, posé par qui.

use super::{nom_du_fichier, sans_nom, Objets};
use crate::persist::disque::tests::{application, dossier, image_suivante, png, rouvrir};
use std::path::Path;

/// Les clés des photos du tableau, dans l'ordre où elles ont été posées.
fn cles(app: &crate::app::GlucoseApp) -> Vec<String> {
    let images = app.store.project.toutes_les_images();
    images.filter_map(|i| i.src.clone()).collect()
}

/// **Une image retouchée puis redéposée montre la nouvelle**, et l'ancienne garde la sienne ; le
/// même fichier posé deux fois n'a qu'une clé.
#[test]
fn retouche_1_une_image_redeposee_montre_la_nouvelle() {
    let d = dossier("retouche-redepot");
    let mut app = application(&d);
    app.save_to(d.join("a.glucose"));
    let rendu = png(&d, "rendu.png", 7);
    let avant = std::fs::read(&rendu).expect("le premier rendu");
    app.drop_files(std::slice::from_ref(&rendu));
    app.drop_files(std::slice::from_ref(&rendu));
    image_suivante(&mut app);

    png(&d, "rendu.png", 201);
    let apres = std::fs::read(&rendu).expect("le second rendu");
    assert_ne!(avant, apres, "le témoin : le fichier a changé");
    app.drop_files(std::slice::from_ref(&rendu));
    image_suivante(&mut app);

    let cles = cles(&app);
    assert_eq!(cles.len(), 3, "trois photos");
    assert_eq!(cles[0], cles[1], "le même fichier, la même clé");
    let objets = &app.disque.objets;
    assert!(objets.est_scellee(&cles[0]) && objets.est_scellee(&cles[2]));
    assert_eq!(objets.lire(&cles[0]), Some(avant), "la première reste");
    assert_eq!(objets.lire(&cles[2]), Some(apres), "la seconde se montre");
}

/// **La taille, puis la date, suffisent chacune à dire une retouche** : une image repeinte sans
/// compression pèse le même poids, et une copie peut garder la date.
#[test]
fn retouche_5_la_date_ou_la_taille_change_la_cle() {
    let d = dossier("retouche-fiche");
    let fichier = d.join("rendu.bmp");
    let objets = Objets::nouveau();
    let poser = |octets: &[u8], secondes: u64| {
        std::fs::write(&fichier, octets).expect("écrit");
        let date = std::time::UNIX_EPOCH + std::time::Duration::from_secs(secondes);
        let f = std::fs::File::options().write(true).open(&fichier);
        f.and_then(|f| f.set_modified(date)).expect("daté");
        objets.poser_un_fichier(&fichier.to_string_lossy())
    };
    let premiere = poser(b"rouge", 1_000);
    assert_eq!(poser(b"rouge", 1_000), premiere, "rien n'a changé");
    assert_ne!(poser(b"bleue", 2_000), premiere, "la date seule");
    assert_ne!(poser(b"rouge vif", 1_000), premiere, "le poids seul");
}

/// **Deux appareils ne se croisent pas, et le nom des dossiers ne part pas** : ni celui du
/// fichier (fiche 329).
#[test]
fn retouche_2_la_cle_ne_dit_aucun_nom() {
    let d = dossier("retouche-prive");
    let photo = png(&d, "photo.png", 7);
    let chemin = photo.to_string_lossy();
    let (alice, bob) = (Objets::nouveau(), Objets::nouveau());
    let (la, ici) = (
        alice.poser_un_fichier(&chemin),
        bob.poser_un_fichier(&chemin),
    );
    assert_ne!(la, ici, "un même chemin, deux appareils, deux clés");
    assert!(!bob.introuvable(&ici) && bob.introuvable(&la));
    let parent = photo
        .parent()
        .and_then(Path::file_name)
        .expect("un dossier");
    assert!(!ici.contains(&*parent.to_string_lossy()), "aucun dossier");
    let du_dossier = |cle: &str| cle.split('/').next().map(str::to_string);
    let du_fichier = |cle: &str| cle.split('/').nth(1).map(str::to_string);
    assert_ne!(
        du_dossier(&la),
        du_dossier(&ici),
        "un dossier ne se devine pas"
    );
    assert_ne!(du_fichier(&la), du_fichier(&ici), "un fichier non plus");
    let voisine = bob.poser_un_fichier(&png(&d, "voisine.png", 8).to_string_lossy());
    assert_eq!(
        du_dossier(&voisine),
        du_dossier(&ici),
        "un même dossier se reconnaît"
    );
    // 329 : elle ne dit pas non plus le nom du fichier ; il se garde à côté.
    assert!(
        ici.ends_with("/image.png") && !ici.contains("photo"),
        "{ici}"
    );
    let noms = bob.noms();
    assert_eq!(nom_du_fichier(&noms, &ici), Some("photo.png"));
    assert_eq!(
        nom_du_fichier(&noms, &chemin),
        Some("photo.png"),
        "une clé d'avant"
    );
    assert_eq!(nom_du_fichier(&noms, "collee:12"), None);
    assert_eq!(
        sans_nom(Path::new("/x/plan.paul")),
        "image",
        "une extension qui n'en est pas une"
    );
    assert_eq!(sans_nom(Path::new("/x/Film.MP4")), "image.mp4");
}

/// **Un document quitté emporte ses pixels** : le suivant, qui nomme un même chemin, ne montre pas
/// l'image du précédent.
#[test]
fn retouche_3_un_document_quitte_emporte_ses_pixels() {
    let d = dossier("retouche-quitte");
    let mut app = application(&d);
    let film = png(&d, "film.png", 7).to_string_lossy().into_owned();
    app.disque.objets.laisser_dehors(&film);
    let depart = std::time::Instant::now();
    while app.renderer.magasin.pyramide(&film).is_none() {
        assert!(depart.elapsed().as_secs() < 30, "le témoin : il se montre");
        app.renderer.magasin.recolter();
        std::thread::yield_now();
    }
    app.adopter_un_document_vierge();
    assert!(app.renderer.magasin.pyramide(&film).is_none());
}

/// **La même image déposée dans deux lancements ne pèse qu'une fois** : deux clés, les mêmes
/// octets, que le scribe reconnaît à leur empreinte.
#[test]
fn retouche_4_la_meme_image_dans_deux_lancements_ne_pese_qu_une_fois() {
    let d = dossier("retouche-poids");
    let document = d.join("a.glucose");
    // Du bruit : une photo dont les octets dominent ceux du geste.
    let bruit = image::RgbaImage::from_fn(200, 200, |x, y| {
        let v = (x * 7919 + y * 104_729)
            .wrapping_mul(2_654_435_761)
            .to_le_bytes();
        image::Rgba([v[1], v[2], v[3], 255])
    });
    let photo = d.join("photo.png");
    bruit.save(&photo).expect("la photo");
    let octets = std::fs::read(&photo).expect("ses octets");
    let copies = || {
        let tout = std::fs::read(&document).expect("le document");
        tout.windows(octets.len()).filter(|f| *f == octets).count()
    };
    let mut app = application(&d);
    app.save_to(document.clone());
    app.drop_files(std::slice::from_ref(&photo));
    image_suivante(&mut app);
    assert!(app.fermer_le_document());
    assert_eq!(copies(), 1, "le témoin");
    let avant = std::fs::metadata(&document).expect("son poids").len();
    drop(app);

    let mut app = rouvrir(&d, &document);
    app.drop_files(std::slice::from_ref(&photo));
    image_suivante(&mut app);
    let cles = cles(&app);
    assert_eq!(cles.len(), 2);
    assert_ne!(cles[0], cles[1], "deux lancements, deux clés");
    assert!(cles
        .iter()
        .all(|c| app.disque.objets.lire(c).as_ref() == Some(&octets)));
    assert!(app.fermer_le_document());
    assert_eq!(copies(), 1, "une seule fois dans le fichier");
    let pris = std::fs::metadata(&document).expect("son poids").len() - avant;
    assert!(pris < octets.len() as u64 / 4, "{pris} octets de plus");
}

/// **Un document d'avant s'ouvre comme hier** : ses clés sont des chemins entiers, et ses images se
/// lisent dans le fichier, l'original parti. La même photo retouchée s'y pose à côté.
#[test]
fn retouche_6_un_document_dont_les_cles_sont_des_chemins_s_ouvre() {
    let d = dossier("retouche-avant");
    let document = d.join("a.glucose");
    let photo = png(&d, "photo.png", 7);
    let octets = std::fs::read(&photo).expect("ses octets");
    let chemin = photo.to_string_lossy().into_owned();
    let mut app = application(&d);
    app.save_to(document.clone());
    (app.disque.objets).poser(
        &chemin,
        crate::persist::objets::Source::Fichier(photo.clone()),
    );
    let tableau = app.store.project.active_board_id.clone();
    let mut image = glucose_core::types::BoardImage::new("img-1", 0.0, 0.0, 8.0, 6.0);
    image.src = Some(chemin.clone());
    app.store.add_image(&tableau, image);
    image_suivante(&mut app);
    assert!(app.disque.objets.est_scellee(&chemin), "le témoin");
    assert!(app.fermer_le_document());
    drop(app);

    std::fs::remove_file(&photo).expect("l'original part");
    let mut app = rouvrir(&d, &document);
    assert_eq!(cles(&app), [chemin.as_str()], "la clé reste celle d'hier");
    assert_eq!(app.disque.objets.lire(&chemin).as_ref(), Some(&octets));
    app.drop_files(&[png(&d, "photo.png", 201)]);
    image_suivante(&mut app);
    let cles = cles(&app);
    assert!(cles.len() == 2 && cles[1].starts_with("fichier:"));
    assert_ne!(app.disque.objets.lire(&cles[1]).as_ref(), Some(&octets));
    assert_eq!(app.disque.objets.lire(&chemin), Some(octets), "intacte");
}

/// **🐞 306 — une photo dont le chemin mène à un tube** ne fait pas attendre l'ouvrier qui la décode.
#[cfg(unix)]
#[test]
fn bug_306_une_photo_qui_est_un_tube_ne_se_lit_pas() {
    let tube = std::env::temp_dir().join(format!("glucose-306-photo-{}", std::process::id()));
    let _ = std::fs::remove_file(&tube);
    let fait = std::process::Command::new("mkfifo").arg(&tube).status();
    assert!(fait.is_ok_and(|s| s.success()), "un tube nommé");
    let objets = Objets::default();
    objets.poser("photo", super::Source::Fichier(tube.clone()));
    let (dire, dit) = std::sync::mpsc::channel();
    std::thread::spawn(move || dire.send(objets.lire("photo")));
    let lu = dit.recv_timeout(std::time::Duration::from_secs(5));
    let _ = std::fs::remove_file(&tube);
    assert_eq!(lu, Ok(None), "personne n'a attendu");
}
