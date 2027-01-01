//! Le rail (fiche 55) : quand la barre part sur le côté, ce qu'il porte, et le doigt qui s'en
//! sert — jusqu'à la vraie souris, sur une fenêtre de la taille de son Redmi 9.

use super::*;
use crate::ui::{layout_topbar, TABS_HEIGHT};

/// Un téléphone : 720 × 1600 pixels, interface à 200 %.
const TELEPHONE: (f32, f32) = (720.0, 1600.0);

fn sur_petit_ecran() -> UiState {
    let mut ui = UiState::new();
    ui.scale_factor = 2.0;
    ui
}

/// **La mesure décide** : sur un téléphone debout, même les icônes seules ne tiennent pas, et la
/// barre part sur le côté ; dans une fenêtre de bureau, elle reste en haut.
#[test]
fn test_la_mesure_decide_barre_ou_rail() {
    let (typo, store) = (Typography::new(), Store::new("t"));
    let mut ui = sur_petit_ecran();
    decider(&mut ui, &typo, &store, TELEPHONE.0);
    assert!(ui.rail.actif, "un téléphone debout");
    let mut ui = UiState::new();
    decider(&mut ui, &typo, &store, 1440.0);
    assert!(!ui.rail.actif, "une fenêtre de bureau");
}

/// **Avec le rail, la bande n'a plus que les onglets** : tout ce qui se mesure sur elle — le
/// canevas, les clics — commence sous eux.
#[test]
fn test_avec_le_rail_la_bande_n_a_que_les_onglets() {
    let mut ui = sur_petit_ecran();
    ui.rail.actif = true;
    assert_eq!(ui.topbar_height(), 0.0);
    assert_eq!(ui.header_height(), TABS_HEIGHT * 2.0);
}

/// **Le rail porte exactement les boutons de la barre**, dans le même ordre, avec leur état : une
/// seule liste, deux mises en page. Puis « Réglages », que le mot GLUCOSE ouvre dans la barre.
#[test]
fn test_le_rail_porte_les_boutons_de_la_barre() {
    let typo = Typography::new();
    let mut ui = sur_petit_ecran();
    ui.rail = Rail {
        actif: true,
        ouvert: true,
    };
    let rail = layout_rail(&ui, &typo, TELEPHONE);
    let barre = layout_topbar(4000.0, &UiState::new(), &typo, 0);
    let actions = |b: &[TopbarButtonDef]| -> Vec<(UiAction, bool)> {
        b.iter().map(|b| (b.action.clone(), b.active)).collect()
    };
    let mut attendus = actions(&barre.buttons);
    attendus.push((UiAction::Reglages, false));
    assert_eq!(actions(&rail.boutons), attendus);
}

/// **Au doigt** : chaque case fait 48 points de côté au moins, et tout le panneau tient dans
/// l'écran — debout comme couché, où les colonnes se multiplient au lieu de déborder.
#[test]
fn test_chaque_case_fait_48_points_et_tout_tient() {
    let typo = Typography::new();
    let mut ui = sur_petit_ecran();
    ui.rail = Rail {
        actif: true,
        ouvert: true,
    };
    for (largeur, hauteur) in [TELEPHONE, (TELEPHONE.1, TELEPHONE.0)] {
        let rail = layout_rail(&ui, &typo, (largeur, hauteur));
        for b in &rail.boutons {
            assert!(b.w >= 48.0 * 2.0 && b.h >= 48.0 * 2.0, "{b:?}");
            assert!(
                b.x + b.w <= largeur && b.y + b.h <= hauteur,
                "{b:?} hors de {largeur} × {hauteur}"
            );
        }
        let (lx, ly, lw, lh) = rail.languette;
        assert!(lx + lw <= largeur && ly + lh <= hauteur && lh >= 48.0 * 2.0);
    }
}

/// **La languette déplie et replie ; un bouton agit, une seule fois, et replie** : l'aimant du
/// rail bascule comme celui de la barre, et le dit.
#[test]
fn test_la_languette_et_les_boutons() {
    let typo = Typography::new();
    let mut ui = sur_petit_ecran();
    ui.rail.actif = true;
    let (lx, ly, ..) = layout_rail(&ui, &typo, TELEPHONE).languette;
    assert_eq!(
        clic((lx + 1.0, ly + 1.0), TELEPHONE, &mut ui, &typo),
        Some(UiAction::Rien)
    );
    assert!(ui.rail.ouvert, "déplié");
    let rail = layout_rail(&ui, &typo, TELEPHONE);
    let aimant = rail
        .boutons
        .iter()
        .find(|b| b.action == UiAction::ToggleMagnet)
        .expect("l'aimant");
    let avant = ui.smart_align;
    let action = clic((aimant.x + 2.0, aimant.y + 2.0), TELEPHONE, &mut ui, &typo);
    assert_eq!(action, Some(UiAction::ToggleMagnet));
    assert_eq!(ui.smart_align, !avant, "basculé une fois");
    assert!(!ui.rail.ouvert, "un bouton choisi replie le panneau");
    assert_eq!(
        clic((600.0, 1000.0), TELEPHONE, &mut ui, &typo),
        None,
        "le canevas"
    );
}

/// L'image rendue à la taille d'un téléphone : elle décide le rail.
fn rendre(app: &mut crate::app::GlucoseApp) {
    use crate::params::{Pointer, SceneOverlay};
    let mut image = Pixmap::new(TELEPHONE.0 as u32, TELEPHONE.1 as u32).expect("une image");
    let overlay = SceneOverlay::sans_rien(&app.active_guides);
    app.renderer.render(
        &mut image.as_mut(),
        &app.store,
        &mut app.ui,
        overlay,
        Pointer { x: 0.0, y: 0.0 },
        crate::renderer::Regard::immobile(),
    );
}

fn appuyer(app: &mut crate::app::GlucoseApp, (x, y): (f32, f32)) {
    use winit::event::MouseButton;
    let ici = winit::dpi::PhysicalPosition::new(f64::from(x), f64::from(y));
    app.handle_cursor_moved(ici);
    app.handle_mouse_down(MouseButton::Left, TELEPHONE.0, TELEPHONE.1);
    app.handle_mouse_up(MouseButton::Left);
}

fn languette(app: &crate::app::GlucoseApp) -> (f32, f32) {
    let (x, y, ..) = layout_rail(&app.ui, &app.renderer.typography, TELEPHONE).languette;
    (x + 4.0, y + 4.0)
}

/// Déplie le rail, et prend l'outil Texte.
fn prendre_l_outil_texte(app: &mut crate::app::GlucoseApp) {
    let ici = languette(app);
    appuyer(app, ici);
    assert!(app.ui.rail.ouvert);
    rendre(app);
    let texte = layout_rail(&app.ui, &app.renderer.typography, TELEPHONE)
        .boutons
        .into_iter()
        .find(|b| b.action == UiAction::SelectTool(crate::ui::ActiveTool::Text))
        .expect("le bouton Texte");
    appuyer(app, (texte.x + 4.0, texte.y + 4.0));
    assert_eq!(app.ui.active_tool, crate::ui::ActiveTool::Text);
    assert!(!app.ui.rail.ouvert);
}

/// **À la vraie souris, sur une fenêtre d'un téléphone** : un appui sur la languette le déplie, un
/// appui sur le bouton Texte arme l'outil Texte.
#[test]
fn test_a_la_vraie_souris_sur_son_telephone() {
    let mut app = crate::app::GlucoseApp::new();
    app.ui.scale_factor = 2.0;
    rendre(&mut app);
    assert!(app.ui.rail.actif, "la barre est partie sur le côté");
    prendre_l_outil_texte(&mut app);
}

/// Un texte qui remplit l'écran, la languette posée dessus.
fn un_texte_sous_la_languette() -> crate::app::GlucoseApp {
    let mut app = crate::app::GlucoseApp::new();
    app.ui.scale_factor = 2.0;
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    let vue = glucose_core::types::Viewport {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };
    app.store.set_viewport(&board, vue);
    let mut long = glucose_core::types::Annotation::text("long", 0.0, 0.0, "déjà écrit");
    if let glucose_core::types::Annotation::Text { width, height, .. } = &mut long {
        (*width, *height) = (Some(600.0), Some(900.0));
    }
    app.store.add_annotation(&board, long);
    app.store.clear_selection();
    rendre(&mut app);
    app
}

/// **Le clic sur la languette reste à la languette** : le nœud qui passe dessous n'est pas choisi.
#[test]
fn saisie_364_la_languette_ne_touche_pas_ce_qui_est_dessous() {
    let mut app = un_texte_sous_la_languette();
    let ici = languette(&app);
    appuyer(&mut app, ici);
    assert!(app.ui.rail.ouvert);
    assert_eq!(app.store.compte_de_la_selection(), 0);
}

/// **Sa scène, au téléphone** (🐞 364) : il écrit dans un texte qui remplit l'écran, déplie le rail, prend l'outil Texte,
/// touche le vide. Le nœud neuf s'ouvre, et ce qu'il tapait est gardé.
#[test]
fn saisie_364_sa_scene_au_telephone_garde_le_long_texte() {
    use crate::interactions::text_edit::keys::Command;
    let mut app = un_texte_sous_la_languette();
    app.start_text_edit("long".into(), "déjà écrit".into());
    app.apply_text_command(Command::Insert(", et cinq minutes".into()), false);
    prendre_l_outil_texte(&mut app);
    let ouverte = app.editing_session.as_ref().map(|s| s.ann_id.clone());
    assert_eq!(ouverte.as_deref(), Some("long"), "rien n'a fermé la saisie");
    appuyer(&mut app, (TELEPHONE.0 / 2.0, TELEPHONE.1 * 0.7));
    let garde = app.editable_text_of("long");
    assert_eq!(garde.as_deref(), Some("déjà écrit, et cinq minutes"));
    let ouverte = app.editing_session.as_ref().map(|s| s.ann_id.clone());
    assert!(ouverte.is_some_and(|id| id != "long"), "le neuf est ouvert");
}

/// **Le rail se dessine une fois par changement** : deux images identiques, un seul dessin.
#[test]
fn test_le_rail_se_dessine_une_fois_par_changement() {
    let (typo, theme) = (Typography::new(), Theme::default());
    let mut ui = sur_petit_ecran();
    ui.rail = Rail {
        actif: true,
        ouvert: true,
    };
    let mut image = Pixmap::new(TELEPHONE.0 as u32, TELEPHONE.1 as u32).expect("une image");
    for _ in 0..3 {
        render_rail(&mut image.as_mut(), &mut ui, &typo, &theme);
    }
    assert_eq!(ui.rail_cache.as_ref().map(|c| c.dessins), Some(1));
    ui.active_tool = crate::ui::ActiveTool::Text;
    render_rail(&mut image.as_mut(), &mut ui, &typo, &theme);
    assert_eq!(
        ui.rail_cache.as_ref().map(|c| c.dessins),
        Some(2),
        "l'outil a changé"
    );
}

/// **Avec le rail, la bande ne porte plus aucun bouton de la barre** : posés au-dessus d'une
/// barre de hauteur nulle, ils mordraient sur les onglets, et le pointeur les y survolerait.
/// Là où le premier outil de la barre tomberait, le pointeur ne survole aucun bouton.
#[test]
fn test_avec_le_rail_la_bande_ne_porte_aucun_bouton() {
    let (typo, store) = (Typography::new(), Store::new("t"));
    let mut ui = sur_petit_ecran();
    ui.rail.actif = true;
    let premier = layout_topbar(TELEPHONE.0, &ui, &typo, 0).buttons[0].clone();
    let pointer = crate::params::Pointer {
        x: premier.x + 1.0,
        y: 1.0,
    };
    let survol = crate::ui::bande::survol_de_la_bande(&store, &ui, &typo, TELEPHONE.0, pointer);
    assert_eq!(survol.bouton(), None);
}

/// **Sur un téléphone, la toute première image est déjà au rail** — et la suivante lui est
/// identique. Décidé dans l'interface, le rail arrivait une image trop tard : la première
/// plaçait le canevas sous une barre qui n'existait plus à la seconde, 120 pixels plus bas.
#[test]
fn test_la_premiere_image_est_deja_au_rail() {
    let store = crate::bench::ouvert(Store::new("t"));
    let premiere = crate::bench::capture_with(&store, 720, 1600, |ui| ui.scale_factor = 2.0);
    let mut renderer = crate::renderer::Renderer::new();
    let mut ui = sur_petit_ecran();
    let une = crate::bench::render_frame(&mut renderer, &mut ui, &store, 720, 1600);
    assert!(ui.rail.actif, "le rail dès la première image");
    let deux = crate::bench::render_frame(&mut renderer, &mut ui, &store, 720, 1600);
    assert_eq!(une.data(), deux.data(), "la seconde image est la même");
    assert_eq!(une.encode_png().ok(), Some(premiere));
}

/// **Chaque icône a son nom, et aucun ne se répète** (fiche 58) : sur un téléphone, debout
/// comme couché, chaque case écrit le nom de son bouton — Ordonner, Storyboard et Preset, dont
/// les icônes se ressemblent, se lisent enfin.
#[test]
fn test_chaque_icone_a_son_nom_sur_son_telephone() {
    let typo = Typography::new();
    let mut ui = sur_petit_ecran();
    ui.rail = Rail {
        actif: true,
        ouvert: true,
    };
    for ecran in [TELEPHONE, (TELEPHONE.1, TELEPHONE.0)] {
        let rail = layout_rail(&ui, &typo, ecran);
        let noms: Vec<&str> = rail.boutons.iter().map(|b| b.label).collect();
        assert!(noms.iter().all(|n| !n.is_empty()), "{ecran:?} : {noms:?}");
        let distincts: std::collections::BTreeSet<&str> = noms.iter().copied().collect();
        assert_eq!(distincts.len(), noms.len(), "un nom se répète : {noms:?}");
        for b in &rail.boutons {
            let (w, _) = typo.measure_text(b.label, NOM * 2.0, Face::Regular);
            assert!(
                b.h + ENTRE * 2.0 + w <= b.w,
                "« {} » sort de sa case",
                b.label
            );
        }
        for nom in ["Ranger", "Trier", "Storyboard", "Planche d'images"] {
            assert!(noms.contains(&nom), "{nom} manque");
        }
    }
}

/// **Sans la place, les icônes seules** : une fenêtre trop étroite pour les noms garde des
/// cases carrées de 48 points, toutes à l'écran — aucun bouton n'est caché.
#[test]
fn test_sans_la_place_les_icones_seules() {
    let typo = Typography::new();
    let mut ui = sur_petit_ecran();
    ui.rail = Rail {
        actif: true,
        ouvert: true,
    };
    let etroit = (400.0, 1000.0);
    let rail = layout_rail(&ui, &typo, etroit);
    assert!(rail.boutons.iter().all(|b| b.label.is_empty()));
    for b in &rail.boutons {
        assert_eq!(b.w, CASE * 2.0, "carrée");
        assert!(b.x + b.w <= etroit.0 && b.y + b.h <= etroit.1, "{b:?}");
    }
}

/// **Sous la barre d'état, le fond de la bande** (BORD-1) : avec le rail, la bande garde la
/// hauteur de la barre d'état ; elle ne la peignait pas, et remplaçait l'image par du vide.
#[test]
fn test_avec_le_rail_la_barre_d_etat_a_son_fond() {
    let store = crate::bench::ouvert(Store::new("t"));
    let png = crate::bench::capture_with(&store, 720, 1600, |ui| {
        ui.scale_factor = 2.0;
        ui.marges.haut = 60.0;
    });
    let image = Pixmap::decode_png(&png).expect("une image");
    let fond = Theme::default().bg_header.to_color_u8();
    for x in [10, 360, 710] {
        let p = image.pixel(x, 30).expect("dedans");
        assert_eq!(
            (p.red(), p.green(), p.blue(), p.alpha()),
            (fond.red(), fond.green(), fond.blue(), 255),
            "le pixel ({x}, 30)"
        );
    }
}

/// **Colonne après colonne** : une liste se lit de haut en bas — « Déplacer la vue » sous
/// « Sélectionner », les outils ensemble.
#[test]
fn test_le_rail_se_lit_colonne_apres_colonne() {
    let typo = Typography::new();
    let mut ui = sur_petit_ecran();
    ui.rail = Rail {
        actif: true,
        ouvert: true,
    };
    let rail = layout_rail(&ui, &typo, TELEPHONE);
    let (premier, second) = (&rail.boutons[0], &rail.boutons[1]);
    assert_eq!(second.x, premier.x, "le second sous le premier");
    assert!(second.y > premier.y);
}

/// **Le rail se redessine quand ses noms paraissent ou s'en vont**, même si rien d'autre ne
/// bouge : une seule colonne, aux mêmes places, avec puis sans les noms.
#[test]
fn test_le_rail_se_redessine_quand_les_noms_changent() {
    let (typo, theme) = (Typography::new(), Theme::default());
    let mut ui = sur_petit_ecran();
    ui.rail = Rail {
        actif: true,
        ouvert: true,
    };
    let mut large = Pixmap::new(720, 2400).expect("une image");
    render_rail(&mut large.as_mut(), &mut ui, &typo, &theme);
    let mut etroite = Pixmap::new(380, 2400).expect("une image");
    let avec = layout_rail(&ui, &typo, (720.0, 2400.0));
    let sans = layout_rail(&ui, &typo, (380.0, 2400.0));
    assert!(!avec.boutons[0].label.is_empty() && sans.boutons[0].label.is_empty());
    assert_eq!(
        (avec.boutons[18].x, avec.boutons[18].y),
        (sans.boutons[18].x, sans.boutons[18].y),
        "une seule colonne, aux mêmes places"
    );
    render_rail(&mut etroite.as_mut(), &mut ui, &typo, &theme);
    assert_eq!(ui.rail_cache.as_ref().map(|c| c.dessins), Some(2));
}

/// **Le nom se dessine** à droite de son icône : des pixels clairs là où il s'écrit.
#[test]
fn test_le_nom_se_dessine_a_cote_de_l_icone() {
    let (typo, theme) = (Typography::new(), Theme::default());
    let mut ui = sur_petit_ecran();
    ui.rail = Rail {
        actif: true,
        ouvert: true,
    };
    let mut image = Pixmap::new(TELEPHONE.0 as u32, TELEPHONE.1 as u32).expect("une image");
    render_rail(&mut image.as_mut(), &mut ui, &typo, &theme);
    let rail = layout_rail(&ui, &typo, TELEPHONE);
    let b = &rail.boutons[2];
    let clairs = (b.x + b.h) as u32..(b.x + b.w) as u32;
    let allumes = clairs
        .flat_map(|x| (b.y as u32..(b.y + b.h) as u32).map(move |y| (x, y)))
        .filter(|&(x, y)| image.pixel(x, y).is_some_and(|p| p.red() > 100))
        .count();
    assert!(
        allumes > 30,
        "« {} » ne se voit pas : {allumes} pixels",
        b.label
    );
}
