//! LU-1 : ce qui attend d'être lu, ce qui le lit, et ce qui n'en sort jamais.

use super::*;
use crate::agents::json::Json;
use crate::commandes::Commande;
use crate::epreuve::Dossier;
use glucose_core::store::journal::Main;
use glucose_core::types::Annotation;

/// Un document à lui, son texte `q` dedans, ouvert dans ce dossier : tout ce qu'il porte est lu.
fn application(dossier: &Dossier) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.habiter(dossier);
    sous(
        &mut app,
        Main::Humain,
        "glucose_poser_texte",
        r#"{"id":"q","texte":"Une question ?","x":300,"y":300}"#,
    );
    app.suivre_les_non_lus();
    app
}

fn ia() -> Main {
    Main::Agent("claude".into())
}

/// Un geste sous cette main, écrit dans l'histoire.
fn sous(app: &mut GlucoseApp, main: Main, outil: &str, arguments: &str) -> Json {
    // Deux mains n'écrivent jamais dans la même milliseconde ; une épreuve, si.
    std::thread::sleep(std::time::Duration::from_millis(2));
    app.store.journal.main = main;
    let lus = Json::lire(arguments).expect("des arguments");
    let fait = app.executer_pour_un_agent(outil, &lus);
    let fait = fait.unwrap_or_else(|e| panic!("{outil} a échoué : {e}"));
    app.consigner();
    app.store.journal.main = Main::Humain;
    app.suivre_les_non_lus();
    fait
}

fn repondre(app: &mut GlucoseApp, id: &str) {
    let mots = format!(r#"{{"a":"q","id":"{id}","texte":"La réponse {id}."}}"#);
    sous(app, ia(), "glucose_repondre", &mots);
}

fn attendent(app: &GlucoseApp) -> Vec<&str> {
    app.non_lus
        .attendent
        .iter()
        .map(|n| n.id.as_str())
        .collect()
}

fn poser_la_vue(app: &mut GlucoseApp, vue: Viewport) {
    let board = app.store.project.active_board_id.clone();
    app.store.set_viewport(&board, vue);
}

/// La vue vient sur ce nœud, à cette échelle, et rien ne bouge le temps de le lire.
fn regarder(app: &mut GlucoseApp, id: &str, echelle: f64) {
    let boite = app.emprise_vue(id).expect("il est là");
    let vue = Viewport {
        scale: echelle,
        x: 400.0 - boite.left * echelle,
        y: 400.0 - boite.top * echelle,
    };
    poser_la_vue(app, vue);
    app.suivre_les_non_lus();
    laisser_le_temps(app);
}

fn laisser_le_temps(app: &mut GlucoseApp) {
    let avant = |t: Instant| {
        t.checked_sub(LE_TEMPS_DE_LIRE)
            .expect("la machine est allumée depuis plus longtemps")
    };
    if let Some((_, _, depuis)) = &mut app.non_lus.vue {
        *depuis = avant(*depuis);
    }
    for n in &mut app.non_lus.attendent {
        n.depuis = avant(n.depuis);
    }
}

#[test]
fn lu_690_un_document_qu_on_ouvre_pour_la_premiere_fois_est_lu() {
    let dossier = Dossier::nouveau("lu-690-a");
    let mut app = GlucoseApp::new();
    app.habiter(&dossier);
    app.store.journal.main = ia();
    for i in 0..500 {
        let board = app.store.project.active_board_id.clone();
        app.store.add_annotation(
            &board,
            Annotation::text(format!("n{i}"), 0.0, 40.0 * f64::from(i), "neuf"),
        );
    }
    app.consigner();
    app.suivre_les_non_lus();
    assert_eq!(
        attendent(&app),
        Vec::<&str>::new(),
        "sinon, un sapin de Noël"
    );
    sous(
        &mut app,
        ia(),
        "glucose_poser_texte",
        r#"{"id":"apres","texte":"Venu après."}"#,
    );
    assert_eq!(attendent(&app), ["apres"]);
}

#[test]
fn lu_690_seules_les_reponses_a_ses_textes_se_comptent() {
    let dossier = Dossier::nouveau("lu-690-b");
    let mut app = application(&dossier);
    assert_eq!(
        app.pastille_des_reponses(),
        None,
        "sans réponse, elle se tait"
    );
    sous(
        &mut app,
        ia(),
        "glucose_poser_texte",
        r#"{"id":"seul","texte":"Un compte rendu."}"#,
    );
    repondre(&mut app, "r1");
    assert_eq!(app.non_lus.reponses(), 1);
    // Une IA répond à une IA : ce n'est pas à lui qu'on répond.
    sous(
        &mut app,
        Main::Agent("autre".into()),
        "glucose_repondre",
        r#"{"a":"seul","id":"entre-elles","texte":"Oui."}"#,
    );
    repondre(&mut app, "r2");
    assert_eq!(
        app.pastille_des_reponses().expect("deux").texte,
        "2 réponses"
    );
    assert_eq!(attendent(&app).len(), 4, "chacun a pourtant son point");
}

#[test]
fn lu_690_ce_qu_il_ecrit_et_ce_qu_il_deplace() {
    let dossier = Dossier::nouveau("lu-690-c");
    let mut app = application(&dossier);
    repondre(&mut app, "r1");
    sous(
        &mut app,
        Main::Humain,
        "glucose_poser_texte",
        r#"{"id":"mien","texte":"À moi."}"#,
    );
    sous(
        &mut app,
        Main::Humain,
        "glucose_deplacer",
        r#"{"id":"mien","x":2000,"y":2000}"#,
    );
    assert_eq!(attendent(&app), ["r1"], "son geste ailleurs ne lit rien");
    sous(
        &mut app,
        Main::Humain,
        "glucose_ecrire",
        r#"{"id":"r1","texte":"Corrigée par moi."}"#,
    );
    assert_eq!(
        attendent(&app),
        Vec::<&str>::new(),
        "il l'a lue pour l'écrire"
    );
}

#[test]
fn lu_690_un_noeud_recrit_n_est_pas_neuf_une_reponse_si() {
    let dossier = Dossier::nouveau("lu-690-d");
    let mut app = application(&dossier);
    sous(
        &mut app,
        ia(),
        "glucose_poser_texte",
        r#"{"id":"service","texte":"21 h 05"}"#,
    );
    repondre(&mut app, "r1");
    let tous: Vec<usize> = (0..app.non_lus.attendent.len()).collect();
    app.marquer_lus(&tous);
    // L'histoire date à la milliseconde.
    std::thread::sleep(Duration::from_millis(3));
    sous(
        &mut app,
        ia(),
        "glucose_ecrire",
        r#"{"id":"service","texte":"21 h 06"}"#,
    );
    assert_eq!(attendent(&app), Vec::<&str>::new());
    sous(
        &mut app,
        ia(),
        "glucose_ecrire",
        r#"{"id":"r1","texte":"Non : je me trompais."}"#,
    );
    assert_eq!(attendent(&app), ["r1"]);
}

#[test]
fn lu_690_lu_c_est_l_avoir_eu_sous_les_yeux() {
    let dossier = Dossier::nouveau("lu-690-e");
    let mut app = application(&dossier);
    repondre(&mut app, "r1");
    poser_la_vue(
        &mut app,
        Viewport {
            scale: 1.0,
            x: -90_000.0,
            y: 0.0,
        },
    );
    app.suivre_les_non_lus();
    laisser_le_temps(&mut app);
    app.la_main_a_lu();
    assert_eq!(attendent(&app), ["r1"], "hors de l'écran");
    regarder(&mut app, "r1", 0.3);
    app.la_main_a_lu();
    assert_eq!(attendent(&app), ["r1"], "trop petit pour se lire");
    regarder(&mut app, "r1", 1.0);
    app.suivre_les_non_lus();
    assert_eq!(attendent(&app), ["r1"], "sans un geste, il dort peut-être");
    app.non_lus.vue.as_mut().expect("une vue").2 = Instant::now();
    app.la_main_a_lu();
    assert_eq!(attendent(&app), ["r1"], "la vue ne s'est pas arrêtée");
    laisser_le_temps(&mut app);
    let molette = winit::event::WindowEvent::MouseWheel {
        device_id: winit::event::DeviceId::dummy(),
        delta: winit::event::MouseScrollDelta::LineDelta(0.0, -1.0),
        phase: winit::event::TouchPhase::Moved,
    };
    app.evenement_de_la_main(&molette);
    assert_eq!(
        attendent(&app),
        Vec::<&str>::new(),
        "il l'avait sous les yeux, et passe à la suite"
    );
}

#[test]
fn lu_690_arrive_sous_la_main_il_n_est_pas_lu_dans_la_seconde() {
    let dossier = Dossier::nouveau("lu-690-f");
    let mut app = application(&dossier);
    regarder(&mut app, "q", 1.0);
    repondre(&mut app, "r1");
    app.la_main_a_lu();
    assert_eq!(attendent(&app), ["r1"]);
}

#[test]
fn lu_690_la_pastille_mene_de_la_plus_ancienne_a_la_suivante() {
    let dossier = Dossier::nouveau("lu-690-g");
    let mut app = application(&dossier);
    assert!(
        !app.executer(Commande::ReponseSuivante),
        "rien à lire : elle ne s'offre pas"
    );
    repondre(&mut app, "r1");
    std::thread::sleep(Duration::from_millis(3));
    repondre(&mut app, "r2");
    let (x, y, l, h) = app.pastille_des_reponses().expect("deux").place;
    let sous_la_main = Pointer {
        x: x + l / 2.0,
        y: y + h / 2.0,
    };
    assert!(app.cliquer_les_reponses(sous_la_main));
    assert_eq!(app.non_lus.menee.as_ref().expect("menée").1, "r1");
    assert_eq!(app.non_lus.reponses(), 2, "y aller n'est pas l'avoir lue");
    assert!(app.executer(Commande::ReponseSuivante));
    assert_eq!(attendent(&app), ["r2"], "demander la suivante, si");
    assert!(app.executer(Commande::ReponseSuivante));
    assert_eq!(app.pastille_des_reponses(), None);
    assert!(
        !app.cliquer_les_reponses(sous_la_main),
        "partie, elle ne prend plus le clic"
    );
}

/// **Au téléphone, la languette de la barre ne couvre ni ses mots ni sa cible** : on lisait « réponses », sans le nombre.
#[test]
fn lu_728_la_languette_laisse_lire_la_pastille() {
    let dossier = Dossier::nouveau("lu-728");
    let mut app = application(&dossier);
    repondre(&mut app, "r1");
    let au_large = app.pastille_des_reponses().expect("une").place;
    app.ui.rail.actif = true;
    let typo = crate::typography::Typography::new();
    let (lx, ly, ll, lh) = rail::layout_rail(&app.ui, &typo, (1080.0, 2400.0)).languette;
    let (x, y, l, h) = app.pastille_des_reponses().expect("une").place;
    assert!(au_large.0 < lx + ll, "sans rail, elle reste au bord");
    assert!(x >= lx + ll, "elle commence après la languette");
    let au_bout = |x: f32| Pointer { x, y: y + h / 2.0 };
    assert!(y + h / 2.0 < ly + lh, "à la même hauteur");
    assert!(
        !app.cliquer_les_reponses(au_bout(lx + ll - 1.0)),
        "la languette garde sa place"
    );
    assert!(app.cliquer_les_reponses(au_bout(x + l - 1.0)));
}

#[test]
fn lu_690_ferme_puis_rouvert_le_meme_compte() {
    let dossier = Dossier::nouveau("lu-690-h");
    let mut app = application(&dossier);
    repondre(&mut app, "r1");
    std::thread::sleep(Duration::from_millis(3));
    repondre(&mut app, "r2");
    // Lue dans le désordre : l'ancienne attend encore.
    app.marquer_lus(&[1]);
    app.suivre_les_non_lus();
    // Un autre lancement : rien en mémoire, le même fichier sur cet appareil.
    app.non_lus = NonLus::default();
    app.suivre_les_non_lus();
    assert_eq!(attendent(&app), ["r1"]);
}

/// **Ce qu'on a lu ou pas ne sort jamais de l'appareil** : ni par le document, ni par ce qu'une IA lit.
#[test]
fn lu_690_rien_n_en_sort() {
    let dossier = Dossier::nouveau("lu-690-i");
    let mut app = application(&dossier);
    repondre(&mut app, "r1");
    let au_repos = |app: &GlucoseApp| {
        let e = app.disque.ecriture.as_ref().expect("un document");
        let fini = e.synchroniser_plus_tard().recv().expect("le scribe répond");
        fini.expect("écrit");
        std::fs::read(&e.chemin).expect("lisible")
    };
    let dit = |app: &mut GlucoseApp| {
        let lu = sous(app, ia(), "glucose_lire", r#"{"niveau":"complet"}"#);
        let neuf = sous(app, ia(), "glucose_quoi_de_neuf", r#"{"depuis":0}"#);
        format!("{lu:?}{neuf:?}")
    };
    let (avant, octets) = (dit(&mut app), au_repos(&app));
    app.marquer_lus(&[0]);
    app.suivre_les_non_lus();
    assert_eq!(dit(&mut app), avant, "une IA lit la même chose");
    assert_eq!(au_repos(&app), octets, "le document n'a pas changé");
}

#[test]
fn lu_690_son_autre_appareil_du_meme_nom_c_est_lui() {
    let dossier = Dossier::nouveau("lu-690-j");
    let mut app = application(&dossier);
    app.store.proprietaire = Some("Loup Jaune".into());
    let telephone = |nom: &str| Main::Participant {
        marque: "7e1".into(),
        nom: nom.into(),
    };
    sous(
        &mut app,
        telephone("Loup Jaune"),
        "glucose_poser_texte",
        r#"{"id":"du-telephone","texte":"Écrit dehors ?"}"#,
    );
    assert_eq!(attendent(&app), Vec::<&str>::new());
    sous(
        &mut app,
        ia(),
        "glucose_repondre",
        r#"{"a":"du-telephone","id":"r","texte":"Oui."}"#,
    );
    assert_eq!(app.non_lus.reponses(), 1, "on répond à un texte à lui");
    sous(
        &mut app,
        telephone("Chat Orange"),
        "glucose_poser_texte",
        r#"{"id":"autre","texte":"Bonjour."}"#,
    );
    assert_eq!(attendent(&app), ["r", "autre"]);
}

/// Le point se pose dans la marge de gauche, et rétrécit avec le nœud.
#[test]
fn lu_690_le_point_est_dans_la_marge() {
    let dossier = Dossier::nouveau("lu-690-k");
    let mut app = application(&dossier);
    sous(
        &mut app,
        ia(),
        "glucose_poser_texte",
        r#"{"id":"n","texte":"Neuf."}"#,
    );
    regarder(&mut app, "n", 1.0);
    let [(x, _, de_pres)] = app.points_des_non_lus()[..] else {
        panic!("un point")
    };
    assert!(x < 400.0 && x > 370.0, "à gauche du nœud, posé à 400 : {x}");
    regarder(&mut app, "n", 0.5);
    let [(_, _, de_loin)] = app.points_des_non_lus()[..] else {
        panic!("un point")
    };
    assert!((de_loin - de_pres / 2.0).abs() < 0.01);
    regarder(&mut app, "n", 0.1);
    assert!(app.points_des_non_lus().is_empty(), "de loin, rien");
    // Aussi large que l'écran, sa marge est dehors : il se lit pourtant, et son point reste au bord.
    let board = app.store.project.active_board_id.clone();
    let boite = app.emprise_vue("n").expect("il est là");
    let vue = Viewport {
        scale: 1.0,
        x: -boite.left - 5.0,
        y: 400.0 - boite.top,
    };
    app.store.set_viewport(&board, vue);
    app.suivre_les_non_lus();
    assert!(app.points_des_non_lus()[0].0 >= 0.0, "au bord de l'écran");
    laisser_le_temps(&mut app);
    app.la_main_a_lu();
    assert_eq!(attendent(&app), Vec::<&str>::new());
}

/// **« C'est moi »** (fiche 708) : tenir la rangée d'une note signée d'un autre nom demande si c'est la personne. Oui : elle se lit
/// « Toi », n'attend plus d'être lue, une IA qui lui répond compte pour une réponse, et la recherche revient avec ses mots.
#[test]
fn neuve_708_c_est_moi_reconnait_un_autre_appareil() {
    use crate::commandes::Commande;
    use crate::ui::question::{Reponse, Suite};
    let dossier = Dossier::nouveau("moi-708");
    let mut app = application(&dossier);
    // Le nom d'ici est tiré au sort parmi cent : une fois sur cent, c'était celui du téléphone.
    app.store.proprietaire = Some("Loup Jaune".into());
    app.basculer_l_interface();
    let telephone = Main::Participant {
        marque: "7e1".into(),
        nom: "Lapin Rouge".into(),
    };
    let poser = r#"{"id":"dehors","texte":"Une idée de couleur, dehors."}"#;
    sous(&mut app, telephone, "glucose_poser_texte", poser);
    let repondre = r#"{"a":"dehors","id":"r","texte":"Bonne idée."}"#;
    sous(&mut app, ia(), "glucose_repondre", repondre);
    assert_eq!(
        (attendent(&app), app.non_lus.reponses()),
        (vec!["dehors", "r"], 0)
    );
    let chercher = |app: &mut GlucoseApp| {
        assert!(app.executer(Commande::Chercher));
        let (q, _) = app.ui.question.as_mut().expect("la recherche");
        q.champ.as_mut().expect("un champ").texte = "couleur".into();
        app.suivre_la_palette();
    };
    let signee = |app: &GlucoseApp| {
        app.ui.question.as_ref().expect("elle").0.precisions[0]
            .1
            .texte
            .clone()
    };
    let tenir = |app: &mut GlucoseApp| {
        app.ui.question.as_mut().expect("elle").0.sous_le_doigt = Some(Reponse::Choix(0));
        assert!(app.appui_long_sur_la_question());
        let suite = &app.ui.question.as_ref().expect("la demande").1;
        assert!(matches!(suite, Suite::CEstMoi { .. }), "{suite:?}");
    };
    chercher(&mut app);
    assert!(signee(&app).starts_with("Lapin Rouge"), "{}", signee(&app));
    tenir(&mut app);
    app.repondre_a_la_question(Some(Reponse::Annuler));
    assert!(
        signee(&app).starts_with("Lapin Rouge"),
        "elle revient, rien n'a changé"
    );
    tenir(&mut app);
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert!(signee(&app).starts_with("Toi"), "{}", signee(&app));
    app.suivre_les_non_lus();
    assert_eq!((attendent(&app), app.non_lus.reponses()), (vec!["r"], 1));
    // Et l'on se dédit de la même façon.
    tenir(&mut app);
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert!(signee(&app).starts_with("Lapin Rouge"));
}

/// Une IA n'est pas la personne : tenir sa rangée ne demande rien.
#[test]
fn neuve_708_une_ia_ne_se_reconnait_pas() {
    use crate::commandes::Commande;
    use crate::ui::question::{Reponse, Suite};
    let dossier = Dossier::nouveau("moi-708-ia");
    let mut app = application(&dossier);
    sous(
        &mut app,
        ia(),
        "glucose_poser_texte",
        r#"{"id":"n","texte":"La couleur."}"#,
    );
    assert!(app.executer(Commande::Chercher));
    app.ui
        .question
        .as_mut()
        .expect("elle")
        .0
        .champ
        .as_mut()
        .expect("un champ")
        .texte = "couleur".into();
    app.suivre_la_palette();
    app.ui.question.as_mut().expect("elle").0.sous_le_doigt = Some(Reponse::Choix(0));
    app.appui_long_sur_la_question();
    assert!(matches!(
        app.ui.question.as_ref().expect("elle").1,
        Suite::Palette(_)
    ));
}
