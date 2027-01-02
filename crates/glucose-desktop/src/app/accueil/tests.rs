//! **Une application d'épreuve n'habite pas chez l'utilisateur.**
//!
//! Le défaut s'est présenté deux fois, sous deux noms : les brouillons, puis les aperçus. Les
//! deux fois, une suite d'épreuves déposait des fichiers dans son vrai dossier Glucose. Cette
//! épreuve regarde tout ce qu'une application écrit de durable, d'un coup.

use crate::app::GlucoseApp;

const ECRAN: (f32, f32) = (1080.0, 1400.0);

#[test]
fn test_une_application_hors_lancement_n_ecrit_rien_chez_l_utilisateur() {
    let app = GlucoseApp::new();
    let chez_lui = crate::present::souvenir::dossier();
    let apercus = app
        .renderer
        .magasin
        .atelier
        .dossier_des_apercus()
        .expect("les aperçus sont gardés, comme au vrai lancement");
    assert!(
        app.depot.telechargements.is_none(),
        "une application d'épreuve ne connaît pas ses téléchargements"
    );
    for (quoi, chemin) in [
        ("les brouillons", app.disque.brouillons.as_path()),
        ("les aperçus", apercus),
        (
            "le souvenir de la carte",
            app.souvenir_de_la_carte.as_path(),
        ),
    ] {
        assert!(
            !chemin.starts_with(&chez_lui),
            "{quoi} visent le dossier de l'utilisateur : {}",
            chemin.display()
        );
    }
}

/// **ACCUEIL-1 — la carte d'accueil n'est pas un choix de l'utilisateur** : elle naît par la
/// fabrique d'une carte posée d'un clic, qui la choisit — le document d'accueil part sans rien
/// de choisi. Sinon, au premier lancement, la barre d'action disait « 1 sélectionné », et un
/// agent lisait que l'utilisateur désignait la carte (fiche 81 : Protéo écrivait « il désigne :
/// Bienvenue dans Glucose » alors que personne n'avait rien montré).
#[test]
fn test_le_document_d_accueil_ne_choisit_rien() {
    let app = GlucoseApp::new();
    let tableau = app.store.active_board().expect("le tableau d'accueil");
    assert!(
        tableau.annotations.iter().any(|a| a.id() == "welcome-card"),
        "la carte d'accueil est posée"
    );
    assert!(
        app.store.selected_annotation_ids.is_empty(),
        "rien n'est choisi au lancement : {:?}",
        app.store.selected_annotation_ids
    );
    assert!(app.store.selected_image_ids.is_empty());
    assert!(app.store.selected_folder_ids.is_empty());
}

/// **Le vrai lancement, lui, y habite tout entier** : un seul appel, trois chemins.
#[test]
fn test_habiter_place_tout_dans_le_meme_dossier() {
    let mut app = GlucoseApp::new();
    let dossier = crate::epreuve::le_sien();
    app.habiter(&dossier);
    let apercus = app.renderer.magasin.atelier.dossier_des_apercus();
    assert!(app.disque.brouillons.starts_with(&dossier));
    assert!(apercus.is_some_and(|a| a.starts_with(&dossier)));
    assert!(app.souvenir_de_la_carte.starts_with(&dossier));
}

#[test]
fn test_accueil_2_le_noeud_de_bienvenue_ne_nait_pas_sous_la_barre() {
    let mut app = crate::app::GlucoseApp::new();
    app.montrer_l_accueil(ECRAN);
    let vue = app.store.viewport();
    let haut = f64::from(app.ui.header_height());
    assert!(
        vue.y > haut,
        "le titre doit paraître sous la barre : {} <= {haut}",
        vue.y
    );
    assert!(vue.x > 0.0, "et décollé du bord");
    assert!(
        !app.store.journal.can_undo(),
        "regarder ailleurs n'est pas un geste à défaire"
    );
}

/// **Glucose s'arrête sans se fermer** (tué, une panne) après les premiers mots : rouvert, le document se regarde d'où on
/// l'écrivait, le titre de l'accueil sous la barre et non derrière.
#[test]
fn accueil_415_la_premiere_vue_survit_a_un_arret_sans_fermeture() {
    let dossier = crate::epreuve::Dossier::nouveau("accueil-415");
    let mut app = GlucoseApp::new();
    app.habiter(&dossier);
    app.montrer_l_accueil(ECRAN);
    let vue = app.store.viewport();
    let tableau = app.store.active_board_id().to_string();
    let mot = glucose_core::types::Annotation::text("mot", 0.0, 0.0, "mot");
    app.store.add_annotation(&tableau, mot);
    app.consigner();
    let ecriture = app.disque.ecriture.as_ref().expect("le brouillon est né");
    ecriture.synchroniser().expect("écrit");
    // Le fichier tel qu'il est à cet instant : personne n'a fermé.
    let laisse = dossier.join("laisse.glucose");
    std::fs::copy(&ecriture.chemin, &laisse).expect("copié");
    let mut relu = GlucoseApp::new();
    relu.habiter(&dossier);
    relu.open_from(laisse);
    assert!(relu.store.project.annotation(&tableau, "mot").is_some());
    assert_eq!(relu.store.viewport(), vue);
}

/// **La carte se lit au téléphone** : ses lettres à la taille de l'interface, ou moins pour tenir dans l'écran — debout,
/// couché ; au bureau, rien ne change.
#[test]
fn accueil_523_la_carte_se_lit_a_chaque_densite() {
    for densite in [1.0_f32, 1.5, 2.625, 5.0] {
        let mut app = crate::app::GlucoseApp::new();
        app.ui.scale_factor = densite;
        app.montrer_l_accueil(ECRAN);
        let vue = app.store.viewport();
        let b = app.store.project.active_board_id.clone();
        let carte = app.store.content_bounds(&b).expect("la carte");
        let (w, h) = ECRAN;
        let (x, y) = vue.vers_l_ecran((carte.right(), carte.bottom()));
        assert!(
            x <= f64::from(w) && y <= f64::from(h),
            "{densite} : {x} {y}"
        );
        let voulue = f64::from(app.ui.scale());
        let entiere = (vue.scale - voulue).abs() < 1e-9;
        let serree = x > f64::from(w) * 0.8 || y > f64::from(h) * 0.8;
        assert!(entiere || serree, "{densite} : trop petite, {}", vue.scale);
        assert!(densite > 1.0 || entiere, "au bureau, la taille d'avant");
    }
    // Une barre d'état en haut de l'écran ne rétrécit pas ses lettres.
    let vue = |barre: f32| {
        let mut app = crate::app::GlucoseApp::new();
        (app.ui.scale_factor, app.ui.marges.haut) = (2.625, barre);
        app.montrer_l_accueil((1080.0, 2400.0));
        app.store.viewport()
    };
    let (sans, avec) = (vue(0.0), vue(128.0));
    assert_eq!((sans.scale, sans.x), (avec.scale, avec.x));
    assert_eq!(sans.y + 128.0, avec.y);
}

#[test]
fn test_accueil_2_seul_un_lancement_sans_rien_a_rouvrir_le_montre() {
    let reprise = include_str!("../../persist/reprise.rs");
    assert!(reprise.contains("accueil_a_montrer = rouvert == \"rien\""));
    let fenetre = include_str!("../fenetre.rs");
    assert!(fenetre.contains("std::mem::take(&mut self.lancement.accueil_a_montrer)"));
}

/// **Née sans connaître son écran, la fenêtre replace l'accueil quand elle l'apprend** (fiche 725) : la même vue que si elle l'avait
/// su. Dès qu'on a bougé la vue, ou écrit, elle n'y touche plus.
#[test]
fn accueil_725_il_se_replace_quand_la_fenetre_apprend_son_ecran() {
    const TELEPHONE: (f32, f32) = (1080.0, 2400.0);
    let nee = |densite: f32, ecran| {
        let mut app = GlucoseApp::new();
        app.ui.scale_factor = densite;
        app.montrer_l_accueil(ecran);
        app
    };
    let apprendre = |app: &mut GlucoseApp| {
        app.ui.scale_factor = 2.75;
        app.replacer_l_accueil(TELEPHONE);
        app.store.viewport()
    };
    let voulue = nee(2.75, TELEPHONE).store.viewport();
    let mut app = nee(1.0, ECRAN);
    assert_ne!(app.store.viewport(), voulue);
    assert_eq!(apprendre(&mut app), voulue);
    // Une seconde fois, elle se replace encore : l'échelle vient avant la taille.
    assert_eq!(apprendre(&mut app), voulue);

    let tableau = app.store.active_board_id().to_string();
    let mut bougee = nee(1.0, ECRAN);
    let ailleurs = glucose_core::types::Viewport {
        x: 7.0,
        y: 9.0,
        scale: 1.0,
    };
    bougee.store.set_viewport(&tableau, ailleurs);
    assert_eq!(apprendre(&mut bougee), ailleurs);
    let mut ecrite = nee(1.0, ECRAN);
    let avant = ecrite.store.viewport();
    let mot = glucose_core::types::Annotation::text("mot", 0.0, 900.0, "mot");
    ecrite.store.add_annotation(&tableau, mot);
    assert_eq!(apprendre(&mut ecrite), avant);
}

#[test]
fn accueil_725_la_fenetre_le_replace_a_chaque_changement() {
    // L'échelle dans l'un, la taille dans l'autre.
    for source in [
        include_str!("../evenements.rs"),
        include_str!("../fenetre.rs"),
    ] {
        assert_eq!(source.matches("self.replacer_l_accueil(").count(), 1);
    }
    let retaille = "self.fenetre_retaillee((size.width.max(1), size.height.max(1)))";
    assert_eq!(
        include_str!("../evenements.rs").matches(retaille).count(),
        1
    );
}
