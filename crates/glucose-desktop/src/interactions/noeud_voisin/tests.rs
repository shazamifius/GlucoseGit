//! D'UN NŒUD À L'AUTRE par la vraie touche (fiche 538) : `Tab` et `Maj+Tab`, la vue qui suit, et tout
//! ce qui garde son `Tab` d'avant.

use super::*;
use crate::commandes::palette::{trouvees_pour, But};
use crate::commandes::{clavier_de_glucose, Commande};
use crate::interactions::shortcuts::Frappe;
use glucose_core::raccourcis::{Accord, Clavier, Couche};
use glucose_core::types::{Annotation, BoardImage};
use winit::keyboard::{Key, ModifiersState, NamedKey};

const SUIVANT: Commande = Commande::NoeudVoisin(Voisine::Suivante);
const PRECEDENT: Commande = Commande::NoeudVoisin(Voisine::Precedente);

/// Un tableau vide, vu à l'échelle 1, rien à défaire.
fn vide() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.ui.current_toast = None;
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    app.store.clear_selection();
    app.store.journal.clear();
    regarder(&mut app, (0.0, 0.0), 1.0);
    app
}

/// Pose la vue : le point `coin` du monde au coin de l'écran, à cette échelle.
fn regarder(app: &mut GlucoseApp, coin: (f64, f64), scale: f64) {
    app.vol.poser();
    let tableau = app.store.project.active_board_id.clone();
    let (x, y) = (-coin.0 * scale, -coin.1 * scale);
    app.store.set_viewport(&tableau, Viewport { x, y, scale });
}

fn poser(app: &mut GlucoseApp, a: Annotation) {
    let tableau = app.store.project.active_board_id.clone();
    app.store.add_annotation(&tableau, a);
    app.store.clear_selection();
}

fn poser_une_image(app: &mut GlucoseApp, id: &str, (x, y): (f64, f64), cote: f64) {
    let tableau = app.store.project.active_board_id.clone();
    app.store
        .add_image(&tableau, BoardImage::new(id, x, y, cote, cote));
    app.store.clear_selection();
}

/// « haut », la membrane « m » et son post-it « dedans », « bas » : tous à l'écran. « loin » : une
/// image, à cinq mille unités. Et une flèche.
fn scene() -> GlucoseApp {
    let mut app = vide();
    poser(&mut app, Annotation::text("bas", 100.0, 700.0, "en bas"));
    poser(
        &mut app,
        Annotation::membrane("m", 100.0, 300.0, 500.0, 300.0),
    );
    poser(
        &mut app,
        Annotation::sticky("dedans", 150.0, 400.0, "dedans"),
    );
    poser(&mut app, Annotation::text("haut", 100.0, 200.0, "en haut"));
    poser(&mut app, Annotation::arrow("f", 700.0, 200.0, 900.0, 700.0));
    poser_une_image(&mut app, "loin", (5000.0, 5000.0), 400.0);
    app.store.journal.clear();
    app
}

/// Presse `Tab`, ou `Maj+Tab`, par la porte de la fenêtre.
fn tab(app: &mut GlucoseApp, arriere: bool) {
    app.modifiers = if arriere {
        ModifiersState::SHIFT
    } else {
        ModifiersState::empty()
    };
    let touche = Key::Named(NamedKey::Tab);
    app.frapper(&Frappe {
        logique: &touche,
        raccourci: touche.clone(),
        appuyee: true,
        texte: Some("\t"),
        repetee: false,
    });
    app.modifiers = ModifiersState::empty();
}

fn choix(app: &GlucoseApp) -> Vec<String> {
    let s = &app.store;
    (s.selected_image_ids.iter())
        .chain(s.selected_annotation_ids.iter())
        .chain(s.selected_folder_ids.iter())
        .cloned()
        .collect()
}

/// Ce nœud tient-il tout entier sous le bandeau, dans la vue où l'on va ?
fn arrive_a_l_ecran(app: &GlucoseApp, id: &str) -> bool {
    let vue = app.vol.cible().unwrap_or_else(|| app.store.viewport());
    let board = app.store.active_board().expect("un tableau");
    let boite = vue.boite_a_l_ecran(glucose_core::arrow::node_rect(board, id).expect("là"));
    let (l, h) = app.taille_de_la_fenetre();
    let haut = f64::from(app.ui.header_height());
    Rect::new(0.0, haut, f64::from(l), f64::from(h) - haut).contains_rect(boite)
}

/// **`Tab` suit l'arbre, `Maj+Tab` le remonte**, un seul nœud choisi à la fois ; la vue ne bouge que
/// pour celui qui n'est pas à l'écran. Rien ne s'écrit : ni pas à annuler, ni document à enregistrer.
#[test]
fn noeud_voisin_tab_suit_l_arbre_et_maj_tab_le_remonte() {
    let mut app = scene();
    let version = app.store.version;
    for id in ["haut", "m", "dedans", "bas"] {
        tab(&mut app, false);
        assert_eq!(choix(&app), [id]);
        assert!(
            !app.vol.en_cours(),
            "« {id} » est à l'écran : rien ne bouge"
        );
    }
    tab(&mut app, false);
    assert_eq!(choix(&app), ["loin"]);
    assert!(app.vol.en_cours(), "la vue suit");
    assert!(arrive_a_l_ecran(&app, "loin"));
    // Pressé avant que la vue soit partie : « bas » est encore à l'écran, mais n'y sera plus.
    tab(&mut app, true);
    assert_eq!(choix(&app), ["bas"]);
    assert!(arrive_a_l_ecran(&app, "bas"), "la vue revient");
    for id in ["dedans", "m", "haut", "loin", "bas"] {
        tab(&mut app, true);
        assert_eq!(choix(&app), [id], "au bout, l'autre bout");
        assert!(arrive_a_l_ecran(&app, id), "{id}");
    }
    assert_eq!(app.store.version, version, "le document n'a pas bougé");
    assert!(!app.store.can_undo());
}

/// **Rien de choisi, on part de ce qu'on regarde**, pas du début du tableau.
#[test]
fn noeud_voisin_part_de_ce_qu_on_regarde() {
    let mut app = scene();
    poser_une_image(&mut app, "plus-loin", (5500.0, 5000.0), 400.0);
    for (arriere, attendu) in [(false, "loin"), (true, "plus-loin")] {
        app.store.clear_selection();
        regarder(&mut app, (4600.0, 4600.0), 1.0);
        tab(&mut app, arriere);
        assert_eq!(choix(&app), [attendu]);
        assert!(!app.vol.en_cours());
    }
}

/// **L'échelle choisie se garde**, plus grande ou plus petite ; un nœud trop petit pour que son
/// anneau se voie se montre à sa taille de lecture, un nœud plus grand que l'écran tout entier.
#[test]
fn noeud_voisin_garde_l_echelle_tant_que_l_anneau_se_voit() {
    let vers = |echelle: f64, cote: f64| {
        let mut app = vide();
        poser_une_image(&mut app, "i", (9000.0, 9000.0), cote);
        regarder(&mut app, (0.0, 0.0), echelle);
        tab(&mut app, false);
        assert_eq!(choix(&app), ["i"]);
        assert!(arrive_a_l_ecran(&app, "i"), "{echelle} {cote}");
        app.vol.cible().expect("la vue suit").scale
    };
    assert_eq!(vers(0.5, 200.0), 0.5);
    assert_eq!(
        vers(3.0, 200.0),
        3.0,
        "qui a grossi pour lire ne le perd pas"
    );
    assert_eq!(
        vers(0.03, 200.0),
        1.0,
        "six pixels : son anneau ne se verrait pas"
    );
    let grand = vers(1.0, 4000.0);
    assert!(grand < 0.25, "il tient dans l'écran : {grand}");

    // Le même trop petit, sous les yeux : la vue y va aussi.
    let mut app = vide();
    poser_une_image(&mut app, "i", (9000.0, 9000.0), 200.0);
    regarder(&mut app, (0.0, 0.0), 0.05);
    assert!(arrive_a_l_ecran(&app, "i"));
    tab(&mut app, false);
    assert_eq!(app.vol.cible().expect("la vue suit").scale, 1.0);
}

/// **Un tableau vide n'offre rien** ; un seul nœud, déjà choisi sous les yeux, non plus — perdu de
/// vue, la touche y ramène. Un geste ouvert garde ce qu'il tient.
#[test]
fn noeud_voisin_ne_s_offre_que_s_il_y_a_ou_aller() {
    let mut app = vide();
    let offerte = |app: &GlucoseApp| [SUIVANT, PRECEDENT].map(|c| app.s_applique(c));
    assert_eq!(offerte(&app), [false, false], "vide");
    tab(&mut app, false);
    assert!(choix(&app).is_empty() && !app.vol.en_cours());

    poser(&mut app, Annotation::text("seul", 100.0, 200.0, "seul"));
    assert_eq!(offerte(&app), [true, true]);
    tab(&mut app, false);
    assert_eq!(choix(&app), ["seul"]);
    assert_eq!(offerte(&app), [false, false], "déjà là");
    regarder(&mut app, (5000.0, 5000.0), 1.0);
    assert_eq!(offerte(&app), [true, true]);
    tab(&mut app, false);
    assert!(arrive_a_l_ecran(&app, "seul"));

    let mut app = scene();
    app.store.begin_live_edit();
    assert_eq!(offerte(&app), [false, false], "la main tient quelque chose");
    app.store.end_live_edit();
    assert_eq!(offerte(&app), [true, true]);
}

/// **Ce qui prenait `Tab` le garde** : le texte qu'on écrit, une question ouverte. Le choix ne change
/// pas dessous.
#[test]
fn noeud_voisin_laisse_tab_au_texte_et_aux_questions() {
    let mut app = scene();
    app.start_text_edit("haut".into(), "en haut".into());
    let avant = choix(&app);
    for arriere in [false, true] {
        tab(&mut app, arriere);
        assert!(app.editing_session.is_some(), "on écrit encore");
        assert_eq!(choix(&app), avant);
    }

    let mut app = scene();
    app.ouvrir_la_palette(But::Lancer);
    for arriere in [false, true] {
        tab(&mut app, arriere);
        assert!(app.ui.question.is_some(), "la palette reste");
        assert!(choix(&app).is_empty());
    }
}

/// **Un nom qu'on tape garde `Tab`** : un onglet, un jalon, un domaine. Le champ reste ouvert, le choix et la vue ne bougent pas.
#[test]
fn noeud_voisin_laisse_tab_aux_noms_qu_on_tape() {
    use crate::dock::domains::DomainRename;
    use crate::interactions::text_entry::TextEntry;
    let ouvert: [fn(&GlucoseApp) -> bool; 3] = [
        |a| a.ui.onglets.renomme.is_some(),
        |a| a.dock_manager.temps.nom.is_some(),
        |a| a.dock_manager.domains.rename.is_some(),
    ];
    for (champ, ouvert) in ouvert.into_iter().enumerate() {
        let mut app = scene();
        match champ {
            0 => {
                let onglet = app.store.project.active_board_id.clone();
                app.commencer_le_renommage(&onglet);
            }
            1 => app.dock_manager.temps.nom = Some(TextEntry::default()),
            _ => {
                app.dock_manager.toggle_tab(crate::dock::TabId::Domains);
                app.dock_manager.domains.rename = Some(DomainRename {
                    domain_id: "d".into(),
                    entry: TextEntry::new("domaine"),
                });
            }
        }
        for arriere in [false, true] {
            tab(&mut app, arriere);
            assert!(ouvert(&app), "champ {champ}");
            assert!(choix(&app).is_empty(), "champ {champ}");
            assert!(app.vol.cible().is_none(), "champ {champ}");
        }
    }
}

/// **Un lecteur va de nœud en nœud** : choisir n'est pas écrire, aucun geste ne lui est refusé. Le
/// passé, lui, ne montre pas de choix : la touche n'y fait rien de caché.
#[test]
fn noeud_voisin_se_fait_en_lecture_seule_pas_dans_le_passe() {
    let mut app = scene();
    assert!(app.store.rejoindre("k3f9", false, 0));
    assert!(app.store.lecteur());
    app.store.clear_selection();
    tab(&mut app, false);
    assert_eq!(choix(&app), ["haut"]);
    let partage = app.store.partage.as_ref().expect("partagé");
    assert_eq!(partage.defaits_au_lecteur, 0);
    assert!(!SUIVANT.se_fait_dans_le_passe() && !PRECEDENT.se_fait_dans_le_passe());
}

/// **Moins de mouvement demandé, la vue arrive à l'image suivante** — sinon elle vole encore ; et
/// `Alt+Z` ramène d'où l'on venait, dans les deux cas.
#[test]
fn noeud_voisin_arrive_d_un_coup_quand_le_mouvement_est_reduit() {
    for reduit in [false, true] {
        let mut app = vide();
        poser_une_image(&mut app, "loin", (5000.0, 5000.0), 400.0);
        app.renderer.magasin.reduire_le_mouvement(reduit);
        tab(&mut app, false);
        let cible = app.vol.cible().expect("la vue suit");
        let (l, h) = app.taille_de_la_fenetre();
        app.appliquer_l_elan(l as u32, h as u32);
        assert_eq!(app.vol.en_cours(), !reduit);
        assert_eq!(app.store.viewport() == cible, reduit);
        assert!(app.s_applique(Commande::VuePrecedente), "Alt+Z y ramène");
    }
}

/// **Le nœud choisi l'est seul** : une zone de gabarit choisie ne l'est plus, `Suppr` la retirerait à
/// sa place.
#[test]
fn noeud_voisin_lache_la_zone_et_la_case_choisies() {
    let mut app = scene();
    app.ui.zones.choisie = Some("props/ref".into());
    app.ui.storyboard.choisie = Some("case".into());
    tab(&mut app, false);
    assert_eq!(choix(&app), ["haut"]);
    assert_eq!(app.ui.zones.choisie, None);
    assert_eq!(app.ui.storyboard.choisie, None);
}

/// **Les mêmes accords dans les deux jeux de raccourcis**, la touche tenue avance, et la palette
/// trouve la commande.
#[test]
fn noeud_voisin_a_ses_accords_et_sa_place_dans_la_palette() {
    let glucose = clavier_de_glucose().0.couches()[0].clone();
    let texte = include_str!("../../../assets/presets/pureref/raccourcis.txt");
    let (pureref, erreurs) = Couche::lire("pureref", texte);
    assert!(erreurs.is_empty(), "{erreurs:?}");
    for couches in [vec![glucose.clone()], vec![glucose, pureref]] {
        let clavier = Clavier::de(couches);
        for (accord, commande) in [("Tab", SUIVANT), ("Maj+Tab", PRECEDENT)] {
            let accord = Accord::lire(accord).expect("un accord");
            assert_eq!(clavier.commandes(&accord), [commande.id()]);
            assert_eq!(clavier.accords_de(&commande.id()), [accord]);
        }
    }
    assert!(SUIVANT.repetable() && PRECEDENT.repetable());
    let trouvees = trouvees_pour("noeud.suivant", But::Lancer, &|_| true);
    assert_eq!(trouvees.first(), Some(&SUIVANT));
}
