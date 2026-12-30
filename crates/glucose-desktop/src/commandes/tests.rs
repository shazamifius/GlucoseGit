//! La table des commandes, la couche de Glucose et la palette (P4, fiche 72) — par la vraie
//! application et ses touches.

use super::palette::{rang_de, trouvees_pour, But};
use super::*;
use crate::app::GlucoseApp;
use glucose_core::raccourcis::Accord;
use glucose_core::types::BoardImage;
use winit::event::ElementState;
use winit::keyboard::{Key, ModifiersState, NamedKey, SmolStr};

/// **Chaque commande a un identifiant à elle, qui la retrouve**, et un nom.
#[test]
fn test_p4_chaque_commande_se_retrouve_par_son_identifiant() {
    let toutes = Commande::toutes();
    let mut ids: Vec<String> = toutes.iter().map(|c| c.id()).collect();
    for c in &toutes {
        assert_eq!(Commande::de_l_id(&c.id()), Some(*c), "{c:?}");
        assert!(!c.nom().is_empty(), "{c:?} sans nom");
        assert!(!c.id().contains(char::is_whitespace), "{c:?}");
    }
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), n, "deux commandes portent le même identifiant");
}

/// **La couche de Glucose se lit sans une ligne fausse, et ne nomme que des commandes qui
/// existent** : un identifiant mal tapé serait un raccourci mort, en silence.
#[test]
fn test_p4_la_couche_de_glucose_est_saine() {
    let (clavier, erreurs) = clavier_de_glucose();
    assert!(erreurs.is_empty(), "{erreurs:?}");
    for id in clavier.couches()[0].commandes() {
        assert!(
            Commande::de_l_id(id).is_some(),
            "« {id} » n'est pas une commande"
        );
    }
}

/// Une application dont deux images sont choisies.
fn avec_deux_images() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    for k in 0..2 {
        app.store.add_image(
            &board,
            BoardImage::new(format!("i{k}"), 0.0, 0.0, 10.0, 10.0),
        );
    }
    app.store
        .set_selected_image_ids(vec!["i0".to_string(), "i1".to_string()]);
    app
}

fn touche(app: &mut GlucoseApp, c: &str, mods: ModifiersState) {
    app.modifiers = mods;
    app.handle_shortcut_input(&Key::Character(SmolStr::new(c)), ElementState::Pressed);
}

fn images(app: &GlucoseApp) -> usize {
    app.store.active_board().map_or(0, |b| b.images.len())
}

/// **Un raccourci se change par la table** — le critère de P4 : une couche posée sur celle de
/// Glucose lie `Ctrl+K` à « dupliquer » et retire `Ctrl+D`. `Ctrl+K` duplique, `Ctrl+D` ne
/// fait plus rien, et le reste du clavier n'a pas bougé.
#[test]
fn test_p4_un_raccourci_se_change_par_la_table() {
    let mut app = avec_deux_images();
    let (dessus, erreurs) = Couche::lire("essai", "Ctrl+K dupliquer\nCtrl+D -\n");
    assert!(erreurs.is_empty());
    let (glucose, _) = clavier_de_glucose();
    app.ui.clavier = Clavier::de(vec![glucose.couches()[0].clone(), dessus]);

    touche(&mut app, "d", ModifiersState::CONTROL);
    assert_eq!(images(&app), 2, "Ctrl+D est retiré");
    touche(&mut app, "k", ModifiersState::CONTROL);
    assert_eq!(images(&app), 4, "Ctrl+K duplique");
    touche(&mut app, "z", ModifiersState::CONTROL);
    assert_eq!(images(&app), 2, "Ctrl+Z annule toujours");
    assert_eq!(
        app.ui.clavier.accords_de("dupliquer"),
        [Accord::lire("Ctrl+K").unwrap()],
        "ce que le menu et la palette diront"
    );
}

/// **La palette trouve sans majuscules ni accents**, les meilleures d'abord : le début du nom,
/// puis le début d'un mot, puis le dedans, puis les lettres dans l'ordre.
#[test]
fn test_p4_la_palette_trouve_comme_on_cherche() {
    assert_eq!(
        rang_de("retab", "Rétablir", "x"),
        Some(0),
        "sans accent, dans le nom seul"
    );
    assert_eq!(
        rang_de("RÉTAB", "Rétablir", "x"),
        Some(0),
        "ni majuscule ni accent"
    );
    assert_eq!(
        rang_de("supp", "x", "supprimer"),
        Some(0),
        "l'identifiant compte aussi"
    );
    assert_eq!(
        rang_de("sel", "Cadrer la sélection", "cadrer-la-selection"),
        Some(1)
    );
    assert_eq!(rang_de("adr", "Cadrer la sélection", "x"), Some(2));
    assert_eq!(rang_de("cdr", "Cadrer la sélection", "x"), Some(3));
    assert_eq!(rang_de("zzz", "Cadrer la sélection", "x"), None);
    assert_eq!(
        trouvees_pour("retab", But::Lancer, &|_| true).first(),
        Some(&Commande::Retablir)
    );
    assert_eq!(
        trouvees_pour("signet.poser.3", But::Lancer, &|_| true).first(),
        Some(&Commande::PoserLeSignet(3))
    );
    assert!(
        !trouvees_pour("", But::Lancer, &|_| true).contains(&Commande::Palette),
        "elle ne se trouve pas elle-même"
    );
    assert_eq!(
        trouvees_pour("", But::Lancer, &|_| true).len(),
        Commande::toutes().len() - 1,
        "toutes, sauf elle"
    );
}

/// **Partager un canevas, ou rejoindre celui d'un autre, se trouve par ces mots**, et la ligne se lit en entier sur un
/// téléphone étroit.
#[test]
fn test_p4_partager_et_rejoindre_trouvent_collaborer() {
    use crate::ui::question::{placer, Question, Reponse};
    for mot in ["rejoindre", "partager", "collab"] {
        let premiere = trouvees_pour(mot, But::Lancer, &|_| true).first().copied();
        assert_eq!(premiere, Some(Commande::Collaborer), "« {mot} »");
    }
    let app = GlucoseApp::new();
    let nom = Commande::Collaborer.nom();
    let question = Question {
        choix: vec![(nom.to_string(), Reponse::Oui)],
        ..Default::default()
    };
    let ecran = (360.0, 780.0);
    let placee = placer(&question, &app.renderer.typography, ecran, 1.0);
    assert_eq!(placee.boutons[0].1, nom);
}

/// **La palette, de bout en bout, au clavier** : `Ctrl+Maj+P` l'ouvre, « dupl » écrit dans son
/// champ — une image peinte entre deux frappes, comme la vraie boucle —, la première réponse
/// est « Dupliquer » avec son raccourci, et Entrée duplique la sélection.
#[test]
fn test_p4_la_palette_de_bout_en_bout() {
    let mut app = avec_deux_images();
    touche(
        &mut app,
        "P",
        ModifiersState::CONTROL | ModifiersState::SHIFT,
    );
    assert!(
        matches!(
            app.ui.question,
            Some((_, crate::ui::question::Suite::Palette(_)))
        ),
        "Ctrl+Maj+P ouvre la palette"
    );
    app.modifiers = ModifiersState::empty();
    for c in ["d", "u", "p", "l"] {
        assert!(app.prendre_la_touche(&Key::Character(SmolStr::new(c)), true, Some(c)));
        app.une_image_sans_fenetre((1280, 720));
    }
    let (question, _) = app.ui.question.clone().expect("la palette");
    assert_eq!(
        question.choix[0].0,
        format!("Dupliquer   {}+D", glucose_core::raccourcis::COMMANDE)
    );
    assert!(app.prendre_la_touche(&Key::Named(NamedKey::Enter), true, None));
    assert!(app.ui.question.is_none(), "la réponse est partie");
    assert_eq!(images(&app), 4, "Entrée a dupliqué");
}

/// **L'évidence se déplace, et l'image suivante ne la ramène pas** : la palette ne refait ses
/// réponses que si son champ a changé — sinon la flèche vers le bas ne servirait à rien.
#[test]
fn test_p4_la_palette_garde_l_evidence_d_une_image_a_l_autre() {
    let mut app = avec_deux_images();
    touche(
        &mut app,
        "P",
        ModifiersState::CONTROL | ModifiersState::SHIFT,
    );
    app.modifiers = ModifiersState::empty();
    for c in ["c", "o", "p"] {
        assert!(app.prendre_la_touche(&Key::Character(SmolStr::new(c)), true, Some(c)));
        app.une_image_sans_fenetre((1280, 720));
    }
    let attendue = trouvees_pour("cop", But::Lancer, &|c| app.s_applique(c))[1];
    assert!(app.prendre_la_touche(&Key::Named(NamedKey::ArrowDown), true, None));
    app.une_image_sans_fenetre((1280, 720));
    let (question, _) = app.ui.question.clone().expect("la palette");
    assert_eq!(question.focus, 1, "l'image n'a pas ramené l'évidence");
    assert!(question.choix[1].0.starts_with(&attendue.nom()));
}

/// **La palette a son entrée au menu du vide** — au doigt, il n'y a pas de `Ctrl+Maj+P` (R1) —,
/// et le menu dit son raccourci, lu dans le clavier ; une couche qui le change, le menu le suit.
#[test]
fn test_p4_la_palette_au_menu_et_son_raccourci_lu_dans_le_clavier() {
    use crate::ui::context_menu::{layout_context_menu, MenuAction, MenuRow};
    let mut app = GlucoseApp::new();
    app.store.clear_selection();
    let raccourci_de_la_palette = |app: &GlucoseApp| {
        let menu = layout_context_menu(
            &app.store,
            (&app.renderer.typography, &app.ui),
            ((100.0, 100.0), None),
            (1280.0, 720.0),
            1.0,
            false,
        )
        .expect("un menu");
        menu.rows.iter().find_map(|r| match r {
            MenuRow::Item {
                action: MenuAction::Palette,
                shortcut,
                ..
            } => Some(shortcut.clone()),
            _ => None,
        })
    };
    let sien = format!("{}+Maj+P", glucose_core::raccourcis::COMMANDE);
    assert_eq!(
        raccourci_de_la_palette(&app).as_deref(),
        Some(sien.as_str())
    );
    let (dessus, _) = Couche::lire("essai", "F1 palette\n");
    app.ui.clavier = Clavier::de(vec![dessus, clavier_de_glucose().0.couches()[0].clone()]);
    assert_eq!(
        raccourci_de_la_palette(&app).as_deref(),
        Some(sien.as_str()),
        "la couche du dessus est la dernière : celle de Glucose"
    );
    let (dessus, _) = Couche::lire("essai", "F1 palette\nCtrl+Maj+P -\n");
    app.ui.clavier = Clavier::de(vec![clavier_de_glucose().0.couches()[0].clone(), dessus]);
    assert_eq!(raccourci_de_la_palette(&app).as_deref(), Some("F1"));
}

/// La palette ouverte, sur une application sans sélection.
fn palette_ouverte() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.store.clear_selection();
    touche(
        &mut app,
        "P",
        ModifiersState::CONTROL | ModifiersState::SHIFT,
    );
    app.modifiers = ModifiersState::empty();
    app
}

fn rangees(app: &GlucoseApp) -> Vec<(String, crate::ui::question::Reponse)> {
    app.ui.question.clone().expect("la palette").0.choix
}

/// **Tout se voit, en défilant** (demande du 15/10) — au clavier : la flèche vers le bas
/// passe le bas de la fenêtre, la fenêtre suit, une rangée « ↑ 1 plus haut » paraît, et Entrée
/// lance la commande en évidence, la onzième.
#[test]
fn test_p4_la_palette_defile_au_clavier() {
    use crate::persist::documents::MONTRES;
    let mut app = palette_ouverte();
    assert!(
        rangees(&app).last().unwrap().0.starts_with("↓"),
        "il en reste dessous"
    );
    for _ in 0..MONTRES {
        assert!(app.prendre_la_touche(&Key::Named(NamedKey::ArrowDown), true, None));
        app.une_image_sans_fenetre((1280, 720));
    }
    assert_eq!(rangees(&app)[0].0, "↑  1 plus haut");
    let attendue = trouvees_pour("", But::Lancer, &|c| app.s_applique(c))[MONTRES];
    let (q, _) = app.ui.question.clone().unwrap();
    assert!(
        q.choix[q.focus].0.starts_with(&attendue.nom()),
        "{:?}",
        q.choix[q.focus]
    );
}

/// **À la molette, un cran une rangée ; au pavé, une rangée par hauteur de rangée** — les
/// fractions s'ajoutent d'un geste à l'autre. Le canevas, derrière, ne bouge pas.
#[test]
fn test_p4_la_palette_defile_a_la_molette_et_au_pave() {
    use winit::event::MouseScrollDelta;
    let mut app = palette_ouverte();
    let vue = app.store.active_board().unwrap().viewport;
    for _ in 0..3 {
        app.handle_mouse_wheel(MouseScrollDelta::LineDelta(0.0, -1.0));
    }
    assert_eq!(rangees(&app)[0].0, "↑  3 plus haut");
    let demi = f64::from(crate::theme::CIBLE_DU_DOIGT) * app.densite() / 2.0;
    for _ in 0..2 {
        app.handle_mouse_wheel(MouseScrollDelta::PixelDelta(
            winit::dpi::PhysicalPosition::new(0.0, -demi),
        ));
    }
    assert_eq!(
        rangees(&app)[0].0,
        "↑  4 plus haut",
        "deux demi-rangées en font une"
    );
    app.handle_mouse_wheel(MouseScrollDelta::LineDelta(0.0, 100.0));
    assert!(
        !rangees(&app)[0].0.starts_with("↑"),
        "revenue en haut, bornée"
    );
    assert_eq!(
        app.store.active_board().unwrap().viewport,
        vue,
        "le canevas n'a pas bougé"
    );
}

/// **Au doigt, la rangée « ↓ n plus bas » se touche** : la fenêtre descend d'une fenêtre, et
/// la palette reste ouverte. Tout au bas, plus de « ↓ ».
#[test]
fn test_p4_la_palette_defile_au_doigt() {
    use crate::persist::documents::MONTRES;
    use crate::ui::question::Reponse;
    let mut app = palette_ouverte();
    let total = trouvees_pour("", But::Lancer, &|c| app.s_applique(c)).len();
    let mut fenetres = 0;
    while let Some((_, r)) = rangees(&app).last().filter(|(l, _)| l.starts_with("↓")) {
        let r = *r;
        crate::interactions::question::tests::repondre(&mut app, r);
        app.une_image_sans_fenetre((1280, 720));
        assert!(app.ui.question.is_some(), "défiler n'est pas répondre");
        fenetres += 1;
        assert!(fenetres < total, "la descente finit");
    }
    assert_eq!(fenetres, total.div_ceil(MONTRES) - 1);
    let dernieres: Vec<Reponse> = rangees(&app).iter().map(|(_, r)| *r).collect();
    assert!(
        dernieres.contains(&Reponse::Choix(total - 1)),
        "la dernière commande se voit"
    );
    let commandes = dernieres
        .iter()
        .filter(|r| matches!(r, Reponse::Choix(_)))
        .count();
    assert_eq!(
        commandes, MONTRES,
        "au bas de la liste, la fenêtre reste pleine"
    );
}

/// **MIROIR-1, par la vraie touche** : `Alt+Maj+H` retourne chaque image choisie de gauche à
/// droite, `Alt+Maj+V` de haut en bas — un demi-tour et un miroir —, et les deux ensemble
/// rendent un demi-tour sans miroir. Sans image choisie, la commande ne s'offre pas.
#[test]
fn test_miroir_1_les_raccourcis_de_pureref_retournent_les_images_choisies() {
    let mut app = avec_deux_images();
    let alt_maj = ModifiersState::ALT | ModifiersState::SHIFT;
    let image = |app: &GlucoseApp, id: &str| {
        let board = app.store.project.active_board_id.clone();
        let i = app.store.image(&board, id).expect("l'image");
        (i.miroir, i.rotation)
    };
    touche(&mut app, "H", alt_maj);
    assert_eq!(image(&app, "i0"), (true, 0.0), "de gauche à droite");
    assert_eq!(image(&app, "i1"), (true, 0.0), "chaque image choisie");
    touche(&mut app, "V", alt_maj);
    let (miroir, rotation) = image(&app, "i0");
    assert!(!miroir, "deux retournements, plus de miroir");
    assert!(
        (rotation.abs() - std::f64::consts::PI).abs() < 1e-12,
        "un demi-tour : {rotation}"
    );
    app.store.undo();
    assert_eq!(
        image(&app, "i0"),
        (true, 0.0),
        "un Ctrl+Z défait un retournement"
    );

    app.store.set_selected_image_ids(Vec::new());
    assert!(!app.s_applique(Commande::Retourner(Retournement::Horizontal)));
    assert!(!app.s_applique(Commande::Retourner(Retournement::Vertical)));
}

/// **ORIGINE-1, par la vraie touche** (fiche 213) : `Ctrl+Maj+T`, celui de PureRef, remet chaque
/// image choisie droite, sans miroir, à un pixel de son original par unité (le menu d'une image
/// l'offre aussi, `context_menu::tests`). Sans image choisie, la commande ne s'offre pas.
#[test]
fn test_origine_1_ctrl_maj_t_remet_les_images_choisies() {
    let mut app = avec_deux_images();
    let board = app.store.project.active_board_id.clone();
    for id in ["i0", "i1"] {
        app.store.update_image(&board, id, |i| {
            (i.original_width, i.original_height, i.rotation) = (40.0, 20.0, 0.5);
            i.miroir = true;
        });
    }
    touche(
        &mut app,
        "T",
        ModifiersState::CONTROL | ModifiersState::SHIFT,
    );
    for id in ["i0", "i1"] {
        let i = app.store.image(&board, id).expect("l'image");
        assert_eq!(
            (i.width, i.height, i.rotation, i.miroir),
            (40.0, 20.0, 0.0, false),
            "{id}"
        );
    }
    app.store.set_selected_image_ids(Vec::new());
    assert!(!app.s_applique(Commande::Remettre(Remise::TailleEtAngle)));
}

/// **Le cadre d'origine, par la vraie touche** (fiche 213) : `Ctrl+Maj+C`, celui de PureRef, rend
/// toute l'image aux images choisies qui étaient recadrées ; sans recadrage, il ne s'offre pas.
#[test]
fn test_origine_1_ctrl_maj_c_rend_toute_l_image() {
    let mut app = avec_deux_images();
    let board = app.store.project.active_board_id.clone();
    assert!(
        !app.s_applique(Commande::Remettre(Remise::Cadre)),
        "rien n'est recadré"
    );
    app.store.update_image(&board, "i0", |i| {
        i.crop = glucose_core::types::Recadrage::depuis_les_marges(0.5, 0.0, 0.0, 0.0);
        i.width = 5.0;
    });
    touche(
        &mut app,
        "C",
        ModifiersState::CONTROL | ModifiersState::SHIFT,
    );
    let i = app.store.image(&board, "i0").expect("l'image");
    assert!(i.crop.est_entier(), "toute l'image");
    assert_eq!(
        (i.width, i.x),
        (10.0, -2.5),
        "la moitié rendue à gauche, la droite en place"
    );
}

/// **Les pixels nets, par la vraie touche** (fiche 214) : `Alt+P` — l'`Alt+T` de PureRef est ici
/// le mode référence — met les images choisies en pixels nets, puis les rend lissées ; un
/// `Ctrl+Z` défait le geste. Sans image choisie, la commande ne s'offre pas.
#[test]
fn test_pixels_214_alt_p_bascule_les_images_choisies() {
    let mut app = avec_deux_images();
    let board = app.store.project.active_board_id.clone();
    let nettes = |app: &GlucoseApp| {
        ["i0", "i1"].map(|id| app.store.image(&board, id).expect("l'image").pixels_nets)
    };
    touche(&mut app, "P", ModifiersState::ALT);
    assert_eq!(nettes(&app), [true, true], "en pixels nets");
    touche(&mut app, "P", ModifiersState::ALT);
    assert_eq!(nettes(&app), [false, false], "puis lissées");
    app.store.undo();
    assert_eq!(nettes(&app), [true, true], "un Ctrl+Z défait le geste");
    app.store.set_selected_image_ids(Vec::new());
    assert!(!app.s_applique(Commande::Affichage(
        glucose_core::types::Affichage::PixelsNets
    )));
}

/// **Les niveaux de gris, par la vraie touche** (fiche 215) : `Alt+G`, celle de PureRef, montre
/// les images choisies en niveaux de gris, puis en couleurs ; un `Ctrl+Z` défait le geste. Sans
/// image choisie, la commande ne s'offre pas.
#[test]
fn test_gris_215_alt_g_bascule_les_images_choisies() {
    let mut app = avec_deux_images();
    let board = app.store.project.active_board_id.clone();
    let grises = |app: &GlucoseApp| {
        ["i0", "i1"].map(|id| app.store.image(&board, id).expect("l'image").gris)
    };
    touche(&mut app, "G", ModifiersState::ALT);
    assert_eq!(grises(&app), [true, true], "en niveaux de gris");
    touche(&mut app, "G", ModifiersState::ALT);
    assert_eq!(grises(&app), [false, false], "puis en couleurs");
    app.store.undo();
    assert_eq!(grises(&app), [true, true], "un Ctrl+Z défait le geste");
    app.store.set_selected_image_ids(Vec::new());
    assert!(!app.s_applique(Commande::Affichage(glucose_core::types::Affichage::Gris)));
}

/// **🐞 111 — la loi des listes, sur la palette** : treize quarts de rangée au pavé, chacun trop
/// petit pour en faire une, en font trois, ni plus ni moins ; le quart qui reste attend, et un
/// cran de molette fait toujours une rangée.
#[test]
fn bug_111_la_palette_au_pave_fait_la_somme() {
    use crate::dock::molette::{cran, pave};
    let mut app = palette_ouverte();
    let quart = f64::from(crate::theme::CIBLE_DU_DOIGT) * app.densite() / 4.0;
    for _ in 0..13 {
        app.handle_mouse_wheel(pave(-quart));
    }
    assert_eq!(
        rangees(&app)[0].0,
        "↑  3 plus haut",
        "treize quarts : trois"
    );
    app.handle_mouse_wheel(cran(-1.0));
    assert_eq!(rangees(&app)[0].0, "↑  4 plus haut", "un cran : une");
}

/// **🐞 124 — une commande se dit par la main qui est là** : au clavier, l'accord de ses
/// raccourcis (« Ctrl+S » d'usine) ; sans accord, son nom et le menu qui l'offre — ce qu'un
/// téléphone dit toujours. Les messages qui disaient « Ctrl+S » en dur passent par elle.
#[test]
fn bug_124_une_commande_se_dit_par_son_accord_ou_par_le_menu() {
    let (clavier, _) = clavier_de_glucose();
    let accord = format!("{}+S", glucose_core::raccourcis::COMMANDE);
    assert_eq!(dire_la_commande(&clavier, Commande::Enregistrer), accord);
    let sans = Clavier::de(Vec::new());
    assert_eq!(
        dire_la_commande(&sans, Commande::Enregistrer),
        "« Enregistrer » (menu)"
    );
    let mut app = GlucoseApp::new();
    app.ui.clavier = sans;
    assert!(app.dire_enregistrer().contains("(menu)"), "le message suit");
}
