//! 🐞 170 : le même document, par les trois chemins, devient le même document courant.

use crate::persist::adopter::Memoire;
use crate::persist::disque::tests::{application, dossier};
use glucose_core::types::{Board, Project};

/// Le témoin tel qu'un fichier le porte : des textes plus bas que leur texte (48 pour deux cents).
fn temoin() -> Project {
    glucose_core::synth::witness().project
}

/// Le contenu des tableaux, sans leur vue : un fichier écrit la sienne à part.
fn contenu(boards: &[Board]) -> Vec<Board> {
    let vue = glucose_core::types::Viewport::default();
    boards
        .iter()
        .map(|b| Board {
            viewport: vue,
            ..b.clone()
        })
        .collect()
}

/// Ce que l'ajustement en fait, mesuré à part.
fn ajuste(app: &crate::app::GlucoseApp) -> Vec<Board> {
    let mut boards = temoin().boards;
    crate::interactions::resize::ajuster_les_cartes(&mut boards, &app.renderer);
    contenu(&boards)
}

/// **Ouvert, importé, rejoint ou neuf : les textes sont ajustés, au bit près.** Le canevas
/// rejoint (la base reçue de celui qui partage) passe par la porte du document neuf ; avant, il
/// gardait les hauteurs du fichier, et un texte débordait de sa membrane.
#[test]
fn bug_170_les_trois_chemins_ajustent_les_textes_au_bit_pres() {
    let d = dossier("adopter-170");
    let attendu = ajuste(&application(&d));
    assert_ne!(
        attendu,
        contenu(&temoin().boards),
        "l'épreuve serait aveugle : l'ajustement doit changer le témoin"
    );

    // Ouvert : écrit tel quel sur le disque, puis rouvert dans une autre application.
    let chemin = d.join("temoin.glucose");
    let mut ecrivain = application(&d);
    // Le fichier naît de ce qu'on lui donne au départ : le témoin, sans ajustement.
    ecrivain.disque.depart = Some(temoin());
    ecrivain.save_to(chemin.clone());
    drop(ecrivain);
    let mut ouvert = application(&d);
    let (dit, alerte) = ouvert.ouvrir_et_dire(chemin.clone());
    assert!(
        !alerte && ouvert.project_path.as_deref() == Some(chemin.as_path()),
        "le témoin se rouvre : {dit}"
    );

    let mut importe = application(&d);
    importe.adopter_un_import(temoin());

    let mut rejoint = application(&d);
    rejoint.adopter_ce_projet(temoin());

    for (chemin, app) in [
        ("ouvert", &ouvert),
        ("importé", &importe),
        ("rejoint", &rejoint),
    ] {
        assert!(
            contenu(&app.store.project.boards) == attendu,
            "{chemin} : les tableaux doivent être ceux du témoin ajusté"
        );
    }
}

/// La mémoire d'une histoire arrive au journal, et rien d'elle ne survit au document suivant.
#[test]
fn bug_170_la_memoire_d_une_histoire_suit_son_document() {
    let mut app = application(&dossier("adopter-170-memoire"));
    let memoire = Memoire {
        des_agents: ["pose-par-une-ia".to_string()].into(),
        ..Memoire::default()
    };
    app.adopter_le_projet(temoin(), memoire);
    assert!(app.store.journal.des_agents.contains("pose-par-une-ia"));
    app.adopter_le_projet(temoin(), Memoire::default());
    assert!(app.store.journal.des_agents.is_empty());
}

/// **🐞 202 : vingt lignes dans une boîte basse au-dessus d'un mur, enregistrées, rouvertes** : la
/// boîte s'arrête au mur, à son écart, et ne bouge pas (fiche 441). Avant, l'ajustement de
/// l'ouverture la portait à la hauteur de son texte, et elle recouvrait la photo verrouillée.
#[test]
fn bug_202_rouvert_le_texte_s_arrete_au_mur_sans_bouger() {
    use glucose_core::store::zones::ECART;
    use glucose_core::types::{Annotation, BoardImage};
    let mut projet = Project::new("202");
    let corps: Vec<String> = (1..=20).map(|i| format!("ligne {i}")).collect();
    let mut texte = Annotation::text("basse", -100.0, 150.0, corps.join("\n\n"));
    if let Annotation::Text { width, height, .. } = &mut texte {
        (*width, *height) = (Some(200.0), Some(48.0));
    }
    let mut mur = BoardImage::new("mur", 0.0, 400.0, 600.0, 200.0);
    mur.locked = true;
    let tableau = &mut projet.boards[0];
    (tableau.annotations, tableau.images) = (vec![texte], vec![mur]);
    let octets = glucose_core::persist::encode_document(&projet);
    let rouvert = glucose_core::persist::decode_document(&octets).expect("relu");
    let d = dossier("adopter-202");
    let mut app = application(&d);
    app.adopter_le_projet(rouvert, Memoire::default());
    let boite = (app.store.active_board())
        .and_then(|b| b.annotations.iter().find(|a| a.id() == "basse"))
        .and_then(Annotation::rect)
        .expect("le texte");
    assert_eq!(
        (boite.left, boite.top, boite.width),
        (-100.0, 150.0, 200.0),
        "il a bougé"
    );
    assert!(
        (boite.bottom() - (300.0 - ECART)).abs() < 1e-6,
        "il ne s'arrête pas au mur : {boite:?}"
    );
}

/// **🐞 206 — l'ouverture mesure chaque texte une fois, et c'est la dernière** : le premier ordre
/// d'un agent et la première copie de secours, sur le fil de l'interface, n'en remesurent aucun.
#[test]
fn test_206_l_ouverture_mesure_chaque_texte_une_seule_fois() {
    let d = dossier("adopter-206");
    let mut app = application(&d);
    let mesures = |app: &crate::app::GlucoseApp| app.renderer.mises_en_page.mesures.take();
    mesures(&app);
    app.adopter_le_projet(temoin(), Memoire::default());
    let textes = (app.store.project.boards.iter())
        .flat_map(|b| &b.annotations)
        .filter(|a| matches!(a, glucose_core::types::Annotation::Text { .. }))
        .count();
    assert!(textes > 0, "le témoin a des textes");
    assert_eq!(mesures(&app), textes, "à l'ouverture, chacun une fois");

    // Des images passent, qui oublient les mises en page hors de l'écran.
    app.renderer.mises_en_page.nouvelle_image();
    app.renderer.mises_en_page.nouvelle_image();
    let tableaux: Vec<String> = (app.store.project.boards.iter())
        .map(|b| b.id.clone())
        .collect();
    for b in &tableaux {
        app.poser_les_hauteurs_montrees(b).expect("mesurées");
    }
    assert_eq!(mesures(&app), 0, "le premier ordre d'un agent");
    app.renderer.projet_tel_que_montre(&app.store.project);
    assert_eq!(mesures(&app), 0, "la première copie de secours");
    let _ = std::fs::remove_dir_all(&d);
}

/// 🐞 549 : **rouvert, un document ne redonne pas le nom d'un bloc retiré.** Le fichier ne porte plus le bloc, son histoire si.
#[test]
fn noms_549_un_nom_retire_ne_revient_pas_a_la_reouverture() {
    let d = dossier("adopter-549");
    let chemin = d.join("noms.glucose");
    let mut app = application(&d);
    app.save_to(chemin.clone());
    let tableau = app.store.project.active_board_id.clone();
    let id = app.store.generate_id("text");
    let note = glucose_core::types::Annotation::text(&id, 0.0, 0.0, "ancien");
    app.store.add_annotation(&tableau, note);
    app.save_to(chemin.clone());
    app.store.remove_annotations(&tableau, &[&id]);
    app.save_to(chemin.clone());
    drop(app);
    let mut rouvert = application(&d);
    let (dit, alerte) = rouvert.ouvrir_et_dire(chemin);
    assert!(!alerte, "{dit}");
    assert!(!rouvert.store.id_exists(&id), "il est retiré du fichier");
    assert_ne!(rouvert.store.generate_id("text"), id);
}
