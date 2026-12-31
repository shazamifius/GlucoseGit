//! 🐞 545 : dix épingles partagées d'affilée, chaque téléchargement coupé en route, dix images à la fin. Aucune épreuve n'atteint
//! le réseau : la recherche est la leur.

use super::*;
use crate::plateforme::moisson::{Depot, Moisson, Recu};
use crate::plateforme::sources::Apercu;
use std::sync::atomic::{AtomicBool, Ordering};

const PHRASE: &str = "Take a look! \u{1F4CC}";

fn image() -> Recu {
    let mut p = tiny_skia::Pixmap::new(300, 200).expect("pixmap");
    p.fill(tiny_skia::Color::from_rgba8(120, 60, 200, 255));
    Recu::nouveau("epingle.png", p.encode_png().expect("png")).expect("un reçu")
}

fn page(adresse: &str, venue: bool) -> Moisson {
    Moisson {
        recus: venue.then(image).into_iter().collect(),
        echec: (!venue).then(|| "son image n'est pas venue".to_string()),
        page: Some(Apercu {
            adresse: adresse.into(),
            titre: Some("Une épingle".into()),
            description: Some("Découvrez cette Épingle de Quelqu'un".into()),
            photos: vec![format!("{adresse}.jpg")],
        }),
        ..Moisson::default()
    }
}

fn app(recherche: fn(&[String]) -> Result<Moisson, String>, reglages: &Path) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.lancement.reglages = reglages.to_path_buf();
    app.depot.relances.recherche_de_page = recherche;
    app
}

fn partager(app: &mut GlucoseApp, adresse: &str, seuls: &str) {
    app.recevoir_le_depot(Depot::Adresse {
        numero: None,
        adresse: adresse.into(),
        mots: Some(Mots {
            poses: format!("{seuls} [{adresse}]({adresse})"),
            seuls: seuls.into(),
        }),
        ou: None,
    });
}

/// La boucle, jusqu'à ce que plus rien ne soit en chemin.
fn attendre(app: &mut GlucoseApp) {
    let fin = Instant::now() + Duration::from_secs(20);
    app.relever_les_depots();
    while !app.depot.en_chemin.is_empty() {
        assert!(Instant::now() < fin, "rien n'arrive");
        std::thread::sleep(Duration::from_millis(2));
        app.relever_les_depots();
    }
}

/// Combien d'images, combien de textes.
fn compte(app: &GlucoseApp) -> (usize, usize) {
    let b = app.store.active_board().expect("un tableau");
    let textes = b
        .annotations
        .iter()
        .filter(|a| matches!(a, Annotation::Text { .. }));
    (b.images.len(), textes.count())
}

/// **La nuit du 31/12.** Dix partages, le réseau coupé pour tous ; on revient : dix images, chacune à la place de son texte, qui
/// n'était que la phrase de Pinterest.
#[test]
fn bug_545_dix_partages_coupes_dix_images_au_retour() {
    static RESEAU: AtomicBool = AtomicBool::new(false);
    fn chercher(a: &[String]) -> Result<Moisson, String> {
        match RESEAU.load(Ordering::SeqCst) {
            true => Ok(page(&a[0], true)),
            false => Err("la connexion a été coupée".into()),
        }
    }
    let d = crate::epreuve::Dossier::nouveau("bug-545");
    let mut app = app(chercher, &d);
    let vide = compte(&app);
    for i in 0..10 {
        partager(&mut app, &format!("https://pin.it/{i}"), PHRASE);
    }
    attendre(&mut app);
    assert_eq!(
        compte(&app),
        (vide.0, vide.1 + 10),
        "dix liens, aucune image"
    );
    RESEAU.store(true, Ordering::SeqCst);
    app.redemander_les_images();
    assert!(app.depot.en_chemin.len() <= ENSEMBLE, "pas dix à la fois");
    attendre(&mut app);
    assert_eq!(
        compte(&app),
        (vide.0 + 10, vide.1),
        "dix images, et plus un texte"
    );
    assert_eq!(retenues(&d), [], "plus rien n'est attendu");
    let images = &app.store.active_board().expect("un tableau").images;
    assert!(
        images.iter().all(|i| i.source_url.is_some()),
        "le lien reste, au double-clic"
    );
}

/// **Glucose fermé entre les deux** : le lancement suivant retrouve ce qui manquait, dans le même bloc.
#[test]
fn bug_545_un_autre_lancement_redemande_ce_qui_manquait() {
    let d = crate::epreuve::Dossier::nouveau("bug-545-relance");
    let mut avant = app(|_| Err("coupée".into()), &d);
    partager(&mut avant, "https://pin.it/abc", PHRASE);
    attendre(&mut avant);
    let projet = avant.store.project.clone();
    let (images, textes) = compte(&avant);
    drop(avant);

    let mut apres = app(|a| Ok(page(&a[0], true)), &d);
    apres.store.load_project(projet);
    attendre(&mut apres);
    assert_eq!(compte(&apres), (images + 1, textes - 1));
}

/// **La page est venue, pas son image** : ce n'est pas une réussite. Elle se redemande, et l'image prend la place du texte.
#[test]
fn bug_545_une_page_sans_l_image_qu_elle_annonce_se_redemande() {
    static VENUE: AtomicBool = AtomicBool::new(false);
    fn chercher(a: &[String]) -> Result<Moisson, String> {
        Ok(page(&a[0], VENUE.load(Ordering::SeqCst)))
    }
    let d = crate::epreuve::Dossier::nouveau("bug-545-page");
    let mut app = app(chercher, &d);
    let vide = compte(&app);
    partager(&mut app, "https://pin.it/xyz", PHRASE);
    attendre(&mut app);
    assert_eq!(compte(&app), (vide.0, vide.1 + 1), "la page, sans image");
    assert_eq!(retenues(&d).len(), 1, "son image est attendue");
    VENUE.store(true, Ordering::SeqCst);
    app.redemander_les_images();
    attendre(&mut app);
    assert_eq!(compte(&app), (vide.0 + 1, vide.1));
}

/// **Ses mots à lui restent** : ceux qu'il a écrits avec le partage, sous l'image ; un texte qu'il a retouché, tel quel.
#[test]
fn bug_545_les_mots_qu_il_a_ecrits_restent() {
    static RESEAU: AtomicBool = AtomicBool::new(false);
    fn chercher(a: &[String]) -> Result<Moisson, String> {
        match RESEAU.load(Ordering::SeqCst) {
            true => Ok(page(&a[0], true)),
            false => Err("coupée".into()),
        }
    }
    let d = crate::epreuve::Dossier::nouveau("bug-545-mots");
    let mut app = app(chercher, &d);
    let vide = compte(&app);
    partager(&mut app, "https://pin.it/a", "pour le mur du salon");
    partager(&mut app, "https://pin.it/b", PHRASE);
    attendre(&mut app);
    let board = app.store.project.active_board_id.clone();
    let retouche = app.ui.pages[1].texte.clone();
    app.store
        .ecrire_le_texte(&board, &retouche, "j'aime surtout le bas");
    RESEAU.store(true, Ordering::SeqCst);
    app.redemander_les_images();
    let cherchees = app.ui.pages.iter().filter(|p| p.en_route).count();
    assert_eq!(cherchees, 1, "le texte retouché n'attend plus rien");
    attendre(&mut app);
    assert_eq!(
        compte(&app),
        (vide.0 + 1, vide.1 + 2),
        "une image, ses deux textes"
    );
    let textes = app.texte_pose(&board, &retouche);
    assert_eq!(textes.as_deref(), Some("j'aime surtout le bas"));
}

/// **Un autre document ne cherche pas ce qui n'est pas à lui**, et n'en retient aucune page.
#[test]
fn bug_545_un_autre_document_ne_redemande_rien() {
    let d = crate::epreuve::Dossier::nouveau("bug-545-autre");
    let mut avant = app(|_| Err("coupée".into()), &d);
    partager(&mut avant, "https://pin.it/abc", PHRASE);
    attendre(&mut avant);
    let mut autre = app(|a| Ok(page(&a[0], true)), &d);
    attendre(&mut autre);
    assert!(autre.ui.pages.is_empty(), "{:?}", autre.ui.pages);
    assert_eq!(retenues(&d).len(), 1, "elle attend toujours son document");
}

/// Une image qui ne vient jamais finit par ne plus se redemander.
#[test]
fn bug_545_on_finit_par_y_renoncer() {
    let d = crate::epreuve::Dossier::nouveau("bug-545-jamais");
    let mut app = app(|_| Err("l'adresse ne mène à rien (404)".into()), &d);
    partager(&mut app, "https://pin.it/morte", PHRASE);
    for _ in 0..ESSAIS + 3 {
        attendre(&mut app);
        app.redemander_les_images();
    }
    assert!(app.depot.attendues.liste.is_empty());
    assert!(app.depot.en_chemin.is_empty(), "et rien ne repart");
}

#[test]
fn bug_545_une_ligne_du_fichier_se_relit() {
    let a = Attendue {
        board: "main".into(),
        texte: "text-1".into(),
        photo: "img-1".into(),
        adresse: "https://pin.it/a".into(),
        pose: "deux\nlignes,\tun \\n et une fin \\".into(),
        seuls: String::new(),
        essais: 3,
    };
    assert_eq!(Attendue::lire(&a.ecrire()), Some(a));
    assert_eq!(Attendue::lire("n'importe quoi"), None);
}
