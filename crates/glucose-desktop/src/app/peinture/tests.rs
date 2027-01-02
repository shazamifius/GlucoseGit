//! **BANDE-2 — la couche du dessous ne garde rien de l'image d'avant**, et ne porte que ce
//! qu'elle écrit.
//!
//! Le défaut que ces épreuves attrapent ne se voit dans aucune image isolée : il faut
//! **deux** images. Si la seconde n'efface pas les lignes que la première avait écrites, ce
//! qu'elle porte — les poignées d'une membrane choisie ; son titre jusqu'à la fiche 108, que la
//! carte pose désormais (TITRE-3) — laisse une traînée derrière lui dès que la vue glisse, et le
//! relevé, qui balaie ce que le tampon porte, enverrait la traînée à la carte avec le reste.

use super::*;
use crate::renderer::{Confie, Regard};
use glucose_core::types::{Annotation, Viewport};

const TAILLE: (u32, u32) = (800, 600);

/// Une application sans fenêtre, une membrane titrée au milieu de l'écran.
fn application() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    let mut m = Annotation::membrane("m", 100.0, 150.0, 600.0, 300.0);
    if let Annotation::Membrane { text, .. } = &mut m {
        *text = Some("Recherche".to_string());
    }
    app.store.add_annotation(&board, m);
    app.store.clear_selection();
    app
}

fn regarder(app: &mut GlucoseApp, y: f64) {
    let board = app.store.project.active_board_id.clone();
    app.store.set_viewport(
        &board,
        Viewport {
            x: 0.0,
            y,
            scale: 1.0,
        },
    );
}

/// Une image de la voie graphique, à partir de l'image d'avant : rend le dessous tel que le
/// tampon le porte, et ce que le processeur confie à la carte.
fn une_image(app: &mut GlucoseApp, dessous: &mut Pixmap, precedente: &Confie) -> Confie {
    let guides = app.active_guides.clone();
    let overlay = SceneOverlay::sans_rien(&guides);
    let chrome = Chrome {
        ui: &mut app.ui,
        dock_manager: &app.dock_manager,
        dock_cache: &app.dock_cache,
        pointer: Pointer { x: 0.0, y: 0.0 },
        echelle: 1.0,
    };
    app.tampons.dessus = None;
    peindre_par_la_carte(
        (dessous, &mut app.tampons),
        &mut app.renderer,
        (&app.store, precedente),
        chrome,
        (overlay, Regard::immobile()),
    )
}

/// **Deux images de suite laissent le dessous qu'une seule aurait laissé**, au bit près — et
/// il ne porte que les lignes des poignées de la membrane choisie, jamais l'écran entier. Son
/// titre, la carte le pose (TITRE-3).
#[test]
fn test_bande_2_le_dessous_ne_garde_rien_de_l_image_d_avant() {
    let mut app = application();
    app.store.select_annotation("m".to_string(), false);
    regarder(&mut app, 0.0);
    let mut dessous = Pixmap::new(TAILLE.0, TAILLE.1).expect("un pixmap");
    let premiere = une_image(&mut app, &mut dessous, &Confie::default());

    // Sa forme part sur la carte : ses halos et son corps au sol, sa frontière (REGION-1).
    let regions = &premiere.membranes;
    assert_eq!(
        (regions.sol().len(), regions.frontieres().len()),
        (2, 1),
        "la forme part sur la carte"
    );
    assert_eq!(premiere.titres.len(), 1, "la carte pose le titre");
    let lignes = premiere.bandes_du_dessous.lignes();
    assert!(
        lignes > 0 && lignes * 8 < TAILLE.1,
        "le dessous ne porte que les poignées : {lignes} lignes sur {}",
        TAILLE.1
    );

    // La vue glisse : la membrane descend de cent cinquante pixels.
    regarder(&mut app, 150.0);
    let seconde = une_image(&mut app, &mut dessous, &premiere);

    let mut seule = Pixmap::new(TAILLE.0, TAILLE.1).expect("un pixmap");
    let reference = une_image(&mut app, &mut seule, &Confie::default());
    assert!(
        dessous.data() == seule.data(),
        "le dessous garde une trace de l'image d'avant"
    );
    assert_eq!(seconde.bandes_du_dessous, reference.bandes_du_dessous);
    assert_ne!(
        seconde.bandes_du_dessous, premiere.bandes_du_dessous,
        "les poignées ont bougé : leurs bandes aussi"
    );
}

/// **Une image de la voie processeur salit tout le dessous** : c'est le même tampon, qu'elle
/// remplit de l'image entière. Si l'arbitre repasse sur la carte, sa première image devra
/// tout effacer.
#[test]
fn test_bande_2_la_voie_processeur_salit_tout_le_dessous() {
    let mut app = application();
    regarder(&mut app, 0.0);
    app.une_image_sans_fenetre(TAILLE);
    assert_eq!(
        app.confie.bandes_du_dessous,
        crate::present::bandes::Bandes::tout(TAILLE.1)
    );
}

/// **Le liseré du passé part sur la carte** : sur la voie graphique, la couche du dessus ne le
/// porte plus — ses bords gauche et droit touchaient toutes les lignes, et la couche repartait
/// entière à chaque image —, et ce que la carte doit poser le dit. Sur la voie processeur,
/// l'image le porte toujours.
#[test]
fn test_le_lisere_du_passe_part_sur_la_carte() {
    let mut app = application();
    regarder(&mut app, 0.0);
    app.dock_manager.temps.regarde = Some(0);
    let mut dessous = Pixmap::new(TAILLE.0, TAILLE.1).expect("un pixmap");
    let confie = une_image(&mut app, &mut dessous, &Confie::default());
    assert!(confie.lisere.is_some(), "la carte le posera");
    assert!(
        confie.bandes_du_dessus.lignes() < TAILLE.1,
        "le dessus ne touche plus toutes les lignes : {}",
        confie.bandes_du_dessus.lignes()
    );

    app.une_image_sans_fenetre(TAILLE);
    let image = app.pixmap.as_ref().expect("une image");
    let bord = image.pixel(1, TAILLE.1 / 2).expect("dedans");
    assert!(
        bord.red() > 150 && bord.blue() < 100,
        "l'ambre au bord : {bord:?}"
    );
}

/// Aucun panneau ouvert — une application neuve en montre un par défaut —, et pas de message
/// d'accueil, qui s'estompe d'une image à l'autre.
fn sans_panneau(app: &mut GlucoseApp) {
    app.ui.current_toast = None;
    app.dock_manager.tout_fermer();
}

/// Une image de la voie graphique, avec la couche du dessus qu'elle a peinte.
fn une_image_et_son_dessus(app: &mut GlucoseApp) -> (Pixmap, Confie) {
    let guides = app.active_guides.clone();
    let overlay = SceneOverlay::sans_rien(&guides);
    let chrome = Chrome {
        ui: &mut app.ui,
        dock_manager: &app.dock_manager,
        dock_cache: &app.dock_cache,
        pointer: Pointer { x: 0.0, y: 0.0 },
        echelle: 1.0,
    };
    let mut dessous = Pixmap::new(TAILLE.0, TAILLE.1).expect("un pixmap");
    app.tampons.dessus = None;
    let confie = peindre_par_la_carte(
        (&mut dessous, &mut app.tampons),
        &mut app.renderer,
        (&app.store, &Confie::default()),
        chrome,
        (overlay, Regard::immobile()),
    );
    (app.tampons.dessus.take().expect("un dessus"), confie)
}

/// **PANNEAUX-1 — un panneau part sur la carte, et la couche du dessus ne le porte pas** : la
/// Time Machine laisse le dessus exactement tel qu'il est sans elle — il ne repart donc plus
/// entier à chaque image —, et la carte reçoit le panneau à poser, à sa hauteur (TIROIR-2).
#[test]
fn test_panneaux_1_le_panneau_part_sur_la_carte_et_le_dessus_ne_le_porte_pas() {
    let mut app = application();
    sans_panneau(&mut app);
    regarder(&mut app, 0.0);
    let (sans, rien) = une_image_et_son_dessus(&mut app);
    assert!(rien.panneaux.is_empty());

    app.dock_manager.toggle_tab(crate::dock::TabId::Temps);
    let (avec, confie) = une_image_et_son_dessus(&mut app);
    assert_eq!(confie.panneaux.len(), 1, "la carte pose le panneau");
    let pose = confie.panneaux[0].pose;
    let tm = crate::dock::compute_panel_layouts(
        &app.dock_manager,
        &app.store,
        TAILLE.0 as f32,
        TAILLE.1 as f32,
        app.ui.header_height(),
        1.0,
    )
    .into_iter()
    .find(|b| b.tab == crate::dock::TabId::Temps)
    .expect("ouverte");
    assert!(
        pose.hauteur >= tm.height && pose.hauteur < tm.height + 16.0,
        "le panneau et son ombre : {pose:?} pour {} pixels",
        tm.height
    );
    assert!(
        avec.data() == sans.data(),
        "la couche du dessus porte le panneau"
    );
    assert_eq!(confie.bandes_du_dessus, rien.bandes_du_dessus);
    let pixels = app
        .dock_cache
        .pixels(confie.panneaux[0].cle.nom().expect("un nom"))
        .expect("ses pixels, par sa clé");
    assert_eq!(
        (pixels.width() as f32, pixels.height() as f32),
        (pose.largeur, pose.hauteur),
        "la texture a la taille de sa pose : un texel par pixel"
    );
}

/// **PANNEAUX-1 — un panneau immobile garde sa clé**, donc la carte ne le reçoit qu'une fois ;
/// un panneau qui change en prend une neuve, et l'ancienne ne désigne plus rien.
#[test]
fn test_panneaux_1_un_panneau_immobile_garde_sa_cle() {
    let mut app = application();
    sans_panneau(&mut app);
    regarder(&mut app, 0.0);
    app.dock_manager.toggle_tab(crate::dock::TabId::Temps);
    let (_, premiere) = une_image_et_son_dessus(&mut app);
    regarder(&mut app, 150.0);
    let (_, seconde) = une_image_et_son_dessus(&mut app);
    assert_eq!(
        premiere.panneaux[0].cle, seconde.panneaux[0].cle,
        "la vue a glissé, le panneau n'a pas changé"
    );

    app.dock_manager.temps.regarde = Some(0);
    let (_, troisieme) = une_image_et_son_dessus(&mut app);
    assert_ne!(troisieme.panneaux[0].cle, seconde.panneaux[0].cle);
    assert_eq!(
        troisieme.panneaux[0].identite, seconde.panneaux[0].identite,
        "le même panneau"
    );
    assert!(app
        .dock_cache
        .pixels(seconde.panneaux[0].cle.nom().expect("un nom"))
        .is_none());
}

/// **En mode référence, la carte ne pose aucun panneau** — ils étaient visibles et morts sur
/// cette voie (essai du 07/10). À l'envers, hors du mode, le même panneau part sur la carte.
#[test]
fn test_le_mode_reference_ne_confie_aucun_panneau() {
    let mut app = application();
    sans_panneau(&mut app);
    app.dock_manager.toggle_tab(crate::dock::TabId::Temps);
    let (_, hors) = une_image_et_son_dessus(&mut app);
    assert_eq!(
        hors.panneaux.len(),
        1,
        "hors du mode, la carte pose le panneau"
    );
    app.ui.fenetre = crate::ui::fenetre::ModeDeFenetre::Reference;
    let (_, dedans) = une_image_et_son_dessus(&mut app);
    assert!(
        dedans.panneaux.is_empty(),
        "le mode reference porte un panneau"
    );
    app.ui.fenetre = crate::ui::fenetre::ModeDeFenetre::Normale;
    let (_, apres) = une_image_et_son_dessus(&mut app);
    assert_eq!(
        apres.panneaux.len(),
        1,
        "il revient quand le mode se defait"
    );
}

/// La question du journal technique, posée comme Glucose la pose.
fn poser_la_question(app: &mut GlucoseApp) {
    use crate::ui::question::{Question, Reponse, Suite};
    let question = Question {
        titre: "Journal technique".into(),
        texte: "Aider à améliorer Glucose ?".into(),
        choix: vec![("Oui".into(), Reponse::Oui), ("Non".into(), Reponse::Non)],
        ..Default::default()
    };
    app.demander(question, Suite::Telemetrie);
}

/// Un point du panneau de la Time Machine que la carte de la question ne couvre pas : en bas,
/// dans le panneau de droite, de toute la hauteur.
const DANS_LE_PANNEAU: (u32, u32) = (TAILLE.0 - 40, TAILLE.1 - 40);

/// **DECISION-1 — la question voile les panneaux, sur la voie processeur.** Un téléphone, le
/// 07/10 : la question du journal technique paraissait sous Ordonner et Pomodoro, ses réponses
/// cachées. Le pixel d'un panneau ouvert doit être assombri par le voile de la question ; peint
/// après elle, il restait celui du panneau.
#[test]
fn test_decision_1_la_question_voile_les_panneaux_sur_la_voie_processeur() {
    let mut app = application();
    sans_panneau(&mut app);
    regarder(&mut app, 0.0);
    app.dock_manager.toggle_tab(crate::dock::TabId::Temps);
    let lire = |app: &GlucoseApp| {
        let image = app.pixmap.as_ref().expect("une image");
        image
            .pixel(DANS_LE_PANNEAU.0, DANS_LE_PANNEAU.1)
            .expect("dedans")
    };
    app.une_image_sans_fenetre(TAILLE);
    let panneau = lire(&app);
    poser_la_question(&mut app);
    app.une_image_sans_fenetre(TAILLE);
    let voile = lire(&app);
    assert!(
        voile.red() < panneau.red(),
        "le panneau n'est pas sous le voile : {panneau:?} puis {voile:?}"
    );
}

/// **DECISION-1 — la carte pose la question après les panneaux.** Un panneau ouvert est une
/// texture posée après la couche du dessus (PANNEAUX-1) : la question, qui y était peinte,
/// passait dessous. Elle part désormais dans sa propre texture, la dernière à poser, et elle
/// couvre le panneau.
#[test]
fn test_decision_1_la_carte_pose_la_question_apres_les_panneaux() {
    let mut app = application();
    sans_panneau(&mut app);
    regarder(&mut app, 0.0);
    app.dock_manager.toggle_tab(crate::dock::TabId::Temps);
    poser_la_question(&mut app);
    let (_, confie) = une_image_et_son_dessus(&mut app);
    let [panneau, voile, decision] = &confie.panneaux[..] else {
        panic!(
            "le panneau, le voile, la question : {:?}",
            confie.panneaux.len()
        );
    };
    assert_eq!(
        decision.identite, "decision",
        "la question passe en dernier"
    );
    let pixels = app
        .tampons
        .decision
        .pixels(decision.cle.nom().expect("un nom"))
        .expect("ses pixels, par sa clé");
    assert!(
        pixels.vue().data().iter().any(|o| *o > 0),
        "elle ne porte rien"
    );
    let (l, h) = (voile.pose.largeur, voile.pose.hauteur);
    assert_eq!(
        (voile.pose.x, voile.pose.y, l, h),
        (0.0, 0.0, TAILLE.0 as f32, TAILLE.1 as f32)
    );
    assert!(
        panneau.pose.y < h && voile.pose.opacite > 0.5,
        "rien ne voile le panneau"
    );
}

/// **CHROME-1 — sans panneau, la question passe au-dessus de la chrome.** Elle allait dans la
/// couche du dessus, que la carte pose désormais **sous** la bande : un menu ouvert près du
/// haut y aurait disparu. Elle part dans son tampon, posé en dernier, et la couche du dessus
/// ne la porte plus.
#[test]
fn test_chrome_1_sans_panneau_la_question_passe_au_dessus_de_la_chrome() {
    let mut app = application();
    sans_panneau(&mut app);
    regarder(&mut app, 0.0);
    let (_, sans) = une_image_et_son_dessus(&mut app);
    poser_la_question(&mut app);
    let (_, avec) = une_image_et_son_dessus(&mut app);
    assert_eq!(
        avec.bandes_du_dessus, sans.bandes_du_dessus,
        "la couche du dessus porte la question"
    );
    let textures = avec.textures();
    let derniere = textures.last().and_then(|t| t.identite.nom());
    assert_eq!(derniere, Some("decision"), "la question se pose en dernier");
    assert!(
        textures.iter().any(|t| t.identite == "chrome:bande"),
        "la bande est posée par la carte, avant la question"
    );
}

/// **CHROME-1 — rien à décider, rien ne se peint** : pendant qu'on navigue, le tampon de la
/// décision n'est ni effacé ni relevé, et rien ne part. Une question posée le fait travailler.
#[test]
fn test_chrome_1_rien_a_decider_ne_coute_rien() {
    let mut app = application();
    sans_panneau(&mut app);
    regarder(&mut app, 0.0);
    let avant = app.tampons.decision.releves;
    for y in [0.0, 40.0, 80.0] {
        regarder(&mut app, y);
        let (_, confie) = une_image_et_son_dessus(&mut app);
        assert!(
            confie.panneaux.is_empty(),
            "rien à décider, et une texture part"
        );
    }
    assert_eq!(
        app.tampons.decision.releves, avant,
        "le tampon de la décision se relève sans rien à décider"
    );
    poser_la_question(&mut app);
    une_image_et_son_dessus(&mut app);
    assert_eq!(
        app.tampons.decision.releves,
        avant + 1,
        "la question le fait travailler"
    );
}

/// **CHROME-1 — la chrome part sur la carte, et la couche du dessus ne la porte plus.** Rien de
/// choisi, rien à décider, aucune flèche : elle ne porte plus rien du tout — ni effacée, ni
/// relevée sur ses lignes, ni envoyée. La bande, elle, se lit par sa clé, telle que son cache
/// la tient.
#[test]
fn test_chrome_1_la_chrome_part_sur_la_carte_et_le_dessus_reste_vide() {
    let mut app = application();
    sans_panneau(&mut app);
    regarder(&mut app, 0.0);
    let (dessus, confie) = une_image_et_son_dessus(&mut app);
    assert!(
        confie.bandes_du_dessus.vides(),
        "la couche du dessus porte encore {:?}",
        confie.bandes_du_dessus
    );
    assert!(dessus.pixels().iter().all(|p| p.alpha() == 0));
    let noms: Vec<&str> = confie
        .chrome
        .sous_le_cadre()
        .iter()
        .filter_map(|t| t.identite.nom())
        .collect();
    assert_eq!(
        noms,
        ["chrome:bande", "chrome:minimap", "chrome:minimap-contenu"]
    );
    assert!(!confie.chrome.cadre().is_empty(), "le rectangle de la vue");
    let bande = &confie.chrome.sous_le_cadre()[0];
    let pixels = confie
        .chrome
        .pixels(bande.cle.nom().expect("un nom"))
        .expect("ses pixels, par sa clé");
    assert_eq!(
        (pixels.width() as f32, pixels.height() as f32),
        (bande.pose.largeur, bande.pose.hauteur),
        "la texture a la taille de sa pose : un texel par pixel"
    );
}

/// **CHROME-1 — une chrome immobile garde ses clés** pendant que la vue glisse : la carte ne
/// la reçoit qu'une fois. Le rectangle de la vue, lui, suit — c'est un nombre, pas une image.
/// Et un document qui change donne au fond de la minimap une clé neuve.
#[test]
fn test_chrome_1_une_chrome_immobile_garde_ses_cles() {
    let mut app = application();
    // Un document plus grand que la vue : les bornes de la minimap ne dépendent pas d'elle.
    let board = app.store.project.active_board_id.clone();
    let loin = Annotation::membrane("loin", -4000.0, -4000.0, 9000.0, 9000.0);
    app.store.add_annotation(&board, loin);
    app.store.clear_selection();
    sans_panneau(&mut app);
    regarder(&mut app, 0.0);
    let (_, premiere) = une_image_et_son_dessus(&mut app);
    regarder(&mut app, -150.0);
    let (_, seconde) = une_image_et_son_dessus(&mut app);
    let cles = |c: &Confie| {
        let chrome = c
            .chrome
            .sous_le_cadre()
            .iter()
            .chain(c.chrome.sur_le_cadre());
        chrome.map(|t| t.cle.clone()).collect::<Vec<_>>()
    };
    assert_eq!(
        cles(&premiere),
        cles(&seconde),
        "la vue a glissé, la chrome n'a pas changé"
    );
    assert_ne!(
        premiere.chrome.cadre(),
        seconde.chrome.cadre(),
        "le rectangle de la vue suit la vue"
    );
    app.store
        .add_annotation(&board, Annotation::text("t", 900.0, 600.0, "neuf"));
    app.store.clear_selection();
    let (_, troisieme) = une_image_et_son_dessus(&mut app);
    let tampon = |c: &Confie, nom: &str| {
        let chrome = c.chrome.sous_le_cadre();
        let fond = chrome.iter().find(|t| t.identite == nom);
        fond.map(|t| t.cle.clone())
    };
    let (cadre, contenu) = ("chrome:minimap", "chrome:minimap-contenu");
    assert!(tampon(&premiere, contenu).is_some());
    assert_ne!(
        tampon(&premiere, contenu),
        tampon(&troisieme, contenu),
        "le document a changé, et le contenu de la minimap garde sa clé"
    );
    // 🐞 184 : son cadre n'a pas changé d'un pixel, il ne repart pas à la carte graphique.
    assert!(tampon(&premiere, cadre).is_some());
    assert_eq!(tampon(&premiere, cadre), tampon(&troisieme, cadre));
}

/// **Aucun panneau n'est ouvert au lancement** (fiche 59) : Ordonner et Pomodoro couvraient la
/// question du journal technique sur un téléphone.
#[test]
fn test_aucun_panneau_n_est_ouvert_au_lancement() {
    let app = GlucoseApp::new();
    let d = &app.dock_manager;
    assert!(d.gauche.is_empty() && d.droite.is_empty());
}

/// **GRILLE-1 — un panneau s'écrit par la typographie de l'écran** (fiche 120) : la texture que
/// la carte reçoit est celle que les panneaux composent avec elle ; à l'envers, celle que la
/// typographie du canevas compose diffère — les sabotages l'avaient trouvée aveugle.
#[test]
fn test_grille_1_un_panneau_s_ecrit_par_la_typographie_de_l_ecran() {
    let mut app = application();
    sans_panneau(&mut app);
    regarder(&mut app, 0.0);
    app.dock_manager.toggle_tab(crate::dock::TabId::Temps);
    let (_, confie) = une_image_et_son_dessus(&mut app);
    let cle = confie.panneaux[0].cle.nom().expect("un nom").to_string();
    let vue = app.dock_cache.pixels(&cle).expect("ses pixels");
    let ecran = app.screen_frame(TAILLE.0 as f32, TAILLE.1 as f32);
    let composer = |typo: &crate::typography::Typography| {
        let cache = DockCache::new();
        let pass = DockPass {
            typo,
            theme: &app.renderer.theme,
            screen: ecran,
            pointer: Pointer { x: 0.0, y: 0.0 },
            cache: Some(&cache),
        };
        let mut rien = Pixmap::new(TAILLE.0, TAILLE.1).expect("un pixmap");
        let poses = crate::dock::confier_les_docks(
            &mut rien.as_mut(),
            &app.dock_manager,
            &app.store,
            &pass,
        );
        let cle = poses[0].cle.nom().expect("un nom").to_string();
        cache.pixels(&cle).expect("ses pixels").data().to_vec()
    };
    assert!(vue.data() == composer(&app.renderer.typo_ecran).as_slice());
    assert!(
        vue.data() != composer(&app.renderer.typography).as_slice(),
        "la typographie du canevas écrirait un autre panneau : l'épreuve distingue"
    );
}

/// **Le fantôme de l'aimant se peint** : l'image du geste le porte, avec ses guides, et plus rien après.
#[test]
fn le_fantome_de_l_aimant_arrive_a_la_scene() {
    let mut app = application();
    app.ui.smart_align = true;
    regarder(&mut app, 0.0);
    let board = app.store.project.active_board_id.clone();
    app.store.add_annotation(
        &board,
        Annotation::membrane("tenue", 103.0, 500.0, 200.0, 80.0),
    );
    app.store.select_annotation("tenue".into(), false);
    app.suivre_avant_l_image(TAILLE);
    app.renderer.sync_spatial_index(&app.store);
    app.init_item_drag(110.0, 510.0);
    app.handle_item_drag_move(110.0, 530.0);
    let dessus = app.ce_qui_se_pose_dessus();
    let scene = dessus.scene(&app.active_guides);
    let fantome = scene.fantome.expect("un fantôme");
    assert_eq!((fantome.left, fantome.top), (100.0, 520.0));
    assert_eq!(scene.guides.x.as_deref(), Some(&[100.0][..]));
    app.finish_item_drag();
    let dessus = app.ce_qui_se_pose_dessus();
    assert!(dessus.scene(&app.active_guides).fantome.is_none());
}

/// **La caméra et la peinture lisent la même heure** (fiche 602) : la vue qui tient un nœud pendant qu'il glisse le poserait,
/// sinon, là où il était un peu plus tôt, et il tremblerait. Une image sans caméra lit l'heure qu'il est.
#[test]
fn ancre_602_une_image_a_une_seule_heure() {
    let mut app = GlucoseApp::new();
    app.bouger_la_camera(320, 240);
    let lue = app.vues.heure;
    std::thread::sleep(std::time::Duration::from_millis(3));
    app.une_image_sans_fenetre((320, 240));
    assert!(lue.is_some());
    assert_eq!(app.renderer.horloge_ms, lue);
    app.une_image_sans_fenetre((320, 240));
    assert!(app.renderer.horloge_ms > lue);
}
