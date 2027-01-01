//! RIDEAU-2 — passer de la membrane à ses rideaux, dans l'application (fiche 277).

use crate::app::GlucoseApp;
use crate::ui::rideaux::{places, Geste, Rideaux};
use glucose_core::types::{Annotation, MembraneMode};

const ECRAN: (u32, u32) = (1440, 900);

/// Un tableau, la membrane « M », et l'application en focus dessus.
pub(super) fn en_focus_sur_m() -> (GlucoseApp, String) {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    if let Some(board) = app.store.active_board_mut() {
        board.annotations.clear();
        board.images.clear();
    }
    app.store
        .add_annotation(&b, Annotation::membrane("M", 0.0, 0.0, 1000.0, 600.0));
    app.renderer.sync_spatial_index(&app.store);
    app.entrer_dans("M");
    app.suivre_le_focus(ECRAN);
    (app, b)
}

pub(super) fn gestes(app: &GlucoseApp) -> Vec<Geste> {
    (app.ui.rideaux.iter())
        .flat_map(|r: &Rideaux| r.languettes.iter().map(|(g, _)| g.clone()))
        .collect()
}

/// **Un clic, par le vrai chemin de la souris, au centre de la languette de ce geste.**
pub(super) fn cliquer(app: &mut GlucoseApp, geste: &Geste) {
    let ecran = (ECRAN.0 as f32, ECRAN.1 as f32);
    let i = gestes(app)
        .iter()
        .position(|g| g == geste)
        .expect("sa languette");
    let (x, y, w, h) = places(&app.ui, ecran)[i];
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(
        f64::from(x + w / 2.0),
        f64::from(y + h / 2.0),
    ));
    app.handle_mouse_down(winit::event::MouseButton::Left, ecran.0, ecran.1);
    app.handle_mouse_up(winit::event::MouseButton::Left);
    app.suivre_le_focus(ECRAN);
}

/// **En focus, « + » ; un clic crée un rideau et y glisse depuis la droite ; sa languette ramène
/// au focus de la membrane, comme Échap ; celle du rideau le rouvre.** Hors du focus, aucune
/// languette.
#[test]
fn rideau_2_creer_ouvrir_et_revenir_par_les_languettes() {
    let (mut app, porteur) = en_focus_sur_m();
    assert_eq!(app.focus.membrane(), Some("M"));
    assert_eq!(
        gestes(&app),
        vec![
            Geste::Creer,
            Geste::Mode(MembraneMode::Minimized),
            Geste::Mode(MembraneMode::Stretched)
        ],
        "sans rideau, « + » et les deux modes"
    );

    cliquer(&mut app, &Geste::Creer);
    let rideau = app.store.project.active_board_id.clone();
    assert_ne!(rideau, porteur, "l'écran est passé au rideau");
    assert_eq!(
        app.store.membrane_du_rideau(&rideau),
        Some((porteur.as_str(), "M"))
    );
    let vue = app.store.active_board().expect("le rideau").viewport;
    let cible = app.vol.cible().expect("le glissement vole");
    let largeur = f64::from(app.taille_de_la_fenetre().0);
    assert!(
        (vue.x - cible.x - largeur).abs() < 1e-6 && vue.y == cible.y,
        "la vue part décalée d'un écran vers la droite : {vue:?} vers {cible:?}"
    );
    assert_eq!(app.focus.membrane(), None, "dans le rideau, aucun focus");
    assert_eq!(
        gestes(&app),
        vec![Geste::Revenir],
        "dans le rideau, le retour"
    );

    cliquer(&mut app, &Geste::Revenir);
    assert_eq!(app.store.project.active_board_id, porteur);
    let vue = app.store.active_board().expect("le porteur").viewport;
    let cible = app.vol.cible().expect("le retour vole");
    assert!(
        cible.x - vue.x > largeur / 2.0,
        "la membrane revient depuis la gauche : {vue:?} vers {cible:?}"
    );
    assert_eq!(
        app.focus.membrane(),
        Some("M"),
        "de nouveau en focus sur sa membrane"
    );
    assert_eq!(
        gestes(&app),
        vec![
            Geste::Ouvrir(rideau.clone()),
            Geste::Creer,
            Geste::Mode(MembraneMode::Minimized),
            Geste::Mode(MembraneMode::Stretched)
        ]
    );
    assert!(
        !app.revenir_a_la_membrane(),
        "hors d'un rideau, Échap passe au focus"
    );

    cliquer(&mut app, &Geste::Ouvrir(rideau.clone()));
    assert_eq!(
        app.store.project.active_board_id, rideau,
        "la languette le rouvre"
    );
    let echap = winit::keyboard::Key::Named(winit::keyboard::NamedKey::Escape);
    app.handle_shortcut_input(&echap, winit::event::ElementState::Pressed);
    assert_eq!(
        (
            app.store.project.active_board_id.as_str(),
            app.focus.membrane()
        ),
        (porteur.as_str(), Some("M")),
        "Échap ramène du rideau au focus de sa membrane"
    );
    app.handle_shortcut_input(&echap, winit::event::ElementState::Pressed);
    assert_eq!(app.focus.membrane(), None, "puis Échap sort du focus");
    app.suivre_le_focus(ECRAN);
    assert!(gestes(&app).is_empty(), "hors du focus, aucune languette");
}

/// **Le rideau ouvert, la membrane est quittée tout de suite**, sans attendre l'image d'après : un second appui venu avant elle
/// en créait un autre.
#[test]
fn rideau_2_un_second_appui_avant_l_image_n_en_cree_pas_deux() {
    let (mut app, _) = en_focus_sur_m();
    app.creer_un_rideau();
    app.creer_un_rideau();
    assert_eq!(app.store.rideaux_de("M").len(), 1);
}

/// **Dans un rideau, le fil d'Ariane le dit** — et un clic sur le tableau de sa membrane y ramène
/// en focus sur elle, comme la languette.
#[test]
fn rideau_2_le_fil_d_ariane_ramene_au_focus() {
    let (mut app, porteur) = en_focus_sur_m();
    app.creer_un_rideau();
    app.suivre_le_focus(ECRAN);
    assert_eq!(app.store.folder_path().len(), 2, "le fil montre le rideau");
    let ecran = app.screen_frame(ECRAN.0 as f32, ECRAN.1 as f32);
    let typo = &app.renderer.typography;
    let coin = crate::ui::breadcrumb::coin(&app.ui);
    let segments = crate::ui::breadcrumb::layout_breadcrumb(&app.store, typo, coin, ecran.scale);
    let (x, y, w, h) = segments[0].rect;
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(
        f64::from(x + w / 2.0),
        f64::from(y + h / 2.0),
    ));
    app.handle_mouse_down(winit::event::MouseButton::Left, ecran.width, ecran.height);
    app.handle_mouse_up(winit::event::MouseButton::Left);
    assert_eq!(
        (
            app.store.project.active_board_id.as_str(),
            app.focus.membrane()
        ),
        (porteur.as_str(), Some("M")),
        "revenu en focus sur sa membrane"
    );
}

/// **« + » se défait d'un seul `Ctrl+Z`** — le rideau ET son tableau —, se refait, et le document
/// relu le porte (fiche 277, « reste à prouver » du 09/12). Par le vrai clic et les vraies
/// commandes d'annuler et de rétablir.
#[test]
fn rideau_3_plus_se_defait_d_un_seul_ctrl_z_se_refait_et_se_relit() {
    let (mut app, porteur) = en_focus_sur_m();
    cliquer(&mut app, &Geste::Creer);
    let rideau = app.store.project.active_board_id.clone();
    assert_ne!(rideau, porteur);

    app.annuler();
    assert!(
        app.store.rideaux_de("M").is_empty(),
        "un seul Ctrl+Z retire le rideau de sa membrane"
    );
    assert!(
        app.store.membrane_du_rideau(&rideau).is_none(),
        "…et son tableau"
    );
    assert_eq!(
        app.store.project.active_board_id, porteur,
        "on retombe sur le tableau de la membrane"
    );

    app.retablir();
    assert_eq!(app.store.rideaux_de("M").len(), 1, "refait : le rideau");
    assert!(app.store.membrane_du_rideau(&rideau).is_some());

    let (schema, octets) = glucose_core::persist::encode_document_au_plus_petit(&app.store.project);
    let relu = glucose_core::persist::decode_document_v(&octets, schema).expect("se relit");
    let mut lu = glucose_core::store::Store::new("Q");
    lu.load_project(relu);
    assert_eq!(lu.rideaux_de("M").len(), 1, "relancé : le rideau est là");
}

/// **Le Ctrl+Z du « + » ramène au focus de la membrane, même sur un second onglet** : le repli
/// « le premier tableau » ne doit pas passer pour le bon retour (`rideau_3` y était aveugle : sa
/// membrane était sur le premier) ; et l'on retrouve le focus d'où l'on avait créé le rideau.
#[test]
fn rideau_3_le_ctrl_z_ramene_au_tableau_de_la_membrane_meme_sur_un_second_onglet() {
    let mut app = GlucoseApp::new();
    let second = app.store.add_board("Second");
    app.store.set_active_board_id(&second);
    app.store
        .add_annotation(&second, Annotation::membrane("M", 0.0, 0.0, 1000.0, 600.0));
    app.renderer.sync_spatial_index(&app.store);
    app.entrer_dans("M");
    app.suivre_le_focus(ECRAN);
    assert_ne!(app.store.project.boards[0].id, second);
    cliquer(&mut app, &Geste::Creer);
    let rideau = app.store.project.active_board_id.clone();
    assert_ne!(rideau, second, "dans le rideau");
    app.annuler();
    assert_eq!(
        app.store.project.active_board_id, second,
        "sur l'onglet de M"
    );
    assert_eq!(
        app.focus.membrane(),
        Some("M"),
        "dans le focus de M, comme avant le « + »"
    );
    app.retablir();
    assert_eq!(
        app.store.project.active_board_id, rideau,
        "Ctrl+Y : de retour dans le rideau"
    );
    assert_eq!(app.focus.membrane(), None);
}

/// **BANDE-VIVANTE-6 — la bande reçoit les polices de la scène par le vrai chemin de l'image** :
/// la chrome se pose par deux chemins (processeur, carte graphique) ; le prêt doit partir d'un
/// point qu'ils ont en commun. Mesuré : le second rendu relisait les polices (46 ms) parce que
/// le prêt n'était posé que sur l'un d'eux.
#[test]
fn bande_vivante_6_la_scene_prete_ses_polices_a_chaque_image() {
    let (mut app, _porteur) = en_focus_sur_m();
    cliquer(&mut app, &Geste::Creer);
    assert!(
        app.ui.bande_vivante.polices_pretees().is_none(),
        "rien avant une image"
    );
    app.peindre_ce_qui_a_change(ECRAN, true);
    let pretees = app.ui.bande_vivante.polices_pretees().expect("prêtées");
    assert!(
        pretees.sont_les_memes(&app.renderer.polices_a_partager()),
        "ce sont celles de la scène"
    );
}

/// **BANDE-VIVANTE-7 — 🐞 68 : une image collée dans un rideau se lit dans la bande.** Le collage
/// promet ses octets aux objets du document dès le geste ; le second rendu, qui lit les mêmes
/// objets (le prêt part de l'image, voir BANDE-VIVANTE-6), la décode comme la scène. Sans ce
/// prêt, la bande gardait pour toujours un cadre « Image [img-paste-…] ».
#[test]
fn bande_vivante_7_une_image_collee_se_lit_dans_la_bande() {
    let (mut app, _porteur) = en_focus_sur_m();
    cliquer(&mut app, &Geste::Creer);
    let rideau = app.store.project.active_board_id.clone();
    let pixels = crate::plateforme::selection::Pixels {
        width: 8,
        height: 8,
        bytes: vec![200; 8 * 8 * 4],
    };
    app.coller_image(
        &rideau,
        crate::plateforme::selection::Image::Pixels(pixels),
        (10.0, 10.0),
    );
    let src = app
        .store
        .board(&rideau)
        .and_then(|b| b.images.first())
        .and_then(|i| i.src.clone())
        .expect("l'image collée");
    assert!(app.revenir_a_la_membrane());
    app.suivre_le_focus(ECRAN);
    app.peindre_ce_qui_a_change(ECRAN, true);
    let theme = crate::theme::Theme::dark();
    let ecran = (ECRAN.0 as f32, ECRAN.1 as f32);
    // **On attend la fin du décodage, pas une durée** (🐞, courses 48542507198 et 48549529392, Linux x64
    // seul) : chaque tour peint (c'est lui qui demande le décodage), attend le chantier rentré, et
    // regarde. Un décodage pas encore parti (le fil ne s'est pas encore réveillé sur une machine
    // chargée) ne se voit pas « en route » : le premier correctif, qui comptait vingt tours, les
    // brûlait en une microseconde. Il n'y a donc **plus de nombre de tours** : seul un garde-fou
    // contre un fil perdu (60 s, comme `attendre_le_chantier`) borne la boucle ; la fin normale est
    // la lecture de la pyramide, quelques millisecondes.
    let debut = std::time::Instant::now();
    // Ses photos à elle réveillent la boucle : la scène, qui n'en attend aucune, ne le ferait pas.
    crate::ui::bande_vivante::peindre(&mut app.ui, &app.store, &theme, ecran);
    app.renderer.magasin.attendre_le_chantier();
    while !app.ui.bande_vivante.atelier().is_some_and(|a| a.du_neuf()) {
        assert!(debut.elapsed().as_secs() < 60, "la bande ne décode rien");
        std::thread::yield_now();
    }
    let _ = app.provenance.de_l_image();
    let _ = app.prochain_reveil();
    let pour_une_photo = crate::app::reveil::Raison::Decodage.bit();
    assert!(
        app.provenance.de_l_image() & pour_une_photo != 0,
        "la bande demande l'image de sa photo"
    );
    let mut lue = false;
    while !lue && debut.elapsed() < std::time::Duration::from_secs(60) {
        crate::ui::bande_vivante::peindre(&mut app.ui, &app.store, &theme, ecran);
        if let Some(rendu) = app.ui.bande_vivante.rendu_mut() {
            rendu.magasin.attendre_le_chantier();
            lue = rendu.magasin.pyramide(&src).is_some();
        }
        std::thread::yield_now();
    }
    assert!(lue, "la bande a décodé l'image collée");
}

/// **Un clic sur la languette d'un mode change le mode de la membrane du focus, et `Ctrl+Z` le
/// rend** (fiche 278) ; la languette enfoncée suit le mode.
#[test]
fn rideau_mode_1_la_languette_change_le_mode_et_s_annule() {
    let (mut app, _porteur) = en_focus_sur_m();
    let avant = app.store.mode_de("M");
    cliquer(&mut app, &Geste::Mode(MembraneMode::Minimized));
    assert_eq!(app.store.mode_de("M"), Some(MembraneMode::Minimized));
    assert_eq!(
        app.ui.rideaux.as_ref().and_then(|r| r.mode),
        Some(MembraneMode::Minimized),
        "la languette enfoncée suit"
    );
    cliquer(&mut app, &Geste::Mode(MembraneMode::Stretched));
    assert_eq!(app.store.mode_de("M"), Some(MembraneMode::Stretched));
    assert!(app.store.undo());
    assert!(app.store.undo());
    assert_eq!(
        app.store.mode_de("M"),
        avant,
        "deux Ctrl+Z, le mode d'avant"
    );
}

/// **Étirer, c'est pousser** (fiche 278) : le clic sur « étirer » d'une membrane dont un
/// contenu dépasse la fait grandir pour le contenir ; le voisin qu'elle rencontre s'écarte et
/// glisse ; un seul `Ctrl+Z` rend le mode, la boîte et la place du voisin.
#[test]
fn rideau_mode_3_etirer_pousse_le_voisin_et_s_annule_d_un_coup() {
    let (mut app, b) = en_focus_sur_m();
    let mut dedans = Annotation::text("dedans", 500.0, 400.0, "Un contenu qui dépasse");
    if let Annotation::Text { width, height, .. } = &mut dedans {
        (*width, *height) = (Some(700.0), Some(100.0));
    }
    dedans.set_membrane_id(Some("M".into()));
    let mut voisin = Annotation::text("voisin", 1050.0, 50.0, "Voisin");
    if let Annotation::Text { width, height, .. } = &mut voisin {
        (*width, *height) = (Some(100.0), Some(50.0));
    }
    app.store.add_annotation(&b, dedans);
    app.store.add_annotation(&b, voisin);
    app.renderer.sync_spatial_index(&app.store);
    let boite = |app: &GlucoseApp, id: &str| {
        app.store
            .project
            .annotation(&b, id)
            .and_then(Annotation::rect)
            .expect("une boîte")
    };
    let (m0, v0) = (boite(&app, "M"), boite(&app, "voisin"));
    cliquer(&mut app, &Geste::Mode(MembraneMode::Stretched));
    let (m1, v1) = (boite(&app, "M"), boite(&app, "voisin"));
    assert_eq!(app.store.mode_de("M"), Some(MembraneMode::Stretched));
    assert!(m1.right() >= 1200.0, "elle contient son contenu : {m1:?}");
    assert!(
        v1.left >= m1.right(),
        "le voisin est poussé hors d'elle : {m1:?} {v1:?}"
    );
    assert!(
        app.renderer.glissements.ids().any(|i| i == "voisin"),
        "le voisin glisse"
    );
    assert!(app.store.undo());
    assert_eq!(app.store.mode_de("M"), Some(MembraneMode::Classic));
    assert_eq!(boite(&app, "M"), m0, "un seul Ctrl+Z rend la boîte");
    assert_eq!(boite(&app, "voisin"), v0, "…et la place du voisin");
}

/// **🐞 86 et 109 — le bord de la bande suit la main au pixel près, et se voit à chaque pas** (« elle saute par
/// paliers, 1/4, 1/10 »), entre 1/20 et 1/2 ; la taille lâchée est retenue, exactement.
#[test]
fn rideau_86_le_bord_suit_la_main_au_pixel_pres_et_la_taille_lachee_est_retenue() {
    let (mut app, _) = en_focus_sur_m();
    app.creer_un_rideau();
    app.revenir_a_la_membrane();
    app.suivre_le_focus(ECRAN);
    let (largeur, _) = app.taille_de_la_fenetre();
    app.ui.bande_tenue = true;
    let mut vues = Vec::new();
    // De quelques pixels en quelques pixels, de 1/20 à 1/2 de la fenêtre.
    for pas in 0..40 {
        let x = largeur * 0.5 + 3.0 * pas as f32;
        app.prendre_la_demande_de_sonde();
        app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(f64::from(x), 300.0));
        // 🐞 109 : chaque pas demande son image — sans elle, la bande ne se voyait qu'au relâché.
        assert!(
            app.prendre_la_demande_de_sonde(),
            "pas {pas} : la bande tirée demande une image"
        );
        // Le document change pendant qu'on tire (un autre appareil, une écriture) : la bande tenue
        // ne revient pas à la part du noyau.
        if pas % 7 == 3 {
            let b = app.store.project.active_board_id.clone();
            app.store.add_annotation(
                &b,
                Annotation::membrane(format!("v{pas}"), 0.0, 0.0, 9.0, 9.0),
            );
        }
        app.suivre_le_focus(ECRAN);
        let part = app.ui.rideaux.as_ref().expect("la bande").part;
        let voulue = ((largeur - x) / largeur).clamp(0.05, 0.5);
        assert!(
            (part - voulue).abs() < 1e-6,
            "pas {pas} : la part {part} doit suivre la main ({voulue})"
        );
        vues.push(part);
    }
    assert!(
        vues.windows(2).all(|w| w[1] < w[0]),
        "chaque pixel de plus se voit : {vues:?}"
    );
    let lachee = *vues.last().unwrap();
    assert!(app.relacher_la_bande());
    app.suivre_le_focus(ECRAN);
    let retenue = app.ui.rideaux.as_ref().expect("la bande").part;
    assert!(
        (retenue - lachee).abs() < 1e-6,
        "la taille lâchée est retenue : {retenue} contre {lachee}"
    );
}

#[path = "largeur_tests.rs"]
mod largeur;

/// **🐞 85 — la bulle paraît sans attendre un autre geste** : la souris qui arrive sur une
/// languette, ou qui la quitte, demande une image sondée ; celle qui bouge sur la même, ou
/// ailleurs, n'en demande pas.
#[test]
fn rideau_85_entrer_sur_une_languette_demande_une_image() {
    let (mut app, _) = en_focus_sur_m();
    let (x, y, w, h) = places(&app.ui, (ECRAN.0 as f32, ECRAN.1 as f32))[0];
    let aller = |app: &mut GlucoseApp, px: f32, py: f32| {
        app.sonde_demandee.set(false);
        app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(
            f64::from(px),
            f64::from(py),
        ));
        app.sonde_demandee.get()
    };
    assert!(!aller(&mut app, 20.0, 20.0), "ailleurs, rien");
    assert!(!aller(&mut app, 30.0, 20.0), "ailleurs encore, rien");
    assert!(
        aller(&mut app, x + w / 2.0, y + h / 2.0),
        "sur la languette"
    );
    assert!(
        !aller(&mut app, x + w / 2.0 + 1.0, y + h / 2.0),
        "sur la même"
    );
    assert!(aller(&mut app, 20.0, 20.0), "elle la quitte");
}

/// 🐞 88 : **deux rideaux, deux onglets en haut de la bande ; un clic sur le second le montre dans
/// la bande sans quitter le focus ; un clic ailleurs dans la bande ouvre celui qu'elle montre.**
#[test]
fn rideau_88_un_onglet_par_rideau_montre_celui_qu_on_choisit() {
    use crate::ui::rideaux::onglets;
    use glucose_core::curtain_model::CurtainOwner;
    let (mut app, porteur) = en_focus_sur_m();
    let rideau = |app: &mut GlucoseApp, nom: &str, couleur: &str| {
        let qui = CurtainOwner {
            id: nom.into(),
            name: nom.into(),
            color: couleur.into(),
        };
        (app.store.creer_un_rideau("M", qui, 0)).expect("un rideau")
    };
    let (lina, paul) = (
        rideau(&mut app, "Lina", "#e04030"),
        rideau(&mut app, "Paul", "#3050e0"),
    );
    // Deux rideaux partagés : ceux des autres ne se montrent qu'ainsi (🐞 145).
    for b in &mut app.store.project.boards {
        for a in &mut b.annotations {
            if let Annotation::Membrane { curtains, .. } = a {
                for c in curtains {
                    c.visibility = glucose_core::types::CurtainVisibility::Shared;
                }
            }
        }
    }
    app.store.bump_version();
    app.suivre_le_focus(ECRAN);
    let ecran = (ECRAN.0 as f32, ECRAN.1 as f32);
    let montre = |app: &GlucoseApp| app.ui.rideaux.as_ref().and_then(|r| r.tableau.clone());
    let r = app.ui.rideaux.clone().expect("la bande");
    let noms: Vec<_> = r.onglets.iter().map(|o| o.1.as_str()).collect();
    let attendus = ["Lina · montré", "Paul · montré"];
    assert_eq!(noms, attendus, "un onglet par rideau, à son nom");
    assert_eq!(
        montre(&app),
        Some((lina.clone(), None)),
        "le premier d'abord"
    );
    let clic = |app: &mut GlucoseApp, (x, y): (f32, f32)| {
        app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(
            f64::from(x),
            f64::from(y),
        ));
        app.handle_mouse_down(winit::event::MouseButton::Left, ecran.0, ecran.1);
        app.handle_mouse_up(winit::event::MouseButton::Left);
        app.suivre_le_focus(ECRAN);
    };
    let (x, y, w, h) = onglets::places(&app.ui, ecran)[1];
    clic(&mut app, (x + w / 2.0, y + h / 2.0));
    assert_eq!(
        montre(&app),
        Some((paul.clone(), None)),
        "l'onglet montre Paul"
    );
    assert_eq!(
        app.ui
            .rideaux
            .as_ref()
            .and_then(|r| r.autre.clone())
            .map(|a| a.0),
        Some("rideau de Paul · montré".into())
    );
    assert_eq!(app.store.project.active_board_id, porteur, "sans quitter");
    assert_eq!(app.focus.membrane(), Some("M"));
    let (zx, zy, zw, zh) = crate::ui::bande_vivante::zone(&app.ui, ecran).expect("la zone");
    assert!(zy >= y + h, "l'autre espace commence sous les onglets");
    clic(&mut app, (zx + zw / 2.0, zy + zh / 2.0));
    assert_eq!(
        app.store.project.active_board_id, paul,
        "la bande ouvre le rideau qu'elle montre"
    );
}

/// 🐞 88 : deux rideaux du même propriétaire ont deux onglets qu'on distingue.
#[test]
fn rideau_88_deux_rideaux_du_meme_nom_se_distinguent() {
    let r = |t: &str, n: &str| (t.to_string(), n.to_string(), None);
    let noms: Vec<_> =
        crate::ui::rideaux::onglets::nommer(vec![r("a", "Lina"), r("b", "Paul"), r("c", "Lina")])
            .into_iter()
            .map(|o| o.1)
            .collect();
    assert_eq!(noms, ["Lina", "Paul", "Lina · 2"]);
}

/// **🐞 126 — Échap pendant un glisser le rend, et rien d'autre** : dans un
/// rideau, une image saisie et menée plus loin ; Échap la rend à sa place, arrête le glisser,
/// garde la sélection et le même tableau — avant, rien ne l'y branchait : Échap remontait au
/// focus de la membrane, l'image encore dans la main.
#[test]
fn bug_126_echap_pendant_un_glisser_rend_l_image_et_reste_dans_le_rideau() {
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    let (mut app, _porteur) = en_focus_sur_m();
    cliquer(&mut app, &Geste::Creer);
    let rideau = app.store.project.active_board_id.clone();
    let pixels = crate::plateforme::selection::Pixels {
        width: 400,
        height: 300,
        bytes: vec![200; 400 * 300 * 4],
    };
    app.coller_image(
        &rideau,
        crate::plateforme::selection::Image::Pixels(pixels),
        (300.0, 200.0),
    );
    app.renderer.sync_spatial_index(&app.store);
    let place = |app: &GlucoseApp| {
        let i = app.store.board(&rideau).and_then(|b| b.images.first());
        let i = i.expect("l'image");
        (i.id.clone(), i.x, i.y, i.width, i.height)
    };
    // Une image se pose par son centre (`rotate::place`) : (x, y) est le milieu de sa boîte.
    let (id, x, y, _, _) = place(&app);
    // Le rideau a fini d'entrer par la droite.
    let cible = app.vol.cible().expect("le rideau glisse");
    app.store.set_viewport(&rideau, cible);
    app.vol.poser();

    let vp = app.store.viewport();
    let (sx, sy) = vp.vers_l_ecran((x, y));
    app.handle_cursor_moved(PhysicalPosition::new(sx, sy));
    app.handle_mouse_down(MouseButton::Left, ECRAN.0 as f32, ECRAN.1 as f32);
    for pas in [20.0, 60.0, 120.0] {
        app.handle_cursor_moved(PhysicalPosition::new(sx + pas, sy + pas / 2.0));
    }
    assert!(app.is_dragging_item, "le glisser a commencé");
    assert_ne!(
        (place(&app).1, place(&app).2),
        (x, y),
        "l'image a suivi la main"
    );

    app.escape_gesture();
    assert!(!app.is_dragging_item, "Échap arrête le glisser");
    assert_eq!(app.store.project.active_board_id, rideau, "le même tableau");
    assert_eq!((place(&app).1, place(&app).2), (x, y), "l'image à sa place");
    assert!(
        app.store.selected_image_ids.contains(id.as_str()),
        "la sélection gardée"
    );
    app.handle_cursor_moved(PhysicalPosition::new(sx + 200.0, sy + 100.0));
    app.handle_mouse_up(MouseButton::Left);
    assert_eq!(
        (place(&app).1, place(&app).2),
        (x, y),
        "la main qui continue ne la reprend pas"
    );
}

/// **Le glissement suit le mouvement que Glucose a adopté**, pas le réglage du système : un
/// focus le relit pour tout le processus (🐞 134, fiche 368).
#[test]
fn rideau_2_le_glissement_suit_le_mouvement_adopte() {
    let (mut app, _) = en_focus_sur_m();
    app.adopter_le_mouvement(true);
    assert_eq!(app.decaler_la_vue(100.0), None, "réduit : aucun glissement");
    app.adopter_le_mouvement(false);
    assert!(app.decaler_la_vue(100.0).is_some(), "puis il glisse");
}

/// **Le rideau qu'on crée se montre** (🐞 145) : il est à celui que le noyau reconnaît pour ses
/// rideaux, même si le fichier de l'identité dit un autre nom depuis (un autre Glucose l'a
/// récrit) — sinon la languette dirait un autre nom que le sien.
#[test]
fn rideau_145_le_rideau_cree_se_montre() {
    let (mut app, porteur) = en_focus_sur_m();
    app.store.proprietaire = Some("Pas le nom du fichier".into());
    cliquer(&mut app, &Geste::Creer);
    assert_ne!(app.store.project.active_board_id, porteur);
    let montres = app.store.rideaux_montrables("M");
    assert_eq!(montres.len(), 1);
    assert_eq!(montres[0].owner_id, "Pas le nom du fichier");
}
