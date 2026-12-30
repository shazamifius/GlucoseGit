//! La vue tient ce qu'on regardait pendant qu'un rangement glisse, et « Revenir » reste offert (fiche 602).

use super::super::ordre::tests::{app, appuyer_sur_revenir, boite, poser, ranger};
use super::*;
use crate::commandes::Commande;
use glucose_core::types::Annotation;

const ECRAN: (f32, f32) = (1440.0, 900.0);

/// La vue se pose à l'échelle `scale`, le coin de ce nœud à (`x`, `y`) de l'écran.
fn regarder(app: &mut GlucoseApp, id: &str, (x, y): (f64, f64), scale: f64) {
    let r = boite(app, id);
    let b = app.store.project.active_board_id.clone();
    let vue = Viewport {
        x: x - r.left * scale,
        y: y - r.top * scale,
        scale,
    };
    app.vol.poser();
    app.store.set_viewport(&b, vue);
}

/// Où ce nœud se voit à l'écran, à l'heure `ms`.
fn a_l_ecran(app: &GlucoseApp, id: &str, ms: f64) -> (f64, f64) {
    let (x, y) = app.coin_vu(id, ms).expect(id);
    app.store.viewport().vers_l_ecran((x, y))
}

fn pres(a: (f64, f64), b: (f64, f64), quoi: &str) {
    let loin = (a.0 - b.0).hypot(a.1 - b.1);
    assert!(loin < 0.01, "{quoi} : {a:?} au lieu de {b:?}");
}

/// Passe les images jusqu'à la fin de la glissade ; à chacune, ce nœud reste là.
fn il_reste(app: &mut GlucoseApp, id: &str, la: (f64, f64), quoi: &str) {
    let depart = app.horloge_ms();
    for pas in 0..=30 {
        let ms = depart + f64::from(pas) * 10.0;
        app.suivre_l_ancre(ms);
        pres(a_l_ecran(app, id, ms), la, quoi);
    }
    app.renderer.glissements.demande_une_image(depart + 1e6);
    app.suivre_l_ancre(depart + 1e6);
    assert_eq!(app.attentes.ancre, None, "{quoi} : arrivée, elle se lâche");
    pres(a_l_ecran(app, id, depart + 1e6), la, quoi);
}

/// **Ce qu'on regardait reste au même endroit de l'écran**, à chaque image : au rangement, à « Revenir », à `Ctrl+Z`. La
/// réponse, elle, change de place dans le tableau : sans la vue qui la suit, elle partait.
#[test]
fn ancre_602_ce_qu_on_regarde_ne_bouge_pas() {
    for retour in ["revenir", "une ia", "ctrl z"] {
        let mut app = app();
        regarder(&mut app, "r", (600.0, 400.0), 1.0);
        let (avant, la) = (boite(&app, "r"), (600.0, 400.0));
        ranger(&mut app);
        assert_ne!(boite(&app, "r"), avant, "elle a changé de place");
        assert!(!app.vol.en_cours(), "la vue ne part pas");
        il_reste(&mut app, "r", la, "rangée");
        match retour {
            "ctrl z" => assert!(app.executer(Commande::Annuler)),
            "revenir" => appuyer_sur_revenir(&mut app, ECRAN),
            _ => {
                let ecrit = r#"{"id":"r3","texte":"Plus loin.","x":60000,"y":0}"#;
                poser(&mut app, "glucose_poser_texte", ecrit);
                appuyer_sur_revenir(&mut app, ECRAN);
            }
        }
        assert_eq!(
            (boite(&app, "r").left, boite(&app, "r").top),
            (avant.left, avant.top)
        );
        il_reste(&mut app, "r", la, retour);
    }
}

/// **La main déplace la vue pendant la glissade** : son pas s'ajoute, il ne se perd pas.
#[test]
fn ancre_602_la_main_s_ajoute() {
    let mut app = app();
    regarder(&mut app, "r", (600.0, 400.0), 1.0);
    ranger(&mut app);
    let ms = app.horloge_ms() + 60.0;
    app.suivre_l_ancre(ms);
    app.store.pan(-130.0, 40.0);
    il_reste(&mut app, "r", (470.0, 440.0), "déplacée par la main");
}

/// **Une saisie, un vol, un autre tableau : la vue lâche** ce qu'elle tenait.
#[test]
fn ancre_602_elle_lache() {
    for cause in ["vol", "geste", "tableau", "nœud parti"] {
        let mut app = app();
        regarder(&mut app, "r", (600.0, 400.0), 1.0);
        ranger(&mut app);
        assert!(app.attentes.ancre.is_some());
        let b = app.store.project.active_board_id.clone();
        match cause {
            "vol" => app.cadrer(false),
            "geste" => app.store.begin_live_edit(),
            "tableau" => app.store.project.active_board_id = "ailleurs".into(),
            _ => app.store.remove_annotations(&b, &["r"]),
        }
        let vue = app.store.viewport();
        app.suivre_l_ancre(app.horloge_ms() + 100.0);
        assert_eq!(app.store.viewport(), vue, "{cause}");
        assert_eq!(app.attentes.ancre, None, "{cause}");
    }
}

/// **Un vol en route arrive où il allait**, si ce qu'il va montrer a bougé.
#[test]
fn ancre_602_un_vol_suit_son_but() {
    let mut app = app();
    regarder(&mut app, "r", (600.0, 400.0), 1.0);
    let but = app.store.viewport();
    regarder(&mut app, "q", (600.0, 400.0), 0.5);
    app.vol.voler_vers(but);
    ranger(&mut app);
    let arrivee = app.vol.cible().expect("il vole encore");
    let r = boite(&app, "r");
    pres(
        arrivee.vers_l_ecran((r.left, r.top)),
        (600.0, 400.0),
        "à l'arrivée",
    );
}

/// **Rien sous les yeux** : la vue va montrer tout le tableau, et seulement alors.
#[test]
fn ancre_602_rien_sous_les_yeux_elle_va_voir() {
    let mut app = app();
    regarder(&mut app, "q", (90_000.0, 0.0), 1.0);
    ranger(&mut app);
    assert!(app.vol.en_cours());
}

/// **Ce qu'on regarde** : la membrane qu'on voit en entier, sinon le texte sous le centre, sinon le plus proche ; jamais un
/// nœud d'une minimisée, ni ce que cache la membrane où l'on est entré.
#[test]
fn ancre_602_ce_qu_on_regarde() {
    let choisi = |app: &GlucoseApp| (app.choisir_l_ancre(app.store.viewport(), None)).map(|a| a.id);
    let mut app = app();
    regarder(&mut app, "m", (300.0, 250.0), 0.2);
    assert_eq!(choisi(&app).as_deref(), Some("m"), "vue en entier");
    regarder(&mut app, "r", (650.0, 430.0), 1.0);
    assert_eq!(choisi(&app).as_deref(), Some("r"), "sous le centre");
    regarder(&mut app, "r", (1000.0, 700.0), 1.0);
    assert_eq!(choisi(&app).as_deref(), Some("r"), "le plus proche");
    regarder(&mut app, "m", (-1500.0, -300.0), 1.0);
    assert_eq!(choisi(&app).as_deref(), Some("m"), "elle seule");
    regarder(&mut app, "m", (90_000.0, 0.0), 1.0);
    assert_eq!(choisi(&app), None, "rien");

    let dehors = r#"{"id":"d","texte":"Dehors.","x":-400,"y":100}"#;
    poser(&mut app, "glucose_poser_texte", dehors);
    regarder(&mut app, "d", (700.0, 450.0), 1.0);
    assert_eq!(choisi(&app).as_deref(), Some("d"));
    app.store.focus = Some("m".into());
    assert_ne!(choisi(&app).as_deref(), Some("d"), "caché par le focus");
    app.store.focus = None;

    let b = app.store.project.active_board_id.clone();
    app.store.update_annotation(&b, "m", |a| {
        if let Annotation::Membrane { ref mut mode, .. } = a {
            *mode = glucose_core::types::MembraneMode::Minimized;
        }
    });
    regarder(&mut app, "r", (650.0, 430.0), 1.0);
    assert_eq!(choisi(&app).as_deref(), Some("m"), "la minimisée");
}

/// **Une petite membrane dans une grande, vues en entier toutes les deux** : c'est la grande qu'on regarde.
#[test]
fn ancre_602_la_plus_grande_vue_en_entier() {
    let mut app = app();
    let dedans =
        r#"{"id":"m2","titre":"Dedans","x":1600,"y":500,"largeur":1000,"hauteur":1000,"dans":"m"}"#;
    poser(&mut app, "glucose_poser_membrane", dedans);
    regarder(&mut app, "m", (300.0, 250.0), 0.2);
    let vue = app.store.viewport();
    let (x, y) = (f64::from(ECRAN.0) / 2.0, f64::from(ECRAN.1) / 2.0);
    let (x, y) = vue.vers_le_monde((x, y));
    let centre = glucose_core::geometry::Point::new(x, y);
    assert!(boite(&app, "m2").contains_point(centre), "sous le centre");
    let choisi = app.choisir_l_ancre(vue, None).map(|a| a.id);
    assert_eq!(choisi.as_deref(), Some("m"));
}

/// **« Revenir » reste offert** : la main se promène, choisit un nœud, une IA écrit, il est toujours là. La main écrit, le
/// message part, et « Défaire le rangement » prend la suite, au clic droit et dans la palette.
#[test]
fn revenir_602_il_reste_tant_que_la_main_n_ecrit_pas() {
    let mut app = app();
    let avant = boite(&app, "r");
    assert!(!app.s_applique(Commande::DefaireLeRangement));
    ranger(&mut app);
    app.consigner();
    let offert = |app: &GlucoseApp| {
        app.ui
            .current_toast
            .as_ref()
            .is_some_and(|t| t.bouton.is_some())
    };
    (app.ui.current_toast.as_ref().expect("dit")).montrer();
    app.mouse_pos = (30.0, 500.0);
    app.handle_mouse_down(winit::event::MouseButton::Left, ECRAN.0, ECRAN.1);
    app.handle_mouse_up(winit::event::MouseButton::Left);
    assert_eq!(
        app.ui.un_geste(None, &app.store, &app.renderer.typography),
        None
    );
    let ecrit = r#"{"id":"r3","texte":"Plus loin.","x":60000,"y":0}"#;
    poser(&mut app, "glucose_poser_texte", ecrit);
    app.consigner();
    assert!(offert(&app), "rien que la main ait écrit");

    let b = app.store.project.active_board_id.clone();
    let note = Annotation::text("n", 70_000.0, 0.0, "Une note.");
    app.store.add_annotation(&b, note);
    app.consigner();
    assert!(!offert(&app), "la main a écrit");
    assert!(app.s_applique(Commande::DefaireLeRangement));
    assert!(app.executer(Commande::DefaireLeRangement));
    assert_eq!(boite(&app, "r").left, avant.left);
    assert!(app.store.project.annotation(&b, "n").is_some());
    assert!(!app.s_applique(Commande::DefaireLeRangement), "une fois");
}

/// **Un rangement sans aucun fil** n'écrit rien sur son geste : ce geste s'écrit quand même avant le message, qui reste offert.
#[test]
fn revenir_602_un_rangement_sans_fil_le_garde() {
    let mut app = app();
    let b = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&b, &["f"]);
    let loin = r#"{"id":"loin","texte":"Loin de tout.","x":60000,"y":0}"#;
    poser(&mut app, "glucose_poser_texte", loin);
    app.consigner();
    ranger(&mut app);
    assert!(boite(&app, "loin").left < 60_000.0, "il s'est rapproché");
    app.consigner();
    let toast = app.ui.current_toast.as_ref().expect("dit");
    assert!(toast.bouton.is_some(), "{}", toast.message);
    assert!(!toast.message.contains("fil"), "{}", toast.message);
}

/// **Un nœud choisi depuis ne prend pas la place du rangement** : « Revenir » défait le rangement, pas le choix.
#[test]
fn revenir_602_un_choix_ne_le_detourne_pas() {
    let mut app = app();
    let avant = app.store.project.boards.clone();
    ranger(&mut app);
    for id in ["q", "r"] {
        app.store.select_annotation(id.into(), false);
        app.store.noter_les_choix(false);
    }
    assert!(
        app.store.peut_passer_par_les_choix(true),
        "`Ctrl+Z` rendrait le choix"
    );
    appuyer_sur_revenir(&mut app, ECRAN);
    assert_eq!(
        boite(&app, "r").left,
        avant[0]
            .annotations
            .iter()
            .find(|a| a.id() == "r")
            .expect("r")
            .bounds()
            .left
    );
}

/// **Défait par `Ctrl+Z`, il n'y a plus rien dont revenir** : le geste suivant prend son rang dans la pile, et « Revenir »
/// l'aurait défait à sa place.
#[test]
fn revenir_602_un_ctrl_z_l_oublie() {
    let mut app = app();
    ranger(&mut app);
    app.executer(Commande::Annuler);
    assert!(!app.s_applique(Commande::DefaireLeRangement));
    let b = app.store.project.active_board_id.clone();
    let note = Annotation::text("n", 70_000.0, 0.0, "Une note.");
    app.store.add_annotation(&b, note);
    app.executer(Commande::DefaireLeRangement);
    assert!(
        app.store.project.annotation(&b, "n").is_some(),
        "sa note reste"
    );
}

/// Un geste fait depuis se défait d'abord, et le rangement s'offre encore.
#[test]
fn revenir_602_un_ctrl_z_d_un_autre_geste_le_garde() {
    let mut app = app();
    ranger(&mut app);
    let b = app.store.project.active_board_id.clone();
    let note = Annotation::text("n", 70_000.0, 0.0, "Une note.");
    app.store.add_annotation(&b, note);
    app.executer(Commande::Annuler);
    assert!(app.s_applique(Commande::DefaireLeRangement));
}

/// **Sur un autre tableau, ni bouton ni entrée** : ils déferaient ce qu'on ne voit pas. Un autre document oublie tout.
#[test]
fn revenir_602_ailleurs_il_ne_s_offre_pas() {
    let mut app = app();
    ranger(&mut app);
    let ici = app.store.project.active_board_id.clone();
    app.ui.quitter_le_rangement(&ici);
    assert!(app.ui.current_toast.is_some());
    app.ui.quitter_le_rangement("ailleurs");
    assert!(app.ui.current_toast.is_none());
    app.store.project.active_board_id = "ailleurs".into();
    assert!(!app.s_applique(Commande::DefaireLeRangement));
    app.store.project.active_board_id = ici;
    assert!(app.s_applique(Commande::DefaireLeRangement));
    app.oublier_ce_qui_attendait();
    assert!(!app.s_applique(Commande::DefaireLeRangement));
}

/// **Le message dit ce qui a été rangé** : tout le tableau, la membrane par son nom, ou combien.
#[test]
fn ranger_602_le_message_dit_l_etendue() {
    let dit = |membranes: &[&str], titre: Option<&str>| {
        let mut app = app();
        let b = app.store.project.active_board_id.clone();
        app.store.update_annotation(&b, "m", |a| {
            if let Annotation::Membrane { ref mut text, .. } = a {
                *text = titre.map(str::to_string);
            }
        });
        app.store.clear_selection();
        app.mettre_en_ordre(membranes.iter().map(|m| m.to_string()).collect());
        super::super::ordre::tests::attendre(&mut app);
        app.ui.toast_message().expect("dit").to_string()
    };
    let debut = |d: String| d.split(" : ").next().unwrap_or_default().to_string();
    assert_eq!(debut(dit(&[], None)), "Tout le tableau est rangé");
    assert_eq!(
        debut(dit(&["m"], Some("Questions"))),
        "« Questions » est rangée"
    );
    assert_eq!(debut(dit(&["m"], None)), "La membrane est rangée");
    let long = "Un titre qui n'en finit pas de dire tout ce que sa membrane porte";
    assert_eq!(
        debut(dit(&["m"], Some(long))),
        "« Un titre qui n'en finit pas de d… » est rangée"
    );
}
