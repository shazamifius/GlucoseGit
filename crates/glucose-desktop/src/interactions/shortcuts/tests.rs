//! Les gestes de la vague 1.B joués au clavier, sur le **vrai** `GlucoseApp` : verrouiller,
//! empiler, pousser d'un cran.
//!
//! Le noyau les tient déjà sans écran (`lock_suite`, `store::order::tests`). Ce qui se vérifie
//! ici est l'autre moitié : que la touche arrive, qu'elle vise le board actif, et qu'aucune
//! ne se fait voler par une famille de raccourcis voisine — `L` par un outil, `Ctrl+[` par
//! l'édition.

use super::touches::chiffre_de_la_touche;
use super::*;
use glucose_core::types::{Annotation, ArrowPredicate, BoardImage};
use winit::event::{ElementState, MouseButton};
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey, SmolStr};

/// Un board de `n` images superposées à l'origine, toutes sélectionnées.
fn app_with(n: usize) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.images.clear();
        b.annotations.clear();
    }
    for k in 0..n {
        app.store.add_image(
            &board,
            BoardImage::new(format!("i{k}"), 0.0, 0.0, 100.0, 100.0),
        );
    }
    app.store
        .set_selected_image_ids((0..n).map(|k| format!("i{k}")).collect());
    app.store.journal.clear();
    app
}

fn touche(app: &mut GlucoseApp, c: &str, mods: ModifiersState) {
    app.modifiers = mods;
    app.handle_shortcut_input(&Key::Character(SmolStr::new(c)), ElementState::Pressed);
}

fn fleche(app: &mut GlucoseApp, key: NamedKey, mods: ModifiersState) {
    app.modifiers = mods;
    app.handle_shortcut_input(&Key::Named(key), ElementState::Pressed);
}

fn image(app: &GlucoseApp, id: &str) -> BoardImage {
    app.store
        .active_board()
        .and_then(|b| b.images.iter().find(|i| i.id == id).cloned())
        .expect("l'image existe")
}

fn ordre(app: &GlucoseApp) -> Vec<String> {
    app.store
        .active_board()
        .map(|b| b.images.iter().map(|i| i.id.clone()).collect())
        .unwrap_or_default()
}

#[test]
fn test_l_verrouille_et_deverrouille_la_selection() {
    let mut app = app_with(2);
    app.ui.current_toast = None;
    touche(&mut app, "l", ModifiersState::empty());
    assert!(image(&app, "i0").locked && image(&app, "i1").locked);
    assert_eq!(app.ui.toast_message(), None, "le cadre le dit");

    touche(&mut app, "l", ModifiersState::empty());
    assert!(!image(&app, "i0").locked);
    assert_eq!(app.ui.toast_message(), None);
}

/// `L` est une lettre nue : tenue par un modificateur, elle ne doit pas verrouiller.
#[test]
fn test_ctrl_l_ne_verrouille_rien() {
    let mut app = app_with(1);
    touche(&mut app, "l", ModifiersState::CONTROL);
    assert!(!image(&app, "i0").locked);
}

#[test]
fn test_ctrl_crochets_portent_la_selection_au_premier_et_au_dernier_plan() {
    let mut app = app_with(3);
    app.store.set_selected_image_ids(vec!["i0".into()]);

    touche(&mut app, "]", ModifiersState::CONTROL);
    assert_eq!(ordre(&app), ["i1", "i2", "i0"]);

    touche(&mut app, "[", ModifiersState::CONTROL);
    assert_eq!(ordre(&app), ["i0", "i1", "i2"]);
}

/// Sans `Ctrl`, les crochets ne sont pas un geste : ils ne doivent pas non plus tomber dans
/// le sélecteur d'outils et changer l'outil actif en silence.
#[test]
fn test_les_crochets_nus_ne_font_rien() {
    let mut app = app_with(3);
    app.store.set_selected_image_ids(vec!["i0".into()]);
    let outil = app.ui.active_tool;

    touche(&mut app, "]", ModifiersState::empty());
    assert_eq!(ordre(&app), ["i0", "i1", "i2"]);
    assert_eq!(app.ui.active_tool, outil);
}

#[test]
fn test_les_fleches_poussent_la_selection_dun_cran() {
    let mut app = app_with(1);
    fleche(&mut app, NamedKey::ArrowRight, ModifiersState::empty());
    assert_eq!((image(&app, "i0").x, image(&app, "i0").y), (1.0, 0.0));

    fleche(&mut app, NamedKey::ArrowDown, ModifiersState::empty());
    assert_eq!((image(&app, "i0").x, image(&app, "i0").y), (1.0, 1.0));

    fleche(&mut app, NamedKey::ArrowLeft, ModifiersState::empty());
    fleche(&mut app, NamedKey::ArrowUp, ModifiersState::empty());
    assert_eq!(
        (image(&app, "i0").x, image(&app, "i0").y),
        (0.0, 0.0),
        "les quatre directions se compensent"
    );
}

#[test]
fn test_maj_fleche_pousse_de_dix_crans() {
    let mut app = app_with(1);
    fleche(&mut app, NamedKey::ArrowRight, ModifiersState::SHIFT);
    assert_eq!(image(&app, "i0").x, NUDGE_DECADE);
}

/// Ce que le verrou promet, par le chemin du clavier : une image fermée ne bouge plus, même
/// si on insiste.
#[test]
fn test_une_image_verrouillee_ignore_les_fleches() {
    let mut app = app_with(1);
    touche(&mut app, "l", ModifiersState::empty());
    fleche(&mut app, NamedKey::ArrowRight, ModifiersState::empty());
    fleche(&mut app, NamedKey::ArrowRight, ModifiersState::SHIFT);
    assert_eq!(image(&app, "i0").x, 0.0);
}

// ── Le menu contextuel, par le chemin de la souris ────────────────────────────

use crate::ui::context_menu::MenuAction;
use winit::dpi::PhysicalPosition;

fn clic_droit(app: &mut GlucoseApp, de: (f64, f64), a: (f64, f64)) {
    app.handle_cursor_moved(PhysicalPosition::new(de.0, de.1));
    app.handle_mouse_down(MouseButton::Right, 1440.0, 900.0);
    if a != de {
        app.handle_cursor_moved(PhysicalPosition::new(a.0, a.1));
    }
    app.handle_mouse_up(MouseButton::Right);
}

/// Le geste se décide au relâchement : sur place, c'est un menu ; en glissant, c'était un pan.
#[test]
fn test_un_clic_droit_sur_place_ouvre_le_menu_et_un_glisser_non() {
    let mut app = app_with(1);
    clic_droit(&mut app, (400.0, 300.0), (400.0, 300.0));
    assert_eq!(app.ui.context_menu_at, Some((400.0, 300.0)));

    app.ui.context_menu_at = None;
    clic_droit(&mut app, (400.0, 300.0), (600.0, 380.0));
    assert_eq!(
        app.ui.context_menu_at, None,
        "un clic droit qui déplace la vue n'ouvre rien"
    );
}

#[test]
fn test_echap_referme_le_menu() {
    let mut app = app_with(1);
    clic_droit(&mut app, (400.0, 300.0), (400.0, 300.0));
    app.modifiers = ModifiersState::empty();
    app.handle_shortcut_input(&Key::Named(NamedKey::Escape), ElementState::Pressed);
    assert_eq!(app.ui.context_menu_at, None);
}

/// Un clic gauche referme le menu — sur une entrée comme à côté.
#[test]
fn test_un_clic_gauche_referme_le_menu() {
    let mut app = app_with(1);
    clic_droit(&mut app, (400.0, 300.0), (400.0, 300.0));
    app.handle_cursor_moved(PhysicalPosition::new(900.0, 700.0));
    app.handle_mouse_down(MouseButton::Left, 1440.0, 900.0);
    app.handle_mouse_up(MouseButton::Left);
    assert_eq!(app.ui.context_menu_at, None);
}

/// L'entrée « Au premier plan » du menu fait la même chose que `Ctrl+]`.
#[test]
fn test_une_entree_du_menu_agit_vraiment() {
    let mut app = app_with(3);
    app.store.set_selected_image_ids(vec!["i0".into()]);
    clic_droit(&mut app, (400.0, 300.0), (400.0, 300.0));

    let menu = crate::ui::context_menu::layout_context_menu(
        &app.store,
        (&app.renderer.typography, &app.ui),
        (app.ui.context_menu_at.expect("un menu ouvert"), None),
        (1440.0, 900.0),
        app.ui.scale_factor,
        false,
    )
    .expect("un menu");
    let cible = menu
        .rows
        .iter()
        .find_map(|r| match r {
            crate::ui::context_menu::MenuRow::Item {
                action: MenuAction::ToFront,
                rect,
                ..
            } => Some(*rect),
            _ => None,
        })
        .expect("l'entrée « Au premier plan »");

    let centre = (
        (cible.0 + cible.2 / 2.0) as f64,
        (cible.1 + cible.3 / 2.0) as f64,
    );
    app.handle_cursor_moved(PhysicalPosition::new(centre.0, centre.1));
    app.handle_mouse_down(MouseButton::Left, 1440.0, 900.0);
    app.handle_mouse_up(MouseButton::Left);

    assert_eq!(ordre(&app), ["i1", "i2", "i0"]);
    assert_eq!(app.ui.context_menu_at, None, "et le menu se referme");
}

// ── PRED-1 : les chiffres posent un prédicat sémantique ───────────────────

/// Un tableau d'une flèche et d'une carte, la flèche sélectionnée.
fn app_avec_fleche() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.images.clear();
        b.annotations.clear();
    }
    app.store
        .add_annotation(&board, Annotation::arrow("a", 0.0, 0.0, 200.0, 0.0));
    app.store
        .add_annotation(&board, Annotation::text("t", 300.0, 0.0, "une carte"));
    app.store.set_selected_annotation_ids(vec!["a".into()]);
    app.store.journal.clear();
    app
}

fn tape(app: &mut GlucoseApp, key: &str) {
    app.handle_shortcut_input(&Key::Character(SmolStr::new(key)), ElementState::Pressed);
}

fn predicat(app: &GlucoseApp, id: &str) -> Option<ArrowPredicate> {
    app.store
        .active_board()?
        .annotations
        .iter()
        .find(|a| a.id() == id)
        .and_then(|a| match a {
            Annotation::Arrow { predicate, .. } => *predicate,
            _ => None,
        })
}

/// Les six chiffres posent les six prédicats, dans l'ordre du modèle.
#[test]
fn test_pred_1_each_digit_sets_its_predicate() {
    let mut app = app_avec_fleche();
    for (rang, attendu) in ArrowPredicate::ALL.iter().enumerate() {
        tape(&mut app, &(rang + 1).to_string());
        assert_eq!(
            predicat(&app, "a"),
            Some(*attendu),
            "la touche {} devrait poser {}",
            rang + 1,
            attendu.as_str()
        );
    }
}

/// `0` retire le prédicat : la relation redevient un simple lien.
#[test]
fn test_pred_1_zero_clears_the_predicate() {
    let mut app = app_avec_fleche();
    tape(&mut app, "3");
    assert!(predicat(&app, "a").is_some());
    tape(&mut app, "0");
    assert_eq!(predicat(&app, "a"), None);
}

/// Le geste porte sur **toute** la sélection : c'est ce qui permet d'annoter un graphe.
#[test]
fn test_pred_1_the_whole_selection_is_qualified_at_once() {
    let mut app = app_avec_fleche();
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::arrow("b", 0.0, 90.0, 200.0, 90.0));
    app.store
        .set_selected_annotation_ids(vec!["a".into(), "b".into()]);

    tape(&mut app, "2");
    assert_eq!(predicat(&app, "a"), Some(ArrowPredicate::Contredit));
    assert_eq!(predicat(&app, "b"), Some(ArrowPredicate::Contredit));
}

/// Une sélection mêlée sert à ce qu'elle peut servir : les flèches sont qualifiées, et ce
/// qui n'en est pas est laissé intact.
#[test]
fn test_pred_1_a_mixed_selection_qualifies_only_its_arrows() {
    let mut app = app_avec_fleche();
    app.store
        .set_selected_annotation_ids(vec!["a".into(), "t".into()]);
    let carte_avant = app
        .store
        .active_board()
        .and_then(|b| b.annotations.iter().find(|a| a.id() == "t").cloned());
    tape(&mut app, "4");

    assert_eq!(predicat(&app, "a"), Some(ArrowPredicate::Inspire));
    let carte_apres = app
        .store
        .active_board()
        .and_then(|b| b.annotations.iter().find(|a| a.id() == "t").cloned());
    assert_eq!(carte_avant, carte_apres, "la carte n'a pas été touchée");
}

/// Sans flèche dans la sélection, le prédicat **rend la main** — il n'avale pas la touche.
///
/// Un raccourci qui avale une touche pour ne rien faire est pire qu'un raccourci absent : il
/// empêche la suivante de servir, et il le fait en silence.
///
/// Ce que ce test protégeait a fini par servir : les signets de vue ont pris les chiffres
/// libres sans qu'une ligne du prédicat ne change. Il vérifie donc désormais les deux
/// moitiés — le prédicat n'écrit rien, et **quelqu'un d'autre a pu répondre**.
#[test]
fn test_pred_1_a_digit_without_an_arrow_is_not_swallowed() {
    let mut app = app_avec_fleche();
    app.store.set_selected_annotation_ids(vec!["t".into()]);
    let version = app.store.version;
    tape(&mut app, "5");
    assert_eq!(app.store.version, version, "le predicat n'a rien écrit");
    assert!(
        app.ui
            .toast_message()
            .is_some_and(|m| m.contains("Signet 5")),
        "la touche est restée disponible pour la suite : {:?}",
        app.ui.toast_message()
    );
}

/// Tout le geste tient dans une entrée d'annulation, même sur plusieurs flèches.
#[test]
fn test_pred_1_qualifying_a_selection_undoes_in_one_step() {
    let mut app = app_avec_fleche();
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::arrow("b", 0.0, 90.0, 200.0, 90.0));
    app.store
        .set_selected_annotation_ids(vec!["a".into(), "b".into()]);
    app.store.journal.clear();

    tape(&mut app, "6");
    app.store.undo();
    assert_eq!(predicat(&app, "a"), None);
    assert_eq!(predicat(&app, "b"), None);
}

/// `Ctrl`+un chiffre n'est pas un prédicat : les modificateurs restent libres.
#[test]
fn test_pred_1_a_modified_digit_is_left_alone() {
    let mut app = app_avec_fleche();
    app.modifiers = ModifiersState::CONTROL;
    tape(&mut app, "1");
    assert_eq!(predicat(&app, "a"), None);
}

// ── KEY-2 : une touche maintenue ne crée pas cinquante objets ───────────────

fn lettre(c: &str) -> Key {
    Key::Character(SmolStr::new(c))
}

/// **La répétition de cette touche passe-t-elle**, avec ces modificateurs ? La règle même que
/// `handle_keyboard_shortcut` appelle (KEY-2) — lue dans la table des commandes (P4, fiche 72),
/// et non plus dans une liste de touches à part.
fn se_repete(key: Key, mods: ModifiersState) -> bool {
    let mut app = GlucoseApp::new();
    app.modifiers = mods;
    app.la_repetition_passe(&key)
}

/// **Les actions qui créent quelque chose ne se répètent pas.**
///
/// Mesuré avant ce filtre : maintenir `Ctrl+V` collait cinquante images par seconde, chacune
/// écrivant un PNG sur le disque. Trois cent cinquante-huit images pour un seul geste, six
/// cent cinquante mégaoctets décodés, une frame à 1,7 seconde — et le symptôme observé était
/// « l'application lague à l'import », à mille lieues de la cause.
#[test]
fn test_les_actions_ponctuelles_ne_se_repetent_pas() {
    for touche in ["v", "V", "s", "S", "o", "O", "i", "I", "d", "D", "a", "A"] {
        assert!(
            !se_repete(lettre(touche), ModifiersState::CONTROL),
            "« Ctrl+{touche} » a un effet ponctuel : sa répétition automatique ne doit pas passer"
        );
        assert!(
            !se_repete(lettre(touche), ModifiersState::empty()),
            "« {touche} »"
        );
    }
    assert!(!se_repete(
        Key::Named(NamedKey::Delete),
        ModifiersState::empty()
    ));
    assert!(!se_repete(
        Key::Named(NamedKey::Space),
        ModifiersState::empty()
    ));
}

/// Les flèches, elles, doivent se répéter : chaque répétition avance d'un pas de plus, et
/// c'est le geste même du déplacement fin au clavier — avec `Maj` aussi, dix pas à la fois.
#[test]
fn test_les_fleches_se_repetent() {
    for touche in [
        NamedKey::ArrowLeft,
        NamedKey::ArrowRight,
        NamedKey::ArrowUp,
        NamedKey::ArrowDown,
    ] {
        assert!(se_repete(Key::Named(touche), ModifiersState::empty()));
        assert!(se_repete(Key::Named(touche), ModifiersState::SHIFT));
    }
}

/// L'annulation et le rétablissement se répètent : remonter dix crans d'un coup est une
/// intention courante, et rien n'est créé.
#[test]
fn test_annuler_et_retablir_se_repetent() {
    for touche in ["z", "Z", "y", "Y"] {
        assert!(
            se_repete(lettre(touche), ModifiersState::CONTROL),
            "Ctrl+{touche}"
        );
    }
    assert!(se_repete(
        lettre("Z"),
        ModifiersState::CONTROL | ModifiersState::SHIFT
    ));
}

// ── Les signets de vue ──────────────────────────────────────────────────────

/// **Poser puis revenir.** Le geste entier, sans fenêtre : `Ctrl+3` retient le cadrage, on
/// s'en va, `3` déclenche le vol de retour vers exactement celui-là.
#[test]
fn un_signet_retient_la_vue_et_le_chiffre_y_ramene() {
    let mut app = GlucoseApp::new();
    let tableau = app.store.project.active_board_id.clone();
    let depart = glucose_core::types::Viewport {
        x: -820.0,
        y: 340.0,
        scale: 2.5,
    };
    app.store.set_viewport(&tableau, depart);

    touche(&mut app, "3", ModifiersState::CONTROL);
    assert_eq!(
        app.vue_du_signet('3'),
        Some(depart),
        "Ctrl+3 retient le cadrage courant (par son centre, SIGNET-2)"
    );

    // On s'en va ailleurs, puis on rappelle le signet.
    app.store.set_viewport(
        &tableau,
        glucose_core::types::Viewport {
            x: 9000.0,
            y: -9000.0,
            scale: 0.3,
        },
    );
    touche(&mut app, "3", ModifiersState::empty());
    assert!(app.vol.en_cours(), "le chiffre declenche un vol de retour");

    // Le vol y arrive : c'est la garantie de `vol`, on vérifie ici qu'il vise le bon endroit.
    let ecran = glucose_core::membrane_focus::ScreenSize {
        width: 1920.0,
        height: 1080.0,
    };
    for _ in 0..600 {
        let vue = app.store.viewport();
        match app.vol.avancer(vue, ecran, 1.0 / 60.0) {
            Some(suivante) => app.store.set_viewport(&tableau, suivante),
            None => break,
        }
    }
    assert_eq!(
        app.store.viewport(),
        depart,
        "on revient exactement au signet"
    );
}

/// **Un signet vide ne téléporte pas et ne se tait pas non plus** : rien ne se voit, donc il
/// faut le dire — et dire comment le poser.
#[test]
fn un_signet_vide_le_dit_au_lieu_de_ne_rien_faire() {
    let mut app = GlucoseApp::new();
    let avant = app.store.viewport();

    touche(&mut app, "7", ModifiersState::empty());
    assert!(!app.vol.en_cours(), "rien a rejoindre");
    assert_eq!(app.store.viewport(), avant, "et la vue n'a pas bouge");
    assert!(
        app.ui.toast_message().is_some_and(|m| m.contains('7')),
        "le message nomme le signet : {:?}",
        app.ui.toast_message()
    );
}

/// **Poser un signet ne modifie pas le document.** C'est un état de vue, comme le cadrage :
/// `Ctrl+Z` n'a rien à défaire, et le titre ne doit pas se marquer « modifié ».
#[test]
fn poser_un_signet_ne_salit_pas_le_document() {
    let mut app = GlucoseApp::new();
    let version = app.store.version;
    touche(&mut app, "1", ModifiersState::CONTROL);
    assert_eq!(app.store.version, version);
    assert!(!app.is_dirty(), "le document n'a pas change");
}

/// **La flèche l'emporte sur le signet, et seulement quand elle est là.** Les chiffres
/// qualifient les flèches sélectionnées (PRED-1) ; sans sélection, ils transportent. L'ordre
/// d'appel suffit à départager, et ce test le verrouille dans les deux sens.
#[test]
fn un_chiffre_qualifie_la_fleche_en_main_et_transporte_les_mains_vides() {
    let mut app = GlucoseApp::new();
    let tableau = app.store.project.active_board_id.clone();
    app.store
        .set_bookmark(&tableau, "2", glucose_core::types::Viewport::default());

    // Une flèche en main : le chiffre la qualifie, et aucun vol ne part.
    let fleche = glucose_core::types::Annotation::arrow("fl1", 0.0, 0.0, 100.0, 100.0);
    app.store.add_annotation(&tableau, fleche);
    app.store
        .set_selected_annotation_ids(vec!["fl1".to_string()]);
    touche(&mut app, "2", ModifiersState::empty());
    assert!(!app.vol.en_cours(), "la fleche a pris la touche");

    // Les mains vides : le même chiffre transporte.
    app.store.clear_selection();
    touche(&mut app, "2", ModifiersState::empty());
    assert!(
        app.vol.en_cours(),
        "sans selection, le chiffre est un signet"
    );
}

/// **Un clavier AZERTY doit déclencher les raccourcis numériques.** C'est le défaut qui a
/// rendu les signets de vue — et les prédicats de flèche avant eux — inatteignables pour
/// leur auteur : la touche marquée « 3 » y produit `"`, jamais `3`.
///
/// Le test porte sur la touche **physique**, parce que c'est la seule chose qu'un clavier
/// français, allemand ou russe ait en commun avec un clavier américain.
#[test]
fn les_chiffres_se_lisent_sur_la_touche_physique_pas_sur_la_disposition() {
    assert_eq!(
        chiffre_de_la_touche(PhysicalKey::Code(KeyCode::Digit3)),
        Some('3'),
        "la touche marquee 3 vaut 3, meme quand elle ecrit un guillemet"
    );
    assert_eq!(
        chiffre_de_la_touche(PhysicalKey::Code(KeyCode::Numpad7)),
        Some('7'),
        "le pave numerique repond pareil"
    );
    assert_eq!(chiffre_de_la_touche(PhysicalKey::Code(KeyCode::KeyA)), None);
    assert_eq!(
        chiffre_de_la_touche(PhysicalKey::Code(KeyCode::Quote)),
        None,
        "la touche qui PORTE le guillemet, elle, n'est pas un chiffre"
    );

    // Les dix chiffres, et chacun le sien : une permutation ratée se verrait ici.
    for (rang, code) in [
        KeyCode::Digit0,
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ]
    .into_iter()
    .enumerate()
    {
        let attendu = char::from_digit(rang as u32, 10);
        assert_eq!(chiffre_de_la_touche(PhysicalKey::Code(code)), attendu);
    }
}

// -- REVEIL-1 : le clic qui rend le premier plan ------------------------------

/// Rejoue ce que `window_event` fait d'un clic : la garde, puis le geste.
fn jouer_le_clic(app: &mut GlucoseApp, state: ElementState) {
    if !app.ce_clic_agit(state) {
        return;
    }
    match state {
        ElementState::Pressed => app.handle_mouse_down(MouseButton::Left, 1280.0, 720.0),
        ElementState::Released => app.handle_mouse_up(MouseButton::Left),
    }
}

/// **Le clic qui reveille Glucose n'agit pas sur le canevas.**
///
/// Ses mots, apres une session de travail reelle : « il faut dabord cliquer pour reveiller
/// glucose et ensuite pouvoir faire sa ». Ce clic-la tombait sur le canevas, et selon l'outil
/// actif il deselectionnait, deplacait ou tracait.
///
/// Le test porte sa preuve : la meme sequence sans le drapeau perd la selection.
#[test]
fn test_le_clic_qui_rend_le_premier_plan_n_agit_pas_sur_le_canevas() {
    let selection = || vec!["i0".to_string(), "i1".to_string(), "i2".to_string()];

    let mut reveil = app_with(3);
    reveil.store.selected_image_ids = (selection()).into();
    reveil.mouse_pos = (900.0, 600.0);
    reveil.clic_de_reveil = true;
    jouer_le_clic(&mut reveil, ElementState::Pressed);
    jouer_le_clic(&mut reveil, ElementState::Released);
    assert_eq!(
        reveil.store.selected_image_ids.len(),
        3,
        "le clic de reveil a touche la selection"
    );

    // **Sans le drapeau**, le meme clic sur le vide deselectionne : c'est ce qui arrivait.
    let mut ordinaire = app_with(3);
    ordinaire.store.selected_image_ids = (selection()).into();
    ordinaire.mouse_pos = (900.0, 600.0);
    jouer_le_clic(&mut ordinaire, ElementState::Pressed);
    jouer_le_clic(&mut ordinaire, ElementState::Released);
    assert!(
        ordinaire.store.selected_image_ids.is_empty(),
        "le test ne prouve rien : un clic ordinaire ne touchait deja pas la selection"
    );
}

/// **Le relachement part avec l'appui qu'il termine.**
///
/// Sans cela la seconde moitie d'un geste arrive sans la premiere, et c'est ce qui referme un
/// trace qui n'a jamais commence.
#[test]
fn test_le_relachement_du_clic_avale_est_avale_aussi() {
    let mut app = app_with(1);
    app.clic_de_reveil = true;
    assert!(!app.ce_clic_agit(ElementState::Pressed));
    assert!(!app.ce_clic_agit(ElementState::Released));
    assert!(
        app.ce_clic_agit(ElementState::Pressed),
        "le clic suivant, lui, agit"
    );
}

// ── TEXTE-UNDO-1 : annuler pendant qu'on ecrit ──────────────────────────────

use crate::interactions::text_edit::keys::Command;
use glucose_core::text::Selection;

/// Ce que `Ctrl+Z` veut dire quand une carte est en saisie, tel que la vraie chaine le lit.
///
/// **C'est la moitie qui manquait** : `handle_text_key` avale le clavier avant les raccourcis
/// globaux des qu'une carte est en saisie -- il le faut, sans quoi taper « n » creerait un
/// pense-bete -- et `Command::of` ne connaissait ni `z` ni `y`. La touche n'atteignait donc
/// rien du tout.
fn commande_de(c: &str, mods: ModifiersState) -> Option<(Command, bool)> {
    Command::of(&Key::Character(SmolStr::new(c)), &mods, None)
}

/// Tape ce texte caractere par caractere, comme le clavier le ferait.
fn ecrire(app: &mut GlucoseApp, texte: &str) {
    for c in texte.chars() {
        app.apply_text_command(Command::Insert(c.to_string()), false);
    }
}

/// Une carte ouverte en saisie, vide.
fn app_en_saisie() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    let carte = crate::interactions::tools::text_card(
        &app.renderer.typography,
        &app.renderer.math,
        "c1".to_string(),
        0.0,
        0.0,
        String::new(),
    );
    app.store.add_annotation(&board, carte);
    app.store.clear_selection();
    app.start_text_edit_at("c1".to_string(), String::new(), Selection::at(0));
    app
}

/// **Ctrl+Z pendant une saisie veut dire « annuler », et annule le dernier mot.**
#[test]
fn test_ctrl_z_pendant_une_saisie_annule_le_dernier_mot() {
    assert_eq!(
        commande_de("z", ModifiersState::CONTROL),
        Some((Command::Undo, false)),
        "Ctrl+Z ne voulait rien dire pendant une saisie"
    );

    let mut app = app_en_saisie();
    ecrire(&mut app, "Bonjour le monde");
    assert_eq!(
        app.editing_session.as_ref().map(|s| s.buffer.as_str()),
        Some("Bonjour le monde")
    );
    app.apply_text_command(Command::Undo, false);
    assert_eq!(
        app.editing_session.as_ref().map(|s| s.buffer.as_str()),
        Some("Bonjour le "),
        "un Ctrl+Z retire le dernier mot, pas la derniere lettre"
    );
}

/// **Ctrl+Maj+Z et Ctrl+Y retablissent**, et les deux disent la meme chose.
#[test]
fn test_ctrl_maj_z_et_ctrl_y_retablissent_ce_qui_vient_d_etre_annule() {
    let maj = ModifiersState::CONTROL | ModifiersState::SHIFT;
    assert_eq!(commande_de("z", maj), Some((Command::Redo, true)));
    assert_eq!(
        commande_de("y", ModifiersState::CONTROL),
        Some((Command::Redo, false))
    );

    let mut app = app_en_saisie();
    ecrire(&mut app, "Bonjour le monde");
    app.apply_text_command(Command::Undo, false);
    app.apply_text_command(Command::Redo, true);
    assert_eq!(
        app.editing_session.as_ref().map(|s| s.buffer.as_str()),
        Some("Bonjour le monde")
    );
}

/// **🐞 504 : ce qui n'a rien changé ne s'annule pas, et ne coûte pas le Rétablir** — couper quand le presse-papiers refuse, couper
/// sans rien de choisi, effacer au tout début du texte.
#[test]
fn bug_504_ce_qui_n_a_rien_change_garde_le_retablir() {
    let effacer = Command::Delete(
        glucose_core::text::Motion::Char,
        glucose_core::text::Direction::Backward,
    );
    for (commande, choix) in [
        (Command::Cut, Selection { anchor: 0, head: 7 }),
        (Command::Cut, Selection::at(0)),
        (effacer, Selection::at(0)),
    ] {
        let mut app = app_en_saisie();
        ecrire(&mut app, "Bonjour le monde");
        app.apply_text_command(Command::Undo, false);
        let profondeur = app.historique_du_texte.profondeur();
        app.editing_session.as_mut().expect("en saisie").selection = choix;
        crate::interactions::presse_papiers::tomber_en_panne(Some("écriture"), "occupé");
        app.apply_text_command(commande.clone(), false);
        assert_eq!(
            app.historique_du_texte.profondeur(),
            profondeur,
            "{commande:?}"
        );
        app.apply_text_command(Command::Redo, false);
        let texte = app.editing_session.as_ref().map(|s| s.buffer.as_str());
        assert_eq!(texte, Some("Bonjour le monde"), "{commande:?}");
    }
}

/// **Le passe d'une saisie ne se prolonge pas dans une autre.**
///
/// Sans cet oubli, annuler dans une carte y reposerait le texte d'une carte precedente : le
/// genre de defaut qu'on ne comprend qu'apres avoir perdu du travail.
#[test]
fn test_ouvrir_une_autre_carte_oublie_le_passe_de_la_precedente() {
    let mut app = app_en_saisie();
    ecrire(&mut app, "Bonjour le monde");
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::text("c2", 0.0, 300.0, "Autre"));
    assert!(app.historique_du_texte.profondeur() > 0, "aveugle");
    app.start_text_edit_at("c2".to_string(), "Autre".to_string(), Selection::at(5));
    assert_eq!(
        app.editing_session.as_ref().map(|s| s.ann_id.as_str()),
        Some("c2")
    );
    // Rien à défaire dans celle-ci : `Ctrl+Z` y remonterait au geste d'avant,
    // jamais au texte de la carte précédente.
    assert_eq!(
        app.historique_du_texte.profondeur(),
        0,
        "le passe de la carte precedente a deborde sur celle-ci"
    );
}

/// **Deplacer le curseur ne s'annule pas.**
///
/// Empiler les deplacements noierait les vraies modifications sous des dizaines d'entrees
/// vides : trois `Ctrl+Z` ne rendraient alors que le curseur, et le texte resterait entier.
#[test]
fn test_deplacer_le_curseur_ne_cree_pas_d_entree() {
    let mut app = app_en_saisie();
    ecrire(&mut app, "Bonjour");
    let avant = app.historique_du_texte.profondeur();
    for _ in 0..5 {
        app.apply_text_command(
            Command::Move(
                glucose_core::text::Motion::Char,
                glucose_core::text::Direction::Backward,
            ),
            false,
        );
    }
    assert_eq!(
        app.historique_du_texte.profondeur(),
        avant,
        "cinq deplacements ont empile cinq entrees vides"
    );
}

/// **Un cran est un dépôt** (MEMB-1) : pousser une image hors de sa membrane au clavier la
/// libère, et le `Ctrl+Z` de ce cran rend sa place et son appartenance ensemble.
#[test]
fn test_pousser_hors_d_une_membrane_la_libere() {
    let mut app = app_with(0);
    let board = app.store.project.active_board_id.clone();
    app.store.add_annotation(
        &board,
        Annotation::membrane("M", -50.0, -50.0, 100.0, 100.0),
    );
    app.store
        .add_image(&board, BoardImage::new("i0", 0.0, 0.0, 20.0, 20.0));
    app.store.set_selected_image_ids(vec!["i0".into()]);
    let membre = |app: &GlucoseApp| image(app, "i0").membrane_id;
    assert_eq!(membre(&app).as_deref(), Some("M"));

    let mut crans = 0;
    while membre(&app).is_some() && crans < 100 {
        fleche(&mut app, NamedKey::ArrowRight, ModifiersState::SHIFT);
        crans += 1;
    }
    assert!(image(&app, "i0").x > 50.0, "sortie par le bord droit");
    assert_eq!(membre(&app), None, "libérée au cran qui la sort");
    assert!(app.store.undo());
    assert_eq!(membre(&app).as_deref(), Some("M"), "un Ctrl+Z la rend");
}

// ── `F` et `Alt+F` : cadrer la sélection, ou tout (fiche 53 § 8 ; fiche 65) ───────────────

/// Deux images loin l'une de l'autre, la seconde seule choisie.
fn deux_images_loin() -> GlucoseApp {
    let mut app = app_with(1);
    let board = app.store.project.active_board_id.clone();
    app.store.add_image(
        &board,
        BoardImage::new("loin", 5000.0, 3000.0, 300.0, 200.0),
    );
    app.store.set_selected_image_ids(vec!["loin".into()]);
    app
}

/// Le cadrage que le vol vise, pour cette boîte du monde, dans la fenêtre de l'application.
fn cadrage(app: &GlucoseApp, boite: glucose_core::geometry::Rect) -> glucose_core::types::Viewport {
    let (w, h) = app.taille_de_la_fenetre();
    crate::interactions::vol::cadrage_du_contenu(
        boite,
        glucose_core::membrane_focus::ScreenSize {
            width: f64::from(w),
            height: f64::from(h),
        },
        f64::from(app.ui.header_height()),
    )
}

/// **`F` cadre ce qu'on a choisi** — la convention de Maya et d'Unity —, pas tout le tableau.
#[test]
fn test_f_cadre_la_selection() {
    let mut app = deux_images_loin();
    touche(&mut app, "f", ModifiersState::empty());
    let attendu = cadrage(&app, image(&app, "loin").rect());
    assert_eq!(app.vol.cible(), Some(attendu));
}

/// **Sans sélection, `F` cadre tout** : il n'y a qu'une chose à regarder.
#[test]
fn test_f_sans_selection_cadre_tout() {
    let mut app = deux_images_loin();
    app.store.set_selected_image_ids(Vec::new());
    touche(&mut app, "F", ModifiersState::empty());
    let board = app.store.project.active_board_id.clone();
    let tout = app.store.content_bounds(&board).expect("du contenu");
    assert_eq!(app.vol.cible(), Some(cadrage(&app, tout)));
}

/// **`Alt+F` cadre tout, même quand quelque chose est choisi** ; **`Ctrl+F` ne cadre plus
/// rien** : il est gardé à la recherche, comme dans Tauri (décision du 13/10, fiche 65).
#[test]
fn test_alt_f_cadre_tout_et_ctrl_f_est_garde_a_la_recherche() {
    let mut app = deux_images_loin();
    touche(&mut app, "f", ModifiersState::CONTROL);
    assert_eq!(app.vol.cible(), None, "Ctrl+F ne vole nulle part");
    touche(&mut app, "f", ModifiersState::ALT);
    let board = app.store.project.active_board_id.clone();
    let tout = app.store.content_bounds(&board).expect("du contenu");
    assert_eq!(app.vol.cible(), Some(cadrage(&app, tout)));
    assert_eq!(
        app.store.selected_image_ids,
        vec!["loin".to_string()],
        "la sélection reste"
    );
}
