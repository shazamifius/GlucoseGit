//! **🐞 31 — le passé regardé ne touche jamais au présent** (fiche 399) : ce que la Time Machine
//! montre est un second Store que seul le dessin lit ; le document, son fichier, et tout ce qui le
//! lit restent au présent. Un geste dans le passé ne change rien, et dit comment le reprendre.

use super::tests::{application, dossier, image_suivante, noter, rouvrir, trois_gestes};
use crate::app::GlucoseApp;
use crate::commandes::Commande;
use crate::dock::temps::TempsIntent;
use crate::interactions::temps::{DEJA_LE_PRESENT, PASSE_INTOUCHABLE};
use glucose_core::types::Annotation;
use winit::dpi::PhysicalPosition;
use winit::event::MouseButton;

fn ids(app: &GlucoseApp) -> Vec<String> {
    let notes = app.store.project.boards[0].annotations.iter();
    notes.map(|a| a.id().to_string()).collect()
}

fn ids_vus(app: &GlucoseApp) -> Vec<String> {
    let notes = app.vu().project.boards[0].annotations.iter();
    notes.map(|a| a.id().to_string()).collect()
}

/// Le document sans ses caméras : se déplacer n'est pas un geste (UNDO-1).
fn sans_camera(p: &glucose_core::types::Project) -> glucose_core::types::Project {
    let mut p = p.clone();
    p.boards
        .iter_mut()
        .for_each(|b| b.viewport = Default::default());
    p
}

/// Le dernier message montré.
fn dit(app: &GlucoseApp) -> Option<String> {
    app.ui.current_toast.as_ref().map(|t| t.message.clone())
}

/// Appuie au centre de ce nœud du passé, glisse de 120 pixels, relâche.
fn tirer_le_noeud(app: &mut GlucoseApp, id: &str) {
    let tableau = app.vu().active_board().expect("un tableau").clone();
    let boite = glucose_core::arrow::emprise(&tableau, id).expect("le nœud se voit");
    let (cx, cy) = (
        boite.left + boite.width / 2.0,
        boite.top + boite.height / 2.0,
    );
    // La caméra pose son centre à (400, 400), loin de la bande et des panneaux.
    let mut vue = app.store.viewport();
    (vue.x, vue.y) = (400.0 - cx * vue.scale, 400.0 - cy * vue.scale);
    let board = app.store.project.active_board_id.clone();
    app.store.set_viewport(&board, vue);
    let (x, y) = vue.vers_l_ecran((cx, cy));
    let (l, h) = app.taille_de_la_fenetre();
    app.handle_cursor_moved(PhysicalPosition::new(x, y));
    app.handle_mouse_down(MouseButton::Left, l, h);
    app.handle_cursor_moved(PhysicalPosition::new(x + 120.0, y + 80.0));
    app.handle_mouse_up(MouseButton::Left);
}

/// **Le présent ne change pas pendant tout un voyage** : tirer un nœud, `Suppr`, `Ctrl+Z`, coller,
/// un nouvel onglet — rien ne touche au présent, ni au passé qu'on regarde ; chaque geste le dit.
#[test]
fn passe_31_le_present_ne_change_pas_pendant_tout_un_voyage() {
    let (mut app, _, etats) = trois_gestes("passe-31-voyage");
    let present = app.store.project.clone();
    let annulables = app.store.undo_depth();
    app.agir_dans_le_temps(TempsIntent::Voir(2));
    assert_eq!(ids_vus(&app), etats[2], "on voit le passé");
    assert_eq!(ids(&app), etats[3], "le présent est toujours là");
    tirer_le_noeud(&mut app, "n0");
    assert_eq!(
        dit(&app).as_deref(),
        Some(PASSE_INTOUCHABLE),
        "le geste le dit"
    );
    for commande in [
        Commande::Couper,
        Commande::Supprimer,
        Commande::Annuler,
        Commande::Coller,
        Commande::NouvelOnglet,
    ] {
        app.ui.current_toast = None;
        assert!(app.executer(commande), "{commande:?} s'arrête au passé");
        assert_eq!(
            dit(&app).as_deref(),
            Some(PASSE_INTOUCHABLE),
            "{commande:?}"
        );
    }
    image_suivante(&mut app);
    app.agir_dans_le_temps(TempsIntent::Voir(1));
    assert_eq!(ids_vus(&app), etats[1]);
    app.agir_dans_le_temps(TempsIntent::Maintenant);
    assert_eq!(
        sans_camera(&app.store.project),
        sans_camera(&present),
        "le présent, au bit près (la caméra, elle, a bougé : on regardait)"
    );
    assert_eq!(app.store.undo_depth(), annulables, "son annulation aussi");
}

/// **Un texte du passé se copie sans rien restaurer** : un clic le choisit là-bas, pas au présent ; `Ctrl+C` l'emporte, `Ctrl+A`
/// prend tout ce qu'on voit, et le menu n'offre rien qui y changerait quelque chose.
#[test]
fn passe_copier_choisir_et_copier_ne_changent_rien() {
    use crate::ui::context_menu::{layout_context_menu, MenuRow};
    let (mut app, _, etats) = trois_gestes("passe-copier");
    let present = app.store.project.clone();
    app.agir_dans_le_temps(TempsIntent::Voir(2));
    assert!(!app.executer(Commande::Copier), "rien n'est choisi");
    // Les trois notes sont l'une sur l'autre : au présent, ce clic prendrait « n2 ».
    tirer_le_noeud(&mut app, "n1");
    assert_eq!(app.vu().selected_annotation_ids[..], ["n1".to_string()]);
    assert_eq!(app.store.compte_de_la_selection(), 0);
    assert_eq!(ids_vus(&app), etats[2]);
    assert!(app.executer(Commande::Copier));
    assert_eq!(app.abandonner_la_copie_pour_l_epreuve(), Some(1));
    assert!(app.executer(Commande::ToutChoisir));
    assert!(app.executer(Commande::Copier));
    let tous = app.abandonner_la_copie_pour_l_epreuve();
    assert_eq!(tous, Some(etats[2].len()), "ce qu'on voit, pas le présent");

    assert!(app.ouvrir_le_menu_du_passe());
    let at = app.ui.context_menu_at.expect("le menu");
    let menu = layout_context_menu(
        app.vu(),
        (&app.renderer.typography, &app.ui),
        (at, None),
        (1440.0, 900.0),
        1.0,
        false,
    );
    let actions = (menu.expect("le menu").rows.into_iter()).filter_map(|r| match r {
        MenuRow::Item { action, .. } => action.commande(),
        MenuRow::Separator { .. } => None,
    });
    let actions: Vec<Commande> = actions.collect();
    assert!(actions.contains(&Commande::Copier), "{actions:?}");
    for interdit in [Commande::Couper, Commande::Supprimer, Commande::Annuler] {
        assert!(!actions.contains(&interdit), "{interdit:?}");
    }
    app.agir_dans_le_temps(TempsIntent::Maintenant);
    assert!(!app.ui.au_passe);
    assert_eq!(sans_camera(&app.store.project), sans_camera(&present));
}

/// **« Restaurer cet état »** reprend le passé au présent, par un geste que `Ctrl+Z` défait.
#[test]
fn passe_31_restaurer_puis_ctrl_z() {
    let (mut app, _, etats) = trois_gestes("passe-31-restaurer");
    app.agir_dans_le_temps(TempsIntent::Voir(1));
    tirer_le_noeud(&mut app, "n0");
    app.agir_dans_le_temps(TempsIntent::Restaurer);
    assert!(app.disque.voyage.is_none(), "revenu au présent");
    assert_eq!(ids(&app), etats[1], "l'état du geste 1, au présent");
    assert!(app.executer(Commande::Annuler));
    assert_eq!(ids(&app), etats[3], "Ctrl+Z le défait");
}

/// 🐞 514 : l'instantané du fichier a un nœud ailleurs qu'aucun geste ne dit. « Restaurer » rend la place que l'écran montrait.
#[test]
fn bug_514_restaurer_rend_ce_que_l_ecran_montrait() {
    let (mut app, _, etats) = trois_gestes("bug-514-montre");
    let place = |s: &glucose_core::store::Store| s.project.boards[0].annotations[0].rect();
    let avant = place(&app.store);
    app.store.project.boards[0].annotations[0].translate(900.0, 0.0);
    let e = app.disque.ecriture.as_mut().expect("un fichier");
    e.instantane(&app.store.project);
    image_suivante(&mut app);
    app.agir_dans_le_temps(TempsIntent::Voir(1));
    assert_eq!(place(app.vu()), avant, "l'écran le montre là");
    app.agir_dans_le_temps(TempsIntent::Restaurer);
    assert_eq!((ids(&app), place(&app.store)), (etats[1].clone(), avant));
}

/// 🐞 514 : l'ouverture remesure les textes sans aucun geste. Restaurer ne rend pas leur vieille hauteur, et dit que rien n'a changé.
#[test]
fn bug_514_une_hauteur_remesuree_n_est_pas_un_etat_a_rendre() {
    let (mut app, _, _) = trois_gestes("bug-514-mesure");
    let haute = |app: &GlucoseApp| app.store.project.boards[0].annotations[0].bounds().height;
    let Annotation::Text { height, .. } = &mut app.store.project.boards[0].annotations[0] else {
        panic!("un texte");
    };
    *height = Some(height.unwrap_or(40.0) + 33.0);
    let aujourd_hui = haute(&app);
    app.restaurer_le_geste(3);
    assert_eq!(dit(&app).as_deref(), Some(DEJA_LE_PRESENT));
    app.restaurer_le_geste(2);
    assert_eq!(haute(&app), aujourd_hui);
}

/// 🐞 514 : dans un document où deux nœuds portent le même nom, les gestes retournés y ramènent encore, et le disent.
#[test]
fn bug_514_un_document_abime_se_restaure_par_ses_gestes() {
    let (mut app, _, _) = trois_gestes("bug-514-abime");
    let double = app.store.project.boards[0].annotations[0].clone();
    app.store.project.boards[0].annotations.push(double);
    app.restaurer_le_geste(1);
    assert_eq!(ids(&app), ["welcome-card", "n0", "welcome-card"]);
    let dit = dit(&app).unwrap_or_default();
    assert!(dit.contains("restauré"), "{dit}");
    app.restaurer_le_geste(4);
    assert_eq!(ids(&app), ["welcome-card", "n0", "welcome-card"]);
}

/// **Restaurer l'état d'aujourd'hui ne fait aucun geste**, et ne se dit ni « restauré », ni une histoire abîmée.
#[test]
fn passe_31_restaurer_l_etat_present_le_dit() {
    let (mut app, _, etats) = trois_gestes("passe-31-present");
    let gestes = app.store.undo_depth();
    app.restaurer_le_geste(3);
    assert_eq!(dit(&app).as_deref(), Some(DEJA_LE_PRESENT));
    assert_eq!(ids(&app), etats[3]);
    assert_eq!(app.store.undo_depth(), gestes, "rien à défaire");
}

/// **Devant le passé, aucune barre de sélection** : ni à l'écran, pour une note choisie dans le passé, ni sous la main, pour
/// une note que le présent choisit pendant ce temps (une page qui arrive). Y entrer vide la sélection : on choisit après.
#[test]
fn passe_31_aucune_barre_de_selection_devant_le_passe() {
    use crate::ui::action_bar::{layout_action_bar, ActionBarClick};
    let (mut app, _, etats) = trois_gestes("passe-31-barres");
    app.store.set_selected_annotation_ids(vec!["n2".into()]);
    let (l, h) = app.taille_de_la_fenetre();
    let visible = app.ui.ecran_visible((l, h));
    let barre = layout_action_bar(
        &app.store,
        &app.renderer.typography,
        (visible, app.ui.scale_factor),
        app.ui.origine_du_groupe,
    );
    let boutons = barre.expect("la barre du présent").buttons;
    let supprimer = (boutons.iter()).find(|b| b.click == ActionBarClick::Delete);
    let (x, y, bl, bh) = supprimer.expect("son bouton").rect;
    let dessine = |app: &GlucoseApp| {
        let mut toile = tiny_skia::Pixmap::new(l as u32, h as u32).expect("une toile");
        let encre = (&app.renderer.typography, &app.renderer.theme);
        crate::ui::decision::poser_les_barres(&mut toile.as_mut(), app.vu(), &app.ui, encre);
        toile.data().iter().any(|&o| o != 0)
    };
    assert!(dessine(&app), "au présent, elle se voit");
    app.agir_dans_le_temps(TempsIntent::Voir(2));
    let passe = &mut app.disque.voyage.as_mut().expect("le passé").passe;
    passe.set_selected_annotation_ids(vec!["n2".into()]);
    assert_eq!(
        app.vu().compte_de_la_selection(),
        1,
        "choisie dans le passé"
    );
    assert!(!dessine(&app), "devant le passé, non");
    app.store.set_selected_annotation_ids(vec!["n2".into()]);
    let ici = PhysicalPosition::new(f64::from(x + bl / 2.0), f64::from(y + bh / 2.0));
    app.handle_cursor_moved(ici);
    app.handle_mouse_down(MouseButton::Left, l, h);
    app.handle_mouse_up(MouseButton::Left);
    assert_eq!(ids(&app), etats[3], "le présent garde sa note");
}

/// **Un lecteur ne restaure rien** : le document reste tel quel, et la phrase dit que c'est son code, pas l'histoire.
#[test]
fn passe_31_restaurer_a_un_lecteur_dit_pourquoi_pas() {
    let (mut app, _, etats) = trois_gestes("passe-31-lecteur");
    assert!(app.store.rejoindre("c9", false, 0));
    app.restaurer_le_geste(1);
    assert_eq!(ids(&app), etats[3]);
    let dit = dit(&app).unwrap_or_default();
    assert!(
        dit.contains("ne se restaure pas : ton code ne fait que regarder"),
        "{dit}"
    );
}

/// **Restaurer un état hors du monde le ramène, et le dit** (fiche 436) : l'histoire du fichier garde
/// le geste tel quel ; `Ctrl+Z` puis `Ctrl+Y` ne rendent que des places du monde.
#[test]
fn passe_31_restaurer_hors_du_monde_ramene_et_le_dit() {
    use glucose_core::monde::MONDE;
    use glucose_core::types::Annotation;
    let (mut app, _, _) = trois_gestes("passe-31-hors-du-monde");
    let b = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&b, Annotation::sticky("loin", 1e300, 0.0, "x"));
    image_suivante(&mut app);
    app.store.remove_annotations(&b, &["loin"]);
    image_suivante(&mut app);
    app.agir_dans_le_temps(TempsIntent::Voir(4));
    app.store.ramenes_au_monde.clear();
    app.agir_dans_le_temps(TempsIntent::Restaurer);
    assert_eq!(app.store.ramenes_au_monde.len(), 1, "dit");
    let place = |app: &GlucoseApp| {
        glucose_core::arrow::emprise(&app.store.project.boards[0], "loin").map(|r| r.left)
    };
    let la = place(&app).expect("le nœud est revenu");
    assert!(la > MONDE / 2.0 && la <= MONDE, "au bord : {la}");
    assert!(app.executer(Commande::Annuler));
    assert_eq!(place(&app), None);
    assert!(app.executer(Commande::Retablir));
    assert_eq!(place(&app), Some(la));
}

/// **`Ctrl+S` pendant le passé écrit le présent** : son contenu et sa vue (l'onglet actif, qui
/// n'existait pas au geste regardé). Le fichier relu sans fermer — un plantage après `Ctrl+S`.
#[test]
fn passe_31_ctrl_s_pendant_le_passe_ecrit_le_present() {
    let (mut app, chemin, _) = trois_gestes("passe-31-ctrl-s");
    let neuf = app.store.add_board("Plus tard");
    app.store.set_active_board_id(neuf.clone());
    image_suivante(&mut app);
    let present = ids(&app);
    app.agir_dans_le_temps(TempsIntent::Voir(1));
    app.save_project();
    let d = chemin.parent().expect("dossier").to_path_buf();
    drop(app);
    let relu = rouvrir(&d, &chemin);
    assert_eq!(ids(&relu), present, "le contenu relu est celui du présent");
    assert_eq!(
        relu.store.project.active_board_id, neuf,
        "la vue relue est celle du présent"
    );
}

/// Clique au centre de ce rectangle d'écran.
fn cliquer(app: &mut GlucoseApp, (x, y): (f32, f32)) {
    let (l, h) = app.taille_de_la_fenetre();
    app.handle_cursor_moved(PhysicalPosition::new(f64::from(x), f64::from(y)));
    app.handle_mouse_down(MouseButton::Left, l, h);
    app.handle_mouse_up(MouseButton::Left);
}

/// **Les panneaux et la bande, dans le passé** : « + » n'ajoute pas d'onglet, « Appliquer »
/// d'ORDONNER ne range rien — chacun le dit. Changer d'onglet, lui, se fait : c'est regarder.
#[test]
fn passe_31_la_bande_et_les_panneaux_ne_changent_rien() {
    let (mut app, _, _) = trois_gestes("passe-31-bande");
    app.agir_dans_le_temps(TempsIntent::Voir(1));
    let onglets = app.rangee_des_onglets();
    let plus = onglets
        .iter()
        .find(|o| o.bouton == crate::ui::onglets::Bouton::Plus)
        .expect("le « + »");
    cliquer(
        &mut app,
        (plus.x + plus.width / 2.0, plus.y + plus.height / 2.0),
    );
    assert_eq!(app.store.project.boards.len(), 1, "aucun onglet de plus");
    assert_eq!(dit(&app).as_deref(), Some(PASSE_INTOUCHABLE));
    app.ui.current_toast = None;
    let ranger = crate::dock::PanelClickResult::Reglage(crate::dock::Reglage::Trier);
    app.apply_panel_click(ranger);
    assert_eq!(
        dit(&app).as_deref(),
        Some(PASSE_INTOUCHABLE),
        "ORDONNER le dit"
    );
}

/// **`Ctrl+F` cherche dans ce qu'on voit** (la décision) : un nœud retiré au
/// présent se trouve dans le passé qui le montre ; revenu au présent, plus.
#[test]
fn passe_31_ctrl_f_cherche_dans_le_passe_regarde() {
    let (mut app, _, _) = trois_gestes("passe-31-chercher");
    app.store.select_annotation("n0".into(), false);
    assert!(app.executer(Commande::Supprimer));
    image_suivante(&mut app);
    assert!(app.chercher_dans_le_document("note 0").is_empty());
    app.agir_dans_le_temps(TempsIntent::Voir(1));
    assert_eq!(
        app.chercher_dans_le_document("note 0").len(),
        1,
        "le passé le montre"
    );
    app.agir_dans_le_temps(TempsIntent::Maintenant);
    assert!(
        app.chercher_dans_le_document("note 0").is_empty(),
        "le présent, plus"
    );
}

/// **On regarde le passé d'où l'on est** : la caméra du présent, que la main déplace, est celle
/// du passé à l'image suivante.
#[test]
fn passe_31_la_camera_du_passe_suit_le_present() {
    let (mut app, _, _) = trois_gestes("passe-31-camera");
    app.agir_dans_le_temps(TempsIntent::Voir(1));
    let board = app.store.project.active_board_id.clone();
    let mut vue = app.store.viewport();
    (vue.x, vue.y, vue.scale) = (-300.0, 120.0, 2.0);
    app.store.set_viewport(&board, vue);
    app.une_image_sans_fenetre((800, 600));
    assert_eq!(app.vu().viewport(), app.store.viewport());
}

/// **Un fichier déposé dans le passé** n'attend pas d'être posé, et on lit pourquoi. Le menu, lui, s'ouvre pour copier.
#[test]
fn passe_31_aucun_depot_dans_le_passe() {
    let (mut app, _, _) = trois_gestes("passe-31-menu");
    app.agir_dans_le_temps(TempsIntent::Voir(1));
    app.ui.current_toast = None;
    let depot = winit::event::WindowEvent::DroppedFile("/tmp/une-photo.png".into());
    app.evenement_de_la_main(&depot);
    assert!(app.depot.fichiers.is_empty(), "rien n'attend d'être posé");
    assert_eq!(dit(&app).as_deref(), Some(PASSE_INTOUCHABLE));
}

/// Ce que le dessin demandera pour ce Store : sa vue, et chaque nœud visible, à sa boîte — ce
/// qu'on confie au rendu, sans les lueurs ni ce que la main survole.
fn demande(app: &mut GlucoseApp, passe: bool) -> String {
    let store = if passe {
        crate::interactions::temps::vu(&app.store, &app.disque.voyage)
    } else {
        &app.store
    };
    let regard = crate::renderer::Regard::immobile();
    let header_h = app.ui.header_height();
    let (rangs, _) = app
        .renderer
        .visibles_de_l_image(store, (1440, 900), header_h, regard);
    let board = store.active_board().expect("un tableau");
    let noeuds: Vec<String> = (rangs.iter())
        .filter_map(|&r| glucose_core::quadtree::noeud_au_rang(board, r))
        .map(|n| format!("{} {:?}", n.id(), n.rect()))
        .collect();
    format!("{:?} {noeuds:?}", store.viewport())
}

/// **Le passé se dessine comme il s'est dessiné** (fiche 399 § 5, épreuve 5 ; la demande,
/// 9 h 09) : au geste 2, ce que le dessin demandait quand il était le présent — la vue, les mêmes
/// nœuds aux mêmes boîtes —, il le demande quand on le regarde dans le passé.
#[test]
fn passe_31_le_passe_se_dessine_comme_il_s_est_dessine() {
    let d = dossier("passe-31-dessin");
    let chemin = d.join("temps.glucose");
    let mut app = application(&d);
    app.save_to(chemin);
    for i in 0..2 {
        noter(&mut app, &format!("n{i}"), &format!("note {i}"));
        image_suivante(&mut app);
    }
    let au_geste_2 = demande(&mut app, false);
    noter(&mut app, "n2", "note 2");
    noter(
        &mut app,
        "n0",
        "note 0, récrite plus longue, sur deux lignes peut-être",
    );
    image_suivante(&mut app);
    assert_ne!(demande(&mut app, false), au_geste_2, "le présent a changé");
    app.basculer_la_machine();
    app.agir_dans_le_temps(TempsIntent::Voir(2));
    assert_eq!(demande(&mut app, true), au_geste_2);
}
