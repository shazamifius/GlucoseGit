//! Tests d'export Markdown et SVG — 100% Rust Standard Library (std)
//! Ports de src/utils/export/toMarkdown.test.ts et toSvg.test.ts

use glucose_core::export::{card_title, project_to_markdown};
use glucose_core::types::{Annotation, ArrowPredicate, Board, Project};

fn make_project(annotations: Vec<Annotation>) -> Project {
    let mut board = Board::new("b1", "Mon Board");
    board.annotations = annotations;
    let mut p = Project::new("Projet");
    p.boards = vec![board];
    p.active_board_id = "b1".into();
    p
}

fn card(id: &str, x: f64, y: f64, text: &str) -> Annotation {
    Annotation::Text {
        id: id.to_string(),
        x,
        y,
        width: Some(340.0),
        height: Some(120.0),
        text: text.to_string(),
        font_size: None,
        color: None,
        cursor_pos: None,
        source_file: None,
        membrane_id: None,
        domains: Vec::new(),
        mirror_of: None,
        temporal_anchor: None,
        reserve: Default::default(),
        libre: false,
    }
}

// ════════════════════════════════════════════════════════════════════
// card_title
// ════════════════════════════════════════════════════════════════════

#[test]
fn test_card_title_prend_le_premier_titre_markdown() {
    assert_eq!(card_title("### Newton\ncorps"), "Newton");
}

#[test]
fn test_card_title_retombe_sur_premiere_ligne_nue() {
    assert!(card_title("Leibniz est important").contains("Leibniz"));
}

// ════════════════════════════════════════════════════════════════════
// project_to_markdown
// ════════════════════════════════════════════════════════════════════

#[test]
fn test_project_to_markdown_structure_zones_cartes_et_liens() {
    let membrane = Annotation::Membrane {
        id: "m".into(),
        x: -50.0,
        y: -50.0,
        width: 900.0,
        height: 600.0,
        color: None,
        text: Some("Physique".into()),
        mode: glucose_core::types::MembraneMode::Classic,
        curtains: Vec::new(),
        membrane_id: None,
        domains: Vec::new(),
        mirror_of: None,
        temporal_anchor: None,
        reserve: Default::default(),
    };
    let arrow = Annotation::Arrow {
        id: "arr".into(),
        x: 0.0,
        y: 0.0,
        x2: 400.0,
        y2: 0.0,
        text: None,
        font_size: None,
        color: None,
        arrow_type: None,
        arrow_bidirectional: false,
        predicate: Some(ArrowPredicate::Contredit),
        stroke_width: None,
        waypoints: Vec::new(),
        source_id: Some("a".into()),
        target_id: Some("b".into()),
        source_block_id: None,
        target_block_id: None,
        source_text_sel: None,
        target_text_sel: None,
        long_text: Some("Querelle de la priorité.".into()),
        target_board_id: None,
        membrane_id: None,
        domains: Vec::new(),
        mirror_of: None,
        temporal_anchor: None,
        reserve: Default::default(),
    };

    let p = make_project(vec![
        membrane,
        card("a", 0.0, 0.0, "### Newton\nGravitation universelle."),
        card("b", 400.0, 0.0, "### Leibniz\nCalcul infinitésimal."),
        arrow,
    ]);

    let md = project_to_markdown(&p);
    assert!(md.contains("# Projet — Mon Board"));
    assert!(md.contains("## Physique"));
    assert!(md.contains("### Newton"));
    assert!(md.contains("### Leibniz"));
    assert!(md.contains("## Liens"));
    assert!(md.contains("**Newton**"));
    assert!(md.contains("contredit"));
    assert!(md.contains("Querelle de la priorité"));
}

#[test]
fn test_project_to_markdown_met_les_cartes_hors_zone_sous_autres() {
    let membrane = Annotation::Membrane {
        id: "m".into(),
        x: 5000.0,
        y: 5000.0,
        width: 100.0,
        height: 100.0,
        color: None,
        text: Some("Loin".into()),
        mode: glucose_core::types::MembraneMode::Classic,
        curtains: Vec::new(),
        membrane_id: None,
        domains: Vec::new(),
        mirror_of: None,
        temporal_anchor: None,
        reserve: Default::default(),
    };
    let p = make_project(vec![membrane, card("a", 0.0, 0.0, "### Orphelin\ncorps")]);

    let md = project_to_markdown(&p);
    assert!(md.contains("### Orphelin"));
}

// ════════════════════════════════════════════════════════════════════
// build_scene : la boîte englobante, le milieu, l'onglet actif, le corps d'une carte
// ════════════════════════════════════════════════════════════════════

use glucose_core::export::build_scene;

fn englobante(a: Annotation) -> (f64, f64, f64, f64) {
    let s = build_scene(&make_project(vec![a]));
    assert_eq!(
        (s.width, s.height),
        (s.bbox.right - s.bbox.left, s.bbox.bottom - s.bbox.top)
    );
    (s.bbox.left, s.bbox.top, s.bbox.right, s.bbox.bottom)
}

#[test]
fn test_la_boite_englobante_suit_chaque_sorte_avec_sa_marge() {
    // Une carte : 340 × 120.
    assert_eq!(
        englobante(card("c", 100.0, 200.0, "t")),
        (-20.0, 80.0, 560.0, 440.0)
    );
    // Une membrane : 500 × 400.
    let m = Annotation::membrane("m", 50.0, 60.0, 500.0, 400.0);
    assert_eq!(englobante(m), (-70.0, -60.0, 670.0, 580.0));
    // Une flèche : de (10, 20) à (30, 60).
    let f = Annotation::arrow("f", 10.0, 20.0, 30.0, 60.0);
    assert_eq!(englobante(f), (-110.0, -100.0, 150.0, 180.0));
    // Un post-it : sa taille propre.
    let p = Annotation::sticky("s", 600.0, 500.0, "n");
    let (w, h) = p.size().expect("un post-it a une taille");
    assert_eq!(
        englobante(p),
        (480.0, 380.0, 600.0 + w + 120.0, 500.0 + h + 120.0)
    );
}

#[test]
fn test_une_scene_vide_a_la_boite_par_defaut() {
    let s = build_scene(&make_project(vec![]));
    assert_eq!(
        (s.bbox.left, s.bbox.top, s.bbox.right, s.bbox.bottom),
        (-120.0, -120.0, 920.0, 720.0)
    );
    assert_eq!((s.width, s.height), (1040.0, 840.0));
}

#[test]
fn test_le_milieu_d_une_fleche_est_entre_ses_deux_bouts() {
    let s = build_scene(&make_project(vec![Annotation::arrow(
        "f", 10.0, 20.0, 30.0, 80.0,
    )]));
    let m = s.arrows[0].mid;
    assert_eq!((m.x, m.y), (20.0, 50.0));
}

#[test]
fn test_la_scene_est_celle_de_l_onglet_actif() {
    let mut p = make_project(vec![card("un", 0.0, 0.0, "Premier")]);
    let mut autre = Board::new("b2", "Second");
    autre.annotations = vec![card("deux", 0.0, 0.0, "Deuxième")];
    p.boards.push(autre);
    p.active_board_id = "b2".into();
    let s = build_scene(&p);
    assert_eq!(s.board_name, "Second");
    assert_eq!(s.cards.len(), 1);
    assert_eq!(s.cards[0].id, "deux");
}

#[test]
fn test_le_corps_d_une_carte_est_ce_qui_suit_son_titre() {
    let md = project_to_markdown(&make_project(vec![card(
        "c",
        0.0,
        0.0,
        "\nTitre\n\nCorps\nsuite",
    )]));
    assert!(md.contains("### Titre\n\nCorps\nsuite\n"), "{md}");
    let md = project_to_markdown(&make_project(vec![card("c", 0.0, 0.0, "Seul")]));
    assert_eq!(md, "# Projet — Mon Board\n\n### Seul\n");
}

#[test]
fn test_une_carte_est_dans_une_membrane_par_son_centre_bords_compris() {
    // La membrane (0, 0, 200, 200) ; le centre d'une carte est à (x + 170, y + 60).
    let dedans = [("a", 30.0, 140.0), ("b", -170.0, -60.0), ("c", 0.0, 0.0)];
    let dehors = [
        ("d", 31.0, 0.0),
        ("e", -171.0, 0.0),
        ("f", 0.0, 141.0),
        ("g", 0.0, -61.0),
    ];
    let mut notes = vec![Annotation::membrane("m", 0.0, 0.0, 200.0, 200.0)];
    for (id, x, y) in dedans.iter().chain(&dehors) {
        notes.push(card(id, *x, *y, &format!("carte {id}")));
    }
    let md = project_to_markdown(&make_project(notes));
    let (zone, autres) = md.split_once("## Autres").expect("des cartes hors zone");
    for (id, _, _) in dedans {
        assert!(
            zone.contains(&format!("### carte {id}")),
            "{id} doit être dans la zone\n{md}"
        );
    }
    for (id, _, _) in dehors {
        assert!(
            autres.contains(&format!("### carte {id}")),
            "{id} doit être hors zone\n{md}"
        );
        assert!(!zone.contains(&format!("### carte {id}")), "{id}");
    }
}
