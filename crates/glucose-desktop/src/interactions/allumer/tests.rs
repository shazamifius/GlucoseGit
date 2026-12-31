//! Un mot allumé, joué sur le vrai `GlucoseApp` : la palette, l'image, la main (fiche 714).

use crate::app::GlucoseApp;
use crate::commandes::Commande;
use crate::ui::question::Reponse;
use glucose_core::lentille::PALI;
use glucose_core::types::{Annotation, Viewport};
use winit::dpi::PhysicalPosition;
use winit::event::MouseButton;
use winit::keyboard::{Key, NamedKey};

const ECRAN: (u32, u32) = (1_440, 900);

/// Deux textes qui parlent de ranger, l'un sous les yeux et l'autre loin à droite ; un troisième, non ; un
/// quatrième dans un autre onglet. La vue à l'échelle 1.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
        b.folders.clear();
    }
    let un = app.store.project.active_board_id.clone();
    let deux = app.store.add_board("Autre");
    app.store.set_active_board_id(un.clone());
    for (tableau, id, x, texte) in [
        (&un, "ici", 500.0, "Il faut ranger."),
        (&un, "rien", 900.0, "La mer."),
        (&un, "loin", 9_000.0, "RANGER encore"),
        (&deux, "ailleurs", 0.0, "ranger aussi"),
    ] {
        let texte = Annotation::text(id, x, 400.0, texte);
        app.store.add_annotation(tableau, texte);
    }
    app.store.clear_selection();
    let vue = Viewport {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };
    app.store.set_viewport(&un, vue);
    app.ui.current_toast = None;
    app
}

fn chercher(app: &mut GlucoseApp, mot: &str) {
    app.executer(Commande::Chercher);
    if let Some((q, _)) = &mut app.ui.question {
        q.champ.as_mut().expect("un champ").texte = mot.to_string();
    }
    app.suivre_la_palette();
}

fn presence(app: &GlucoseApp, id: &str) -> f32 {
    let board = app.store.active_board().expect("un tableau");
    let a = board.annotations.iter().find(|a| a.id() == id);
    app.store.presence(a.expect("un nœud").regard())
}

fn cliquer(app: &mut GlucoseApp, (x, y): (f32, f32)) {
    app.handle_cursor_moved(PhysicalPosition::new(f64::from(x), f64::from(y)));
    app.handle_mouse_down(MouseButton::Left, ECRAN.0 as f32, ECRAN.1 as f32);
    app.handle_mouse_up(MouseButton::Left);
}

/// **La dernière rangée allume tout ce qui porte le mot** : la palette se ferme, les siens restent, les autres
/// pâlissent, et le document n'en sait rien. `F3` va ensuite au premier.
#[test]
fn allume_714_la_palette_allume_le_mot() {
    let mut app = app();
    let (version, pas) = (app.store.version, app.store.undo_depth());
    chercher(&mut app, "ranger");
    let (q, _) = app.ui.question.as_ref().expect("la palette");
    let sienne = q.choix.iter().find(|(l, _)| l.starts_with("Allumer les 3"));
    let sienne = sienne.expect("sous les résultats").1;
    app.repondre_a_la_question(Some(sienne));
    assert!(app.ui.question.is_none(), "la palette se ferme");
    let vus = ["ici", "rien", "loin"].map(|id| presence(&app, id));
    assert_eq!(vus, [1.0, PALI, 1.0]);
    assert_eq!((app.store.version, app.store.undo_depth()), (version, pas));
    app.executer(Commande::ResultatSuivant);
    assert_eq!(
        app.store.selected_annotation_ids,
        ["ici"],
        "F3 : le premier"
    );
    assert!(app.store.est_allume("loin"), "et tout reste allumé");
}

/// **`Maj+Entrée` aussi** ; un seul résultat n'a rien à allumer, et la touche reste à la question.
#[test]
fn allume_714_maj_entree() {
    let mut app = app();
    chercher(&mut app, "mer");
    assert!(!app.touche_de_la_palette(&Key::Named(NamedKey::Enter), true));
    let (q, _) = app.ui.question.as_ref().expect("la palette");
    assert!(q.choix.iter().all(|(l, _)| !l.starts_with("Allumer")));
    app.ui.question = None;
    chercher(&mut app, "ranger");
    assert!(!app.touche_de_la_palette(&Key::Named(NamedKey::Enter), false));
    assert!(app.touche_de_la_palette(&Key::Named(NamedKey::Enter), true));
    assert!(app.store.est_allume("ici") && app.ui.question.is_none());
}

/// **Ce qui ne répond qu'à peu près ne s'allume pas**, et la rangée ne le compte pas.
#[test]
fn allume_714_a_la_lettre_seulement() {
    let mut app = app();
    let un = app.store.project.active_board_id.clone();
    let faute = Annotation::text("faute", 700.0, 700.0, "Il faut rangre.");
    app.store.add_annotation(&un, faute);
    chercher(&mut app, "ranger");
    let (q, _) = app.ui.question.as_ref().expect("la palette");
    assert!(
        q.texte.starts_with("4 résultats"),
        "le témoin : {}",
        q.texte
    );
    let derniere = &q.choix.last().expect("des rangées").0;
    assert!(derniere.starts_with("Allumer les 3"), "{derniere}");
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert!(!app.store.est_allume("faute"));
}

/// **Le mot suit ce qu'on écrit** : un texte s'allume à l'image d'après s'il le porte, et s'éteint s'il ne le
/// porte plus. Un autre document éteint tout.
#[test]
fn allume_714_le_mot_suit_le_document() {
    let mut app = app();
    let un = app.store.project.active_board_id.clone();
    app.allumer_le_mot("ranger");
    let neuf = Annotation::text("neuf", 500.0, 700.0, "À ranger demain");
    app.store.add_annotation(&un, neuf);
    app.store.remove_annotations(&un, &["loin"]);
    app.suivre_l_allumage();
    assert!(app.store.est_allume("neuf"));
    assert_eq!(app.store.allumes().map(|a| a.nombre()), Some(3));
    app.store.identite = "un autre document".into();
    app.suivre_l_allumage();
    assert!(app.ui.allumage.is_none() && app.store.allumes().is_none());
}

/// **`Échap` éteint, et ce qui est choisi reste** ; une seconde fois, il le lâche.
#[test]
fn allume_714_echap_eteint_sans_lacher_le_choix() {
    let mut app = app();
    app.allumer_le_mot("ranger");
    app.store.select_annotation("ici".to_string(), false);
    app.escape_gesture();
    assert_eq!(presence(&app, "rien"), 1.0);
    assert_eq!(app.store.selected_annotation_ids, ["ici"]);
    app.escape_gesture();
    assert!(app.store.selected_annotation_ids.is_empty());
}

/// **L'image pose un rond à droite, et la main le trouve** : il vole vers le texte loin. La phrase éteint. Un
/// clic ailleurs traverse.
#[test]
fn allume_714_le_rond_mene_et_la_phrase_eteint() {
    let mut app = app();
    app.allumer_le_mot("ranger");
    app.une_image_sans_fenetre(ECRAN);
    let ronds = app.ui.allumage.as_ref().expect("allumé").ronds().to_vec();
    assert_eq!(
        ronds.len(),
        1,
        "« ici » se voit, « ailleurs » n'a pas de direction : {ronds:?}"
    );
    assert_eq!((ronds[0].nombre, ronds[0].vers.as_str()), (1, "loin"));
    assert!(ronds[0].centre.0 > 1_300.0, "à droite : {ronds:?}");
    cliquer(&mut app, ronds[0].centre);
    assert!(app.vol.en_cours(), "il vole");
    assert!(app.store.est_allume("loin"), "sans éteindre");

    let haut = app.ui.header_height() + 20.0;
    cliquer(&mut app, (720.0, haut));
    assert!(app.ui.allumage.is_none(), "la phrase éteint");
    assert_eq!(presence(&app, "rien"), 1.0);
}

/// **Éteint, l'image revient au pixel près**, lueurs et minicarte comprises ; allumé, elle avait changé là où
/// est le texte trouvé, et là où est l'autre.
#[test]
fn allume_714_eteint_l_image_revient() {
    let mut app = app();
    let image = |app: &mut GlucoseApp| {
        app.une_image_sans_fenetre(ECRAN);
        app.pixmap.as_ref().expect("une image").clone()
    };
    image(&mut app);
    let avant = image(&mut app);
    app.allumer_le_mot("ranger");
    let allume = image(&mut app);
    let change = |x: std::ops::Range<u32>, y: std::ops::Range<u32>| {
        (y.flat_map(|y| x.clone().map(move |x| (x, y))))
            .filter(|&(x, y)| avant.pixel(x, y) != allume.pixel(x, y))
            .count()
    };
    assert!(change(460..495, 380..460) > 100, "la lueur du texte trouvé");
    assert!(change(900..1_100, 400..440) > 100, "l'autre texte pâlit");
    app.eteindre_le_mot();
    let apres = image(&mut app);
    assert!(avant.data() == apres.data(), "l'image d'avant");
}

/// **Un texte nu luit aussi quand il porte le mot** : sans papier, il n'a pas de lueur d'ordinaire.
#[test]
fn allume_714_un_texte_nu_s_allume() {
    let mut app = app();
    app.renderer.theme.texte_nu = true;
    let a_cote = |app: &mut GlucoseApp| {
        app.une_image_sans_fenetre(ECRAN);
        app.une_image_sans_fenetre(ECRAN);
        let image = app.pixmap.as_ref().expect("une image");
        image.pixel(485, 420).expect("à côté du texte trouvé")
    };
    let eteint = a_cote(&mut app);
    app.allumer_le_mot("ranger");
    let allume = a_cote(&mut app);
    assert!(
        allume.red() > eteint.red() + 20,
        "{eteint:?}, puis {allume:?}"
    );
}
