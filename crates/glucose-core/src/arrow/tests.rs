//! ARROW-1 — la géométrie d'une flèche, tenue sans écran.

use super::*;
use crate::types::Point2D;

/// Une flèche qui ne s'accroche à rien : le résolveur ne connaît aucun nœud.
fn libre(_: &str) -> Option<crate::geometry::Rect> {
    None
}

fn fleche(id: &str, a: (f64, f64), b: (f64, f64)) -> Annotation {
    Annotation::arrow(id, a.0, a.1, b.0, b.1)
}

fn coudee(id: &str, a: (f64, f64), par: &[(f64, f64)], b: (f64, f64)) -> Annotation {
    let mut f = fleche(id, a, b);
    if let Annotation::Arrow { waypoints, .. } = &mut f {
        *waypoints = par.iter().map(|(x, y)| Point2D { x: *x, y: *y }).collect();
    }
    f
}

/// Le chemin part de l'origine, passe par les étapes dans l'ordre, et finit à la pointe.
#[test]
fn test_arrow_1_the_path_goes_from_tail_to_head_through_its_waypoints() {
    let f = coudee("a", (0.0, 0.0), &[(10.0, 5.0), (20.0, 5.0)], (30.0, 0.0));
    assert_eq!(
        path(&f).expect("une flèche"),
        vec![(0.0, 0.0), (10.0, 5.0), (20.0, 5.0), (30.0, 0.0)]
    );
}

/// Ce qui n'est pas une flèche n'a pas de chemin — et ce n'est pas un chemin vide.
#[test]
fn test_arrow_1_what_is_not_an_arrow_has_no_path() {
    assert_eq!(path(&Annotation::text("t", 0.0, 0.0, "x")), None);
    assert_eq!(
        distance_to(&Annotation::text("t", 0.0, 0.0, "x"), (0.0, 0.0)),
        None
    );
}

/// La distance à un segment : au milieu, en face d'une extrémité, et au-delà.
#[test]
fn test_arrow_1_the_distance_falls_back_on_the_ends() {
    let f = fleche("a", (0.0, 0.0), (100.0, 0.0));
    // En face du milieu : la perpendiculaire.
    assert!((distance_to(&f, (50.0, 10.0)).expect("d") - 10.0).abs() < 1e-9);
    // Sur le trait : rien.
    assert!(distance_to(&f, (50.0, 0.0)).expect("d") < 1e-9);
    // Au-delà de la pointe : c'est la pointe qui est le point le plus proche, pas la droite.
    assert!((distance_to(&f, (130.0, 0.0)).expect("d") - 30.0).abs() < 1e-9);
    assert!((distance_to(&f, (-30.0, 0.0)).expect("d") - 30.0).abs() < 1e-9);
}

/// Une flèche réduite à un point ne divise pas par zéro.
#[test]
fn test_arrow_1_a_degenerate_arrow_is_still_measurable() {
    let f = fleche("a", (7.0, 7.0), (7.0, 7.0));
    assert!((distance_to(&f, (7.0, 10.0)).expect("d") - 3.0).abs() < 1e-9);
}

/// Un coude se mesure sur le tronçon le plus proche, pas sur la corde.
#[test]
fn test_arrow_1_a_bend_is_measured_on_its_nearest_leg() {
    let f = coudee("a", (0.0, 0.0), &[(50.0, 50.0)], (100.0, 0.0));
    // Le point est à cinq unités sous le sommet du coude.
    assert!(distance_to(&f, (50.0, 45.0)).expect("d") <= 5.0 + 1e-9);
    // Le milieu de la corde, lui, est loin des deux tronçons.
    assert!(distance_to(&f, (50.0, 0.0)).expect("d") > 30.0);
}

/// La bande garde une épaisseur **écran** : viser une flèche ne devient pas plus dur au
/// dézoom, ce qui est exactement ce que `non-scaling-stroke` fait côté Tauri.
#[test]
fn test_arrow_1_the_band_keeps_its_screen_width() {
    let fleches = [fleche("a", (0.0, 0.0), (100.0, 0.0))];
    // À l'échelle 1, la bande vaut 24 px : on attrape jusqu'à 12 unités monde.
    assert!(at(&fleches, libre, (50.0, 11.0), (1.0, None)).is_some());
    assert!(at(&fleches, libre, (50.0, 13.0), (1.0, None)).is_none());
    // Au demi-zoom, la même bande écran couvre deux fois plus de monde.
    assert!(at(&fleches, libre, (50.0, 23.0), (0.5, None)).is_some());
    assert!(at(&fleches, libre, (50.0, 25.0), (0.5, None)).is_none());
}

/// Entre deux flèches qui se croisent, la plus proche gagne ; à égalité, celle du dessus.
#[test]
fn test_arrow_1_the_nearest_wins_and_ties_go_to_the_top_one() {
    let fleches = [
        fleche("dessous", (0.0, 0.0), (100.0, 0.0)),
        fleche("dessus", (0.0, 0.0), (100.0, 0.0)),
    ];
    let (gagnante, _) = at(&fleches, libre, (50.0, 1.0), (1.0, None)).expect("une flèche");
    assert_eq!(
        gagnante.id(),
        "dessus",
        "à égalité, celle dessinée au-dessus"
    );

    let fleches = [
        fleche("loin", (0.0, 20.0), (100.0, 20.0)),
        fleche("pres", (0.0, 0.0), (100.0, 0.0)),
    ];
    let (gagnante, _) = at(&fleches, libre, (50.0, 2.0), (1.0, None)).expect("une flèche");
    assert_eq!(gagnante.id(), "pres");
}

/// Rien à portée : rien. Une flèche lointaine ne se sélectionne pas par accident.
#[test]
fn test_arrow_1_nothing_within_reach_selects_nothing() {
    let fleches = [fleche("a", (0.0, 0.0), (100.0, 0.0))];
    assert!(at(&fleches, libre, (50.0, 400.0), (1.0, None)).is_none());
    assert!(at(&[], libre, (0.0, 0.0), (1.0, None)).is_none());
}

// ── L'ancrage : une flèche s'arrête sur le bord de ce qu'elle vise ─────────

use crate::geometry::Rect;

fn ancree(id: &str, de: Option<&str>, vers: Option<&str>) -> Annotation {
    let mut f = fleche(id, (0.0, 0.0), (400.0, 0.0));
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut f
    {
        *source_id = de.map(str::to_string);
        *target_id = vers.map(str::to_string);
    }
    f
}

/// Une flèche qui vise un nœud s'arrête sur son **bord**, pas sur son centre.
///
/// C'est ce que `arrow_anchor` savait faire depuis toujours — cent soixante-dix-sept lignes
/// écrites, testées, et que personne n'appelait.
#[test]
fn test_arrow_1_an_anchored_arrow_stops_at_the_border() {
    // Une boîte de 200 de large centrée en (400, 0) : son bord gauche est à 300.
    let resolve = |id: &str| (id == "cible").then(|| Rect::new(300.0, -50.0, 200.0, 100.0));
    let f = ancree("a", None, Some("cible"));

    let points = path_with(&f, resolve).expect("un chemin");
    let (fin_x, fin_y) = *points.last().expect("une pointe");
    assert!(
        fin_x < 300.0,
        "la pointe s'arrête avant le bord gauche ({fin_x}), pas au centre"
    );
    assert!(fin_y.abs() < 1.0, "elle reste sur l'axe");

    // Sans ancrage, elle irait jusqu'à son point brut.
    let brut = path(&f).expect("un chemin");
    assert_eq!(brut.last(), Some(&(400.0, 0.0)));
}

/// Une flèche sans ancre garde exactement son tracé : l'ancrage ne coûte rien à qui n'en veut
/// pas, et `path_with` rend alors la même chose que `path`.
#[test]
fn test_arrow_1_an_unanchored_arrow_keeps_its_raw_path() {
    let f = fleche("a", (0.0, 0.0), (400.0, 0.0));
    assert_eq!(path_with(&f, libre), path(&f));
}

/// Un nœud introuvable ne fait pas disparaître la flèche : elle retombe sur son point brut.
#[test]
fn test_arrow_1_a_missing_node_falls_back_on_the_raw_point() {
    let f = ancree("a", None, Some("fantome"));
    assert_eq!(path_with(&f, libre), path(&f));
}

/// Et le clic suit l'ancrage : on vise la flèche là où elle se dessine.
#[test]
fn test_arrow_1_the_click_follows_the_anchor() {
    let resolve = |id: &str| (id == "cible").then(|| Rect::new(300.0, -50.0, 200.0, 100.0));
    let fleches = [ancree("a", None, Some("cible"))];
    // Un point bien à l'intérieur de la boîte visée : le trait n'y va plus.
    assert!(at(&fleches, resolve, (450.0, 0.0), (1.0, None)).is_none());
    // Alors qu'avant le bord, il est toujours là.
    assert!(at(&fleches, resolve, (200.0, 0.0), (1.0, None)).is_some());
}

// ── ARROW-2 : une flèche s'accroche au dessin ─────────────────────────────

use crate::types::{Board, BoardImage};

fn plateau(cartes: &[(&str, f64, f64, f64, f64)]) -> Board {
    let mut board = Board::new("b", "plateau");
    for (id, x, y, w, h) in cartes {
        let mut carte = Annotation::text(*id, *x, *y, "x");
        if let Annotation::Text { width, height, .. } = &mut carte {
            *width = Some(*w);
            *height = Some(*h);
        }
        board.annotations.push(carte);
    }
    board
}

/// Rien à portée : le bout se pose là où on l'a mis, sans s'accrocher.
#[test]
fn test_arrow_2_nothing_within_reach_stays_free() {
    let board = plateau(&[("carte", 0.0, 0.0, 100.0, 60.0)]);
    let snap = snap_to_nearest(&board, (900.0, 900.0), &[]);
    assert_eq!(snap, Snap::free((900.0, 900.0)));
}

/// Assez près d'une carte : le bout se pose sur son **bord**, et retient son identifiant.
#[test]
fn test_arrow_2_a_nearby_node_captures_the_end_on_its_border() {
    let board = plateau(&[("carte", 0.0, 0.0, 100.0, 60.0)]);
    // Cinquante unités à droite du bord droit : dans la portée de 120.
    let snap = snap_to_nearest(&board, (150.0, 30.0), &[]);
    assert_eq!(snap.node.as_deref(), Some("carte"));
    assert_eq!(snap.point, (100.0, 30.0), "le point du bord le plus proche");
}

/// La portée est exactement celle de Glucose Tauri, et elle se mesure au **bord**.
#[test]
fn test_arrow_2_the_reach_is_measured_from_the_border() {
    let board = plateau(&[("carte", 0.0, 0.0, 100.0, 60.0)]);
    let juste_dedans = snap_to_nearest(&board, (100.0 + SNAP_DIST - 1.0, 30.0), &[]);
    assert_eq!(juste_dedans.node.as_deref(), Some("carte"));
    let juste_dehors = snap_to_nearest(&board, (100.0 + SNAP_DIST + 1.0, 30.0), &[]);
    assert_eq!(juste_dehors.node, None);
}

/// À l'intérieur d'une carte, le point retenu est le curseur : on pointe où l'on veut.
#[test]
fn test_arrow_2_inside_a_node_the_cursor_itself_is_kept() {
    let board = plateau(&[("carte", 0.0, 0.0, 200.0, 100.0)]);
    let snap = snap_to_nearest(&board, (37.0, 61.0), &[]);
    assert_eq!(snap.node.as_deref(), Some("carte"));
    assert_eq!(snap.point, (37.0, 61.0));
}

/// Une **grande** carte visée au bord gagne contre une petite plus loin.
///
/// C'est ce que la distance au bord donne et qu'une distance au centre raterait : le centre
/// d'une carte de mille unités de large est à cinq cents unités de son propre bord.
#[test]
fn test_arrow_2_a_large_node_grabbed_by_its_edge_beats_a_distant_small_one() {
    let mut board = plateau(&[("grande", 0.0, 0.0, 1000.0, 400.0)]);
    board
        .annotations
        .push(Annotation::text("petite", 1020.0, 0.0, "x"));
    if let Some(Annotation::Text { width, height, .. }) = board.annotations.last_mut() {
        *width = Some(20.0);
        *height = Some(20.0);
    }
    // Dix unités à droite du bord de la grande, dix à gauche de la petite.
    let snap = snap_to_nearest(&board, (1010.0, 10.0), &[]);
    assert_eq!(
        snap.node.as_deref(),
        Some("grande"),
        "le bord le plus proche gagne, quelle que soit la taille"
    );
}

/// Les images et les dossiers s'aimantent au même titre que les cartes.
#[test]
fn test_arrow_2_images_are_snap_targets_too() {
    let mut board = Board::new("b", "plateau");
    board
        .images
        .push(BoardImage::new("img", 0.0, 0.0, 80.0, 80.0));
    let snap = snap_to_nearest(&board, (120.0, 40.0), &[]);
    assert_eq!(snap.node.as_deref(), Some("img"));
}

/// Ce qui est exclu n'est jamais visé, même collé au curseur.
#[test]
fn test_arrow_2_an_excluded_node_is_never_targeted() {
    let board = plateau(&[("carte", 0.0, 0.0, 100.0, 60.0)]);
    let snap = snap_to_nearest(&board, (110.0, 30.0), &["carte"]);
    assert_eq!(snap.node, None);
    assert_eq!(snap.point, (110.0, 30.0));
}

// ── ARROW-4 : une membrane se vise par sa frontière (fiche 130) ─────────────

/// Une membrane de 1 000 × 800, et un texte de 200 × 100 posé en elle.
fn membrane_et_texte() -> Board {
    let mut board = plateau(&[("texte", 400.0, 300.0, 200.0, 100.0)]);
    let m = Annotation::membrane("membrane", 0.0, 0.0, 1000.0, 800.0);
    // La membrane d'abord, comme dans un tableau où on la pose avant ce qu'elle contient.
    board.annotations.insert(0, m);
    board
}

/// **Dedans, loin de sa frontière, le bout reste libre** — demande du 22/11 : *« impossible de
/// placer une flèche à l'intérieur d'une membrane, car celle-ci se rattache automatiquement à la
/// membrane »*. La preuve à l'envers : jugée comme une boîte pleine, elle l'accrochait.
#[test]
fn test_arrow_4_inside_a_membrane_far_from_its_border_the_end_stays_free() {
    let board = membrane_et_texte();
    let point = (150.0, 600.0);
    assert_eq!(snap_to_nearest(&board, point, &[]), Snap::free(point));
    let boite = Rect::new(0.0, 0.0, 1000.0, 800.0);
    let avant = snap_parmi([("membrane", boite, Visee::Boite)], point, &[]);
    assert_eq!(avant.node.as_deref(), Some("membrane"), "l'ancienne loi");
}

/// **Un texte posé dans une membrane se vise** : avant, les deux étaient à distance nulle et la
/// membrane, venue d'abord, gagnait.
#[test]
fn test_arrow_4_a_text_inside_a_membrane_wins_over_it() {
    let board = membrane_et_texte();
    let snap = snap_to_nearest(&board, (450.0, 350.0), &[]);
    assert_eq!(snap.node.as_deref(), Some("texte"));
    assert_eq!(
        snap.point,
        (450.0, 350.0),
        "on pointe où l'on veut dans le texte"
    );
}

/// **La membrane se relie par sa frontière**, de l'intérieur comme de l'extérieur : le bout se pose
/// sur le bord le plus proche.
#[test]
fn test_arrow_4_a_membrane_is_grabbed_by_its_border_from_both_sides() {
    let board = membrane_et_texte();
    let dedans = snap_to_nearest(&board, (30.0, 600.0), &[]);
    assert_eq!(dedans.node.as_deref(), Some("membrane"));
    assert_eq!(dedans.point, (0.0, 600.0));
    let dehors = snap_to_nearest(&board, (-50.0, 600.0), &[]);
    assert_eq!(dehors.node.as_deref(), Some("membrane"));
    assert_eq!(dehors.point, (0.0, 600.0));
    let en_bas = snap_to_nearest(&board, (500.0, 790.0), &[]);
    assert_eq!(
        en_bas.point,
        (500.0, 800.0),
        "le bord le plus proche, pas le premier venu"
    );
}

// ── Le point d'ancrage de ce qu'une flèche dit ────────────────────────────

/// Sur une flèche droite, l'étiquette se pose au milieu.
#[test]
fn test_the_label_sits_at_the_middle_of_a_straight_arrow() {
    let f = fleche("a", (0.0, 0.0), (100.0, 40.0));
    assert_eq!(label_anchor(&f, libre), Some((50.0, 20.0)));
}

/// Sur une flèche coudée, elle se pose sur le **tronçon médian**, pas sur la corde.
///
/// C'est tout l'intérêt : le milieu de la corde d'un coude en « V » tombe dans le vide,
/// parfois très loin du trait, et l'étiquette s'y détacherait de ce qu'elle nomme.
#[test]
fn test_the_label_follows_the_bend_rather_than_the_chord() {
    // Un « V » profond : la corde passe à cent unités au-dessus du sommet.
    let f = coudee("a", (0.0, 0.0), &[(50.0, 100.0)], (100.0, 0.0));
    let ancre = label_anchor(&f, libre).expect("une ancre");

    let corde = (50.0, 0.0);
    assert!(
        (ancre.1 - corde.1).abs() > 40.0,
        "l'ancre {ancre:?} est retombée sur la corde"
    );
    // Elle est bien sur l'un des deux tronçons : ici le second, de (50,100) à (100,0).
    assert!(distance_to(&f, ancre).expect("d") < 1e-9, "{ancre:?}");
}

/// Sur une flèche à plusieurs coudes, l'ancre reste sur un tronçon du tracé.
#[test]
fn test_the_label_stays_on_the_path_whatever_the_number_of_bends() {
    for etapes in [
        vec![(30.0, 60.0)],
        vec![(30.0, 60.0), (70.0, -40.0)],
        vec![(20.0, 50.0), (50.0, -50.0), (80.0, 30.0)],
    ] {
        let f = coudee("a", (0.0, 0.0), &etapes, (100.0, 0.0));
        let ancre = label_anchor(&f, libre).expect("une ancre");
        assert!(
            distance_to(&f, ancre).expect("d") < 1e-9,
            "{} coudes : l'ancre {ancre:?} n'est pas sur le tracé",
            etapes.len()
        );
    }
}

/// L'ancre suit l'**ancrage** : une flèche qui s'arrête au bord d'un nœud porte son
/// étiquette sur le tracé raccourci, pas sur le tracé brut.
#[test]
fn test_the_label_follows_the_anchored_path() {
    let resolve = |id: &str| (id == "cible").then(|| Rect::new(300.0, -50.0, 200.0, 100.0));
    let f = ancree("a", None, Some("cible"));
    let ancree_pt = label_anchor(&f, resolve).expect("une ancre");
    let brute = label_anchor(&f, libre).expect("une ancre");
    assert!(
        ancree_pt.0 < brute.0,
        "l'ancre ancrée ({ancree_pt:?}) devrait précéder la brute ({brute:?})"
    );
}

/// Ce qui n'est pas une flèche n'a pas d'ancre d'étiquette.
#[test]
fn test_what_is_not_an_arrow_has_no_label_anchor() {
    assert_eq!(
        label_anchor(&Annotation::text("t", 0.0, 0.0, "x"), libre),
        None
    );
}

/// **Une flèche courbe se vise sur sa courbe** (FLECHE-1) : le sommet de l'arche, loin de la
/// ligne brisée qui la porte, prend la flèche ; un point de la ligne brisée, loin de la
/// courbe, ne la prend pas. Tauri la visait le long de sa ligne brisée.
#[test]
fn test_fleche_1_une_courbe_se_vise_sur_sa_courbe() {
    let mut arche = coudee("arche", (0.0, 0.0), &[(200.0, -200.0)], (400.0, 0.0));
    if let Annotation::Arrow { arrow_type, .. } = &mut arche {
        *arrow_type = Some("curved".to_string());
    }
    let trace = morceaux_with(&arche, libre).expect("un tracé");
    // Le milieu du premier morceau, sur la courbe.
    let sur_la_courbe = trace[0].milieu();
    let ligne = (100.0, -100.0);
    let ecart = (sur_la_courbe.0 - ligne.0).hypot(sur_la_courbe.1 - ligne.1);
    assert!(
        ecart > 20.0,
        "la courbe s'écarte de sa ligne brisée : {ecart}"
    );
    let prises = |p: (f64, f64)| at(std::slice::from_ref(&arche), libre, p, (1.0, None)).is_some();
    assert!(prises(sur_la_courbe), "la courbe se prend là où on la voit");
    assert!(
        !prises(ligne),
        "la ligne brisée, invisible, ne se prend pas"
    );
}

/// **L'index retrouve les nœuds d'une flèche**, en temps constant — et un index en retard
/// d'une passe, qui verrait un autre nœud au même rang, ne fait pas viser le mauvais : il fait
/// chercher par le tableau.
#[test]
fn test_fleche_1_l_index_retrouve_les_noeuds_meme_en_retard() {
    let mut board = crate::types::Board::new("b", "b");
    board
        .annotations
        .push(Annotation::sticky("un", 0.0, 0.0, "un"));
    board
        .annotations
        .push(Annotation::sticky("deux", 900.0, 400.0, "deux"));
    let mut index = SpatialHash::new(2000.0);
    index.index_board(&board);
    let attendu = node_rect(&board, "deux");
    assert!(attendu.is_some());
    assert_eq!(node_rect_indexe(&board, &index, "deux"), attendu);
    // Le tableau change d'ordre, l'index ne le sait pas encore.
    board.annotations.swap(0, 1);
    assert_eq!(
        node_rect_indexe(&board, &index, "deux"),
        node_rect(&board, "deux")
    );
    assert_eq!(node_rect_indexe(&board, &index, "absent"), None);
}

/// Une page longue dont on sait mesurer le passage, et un nœud loin au-dessus d'elle.
struct PageMesuree;

impl Noeuds for PageMesuree {
    fn boite(&self, id: &str) -> Option<crate::geometry::Rect> {
        match id {
            "page" => Some(crate::geometry::Rect::new(0.0, 0.0, 100.0, 800.0)),
            "loin" => Some(crate::geometry::Rect::new(-160.0, -3000.0, 50.0, 50.0)),
            _ => None,
        }
    }

    fn hauteur_du_passage(&self, id: &str, _: &[crate::types::TextAnchor]) -> Option<f64> {
        (id == "page").then_some(600.0)
    }
}

/// FLECHE-6, par le vrai chemin : une flèche ancrée à un passage arrive à sa hauteur, par le côté
/// qui fait face — et la même flèche sans passage touche le bord du haut, comme avant.
#[test]
fn test_fleche_6_le_chemin_ancre_arrive_a_la_hauteur_du_passage() {
    let mut f = fleche("f", (0.0, 0.0), (0.0, 0.0));
    if let Annotation::Arrow {
        source_id,
        target_id,
        target_text_sel,
        ..
    } = &mut f
    {
        *source_id = Some("loin".into());
        *target_id = Some("page".into());
        *target_text_sel = Some(crate::types::TextSelection::Legacy("la citation".into()));
    }
    let bout = *path_with(&f, PageMesuree)
        .expect("une flèche")
        .last()
        .unwrap();
    assert!(
        bout.0 <= 0.0 && (bout.1 - 600.0).abs() <= crate::arrow_anchor::ANCHOR_MARGIN,
        "à la hauteur du passage : {:?}",
        bout
    );
    if let Annotation::Arrow {
        target_text_sel, ..
    } = &mut f
    {
        *target_text_sel = None;
    }
    let sans = *path_with(&f, PageMesuree)
        .expect("une flèche")
        .last()
        .unwrap();
    assert!(sans.1 < 0.0, "sans passage, le bord du haut : {:?}", sans);
}

/// **L'emprise d'une flèche est l'enveloppe de son encre** : `F` la cadre, et l'on vole vers elle
/// (`Ctrl+F` trouve ce qu'elle dit). La preuve à l'envers : elle n'a pas de boîte où s'accrocher.
#[test]
fn l_emprise_d_une_fleche_est_son_encre() {
    let mut board = crate::types::Board::new("b", "b");
    board
        .annotations
        .push(coudee("f", (0.0, 0.0), &[(50.0, -40.0)], (100.0, 20.0)));
    board
        .annotations
        .push(Annotation::sticky("note", 300.0, 300.0, "note"));
    assert_eq!(node_rect(&board, "f"), None, "pas de boîte où s'accrocher");
    assert_eq!(
        emprise(&board, "f"),
        Some(Rect::new(0.0, -40.0, 100.0, 60.0)),
        "les deux bouts et le coude"
    );
    assert_eq!(emprise(&board, "note"), node_rect(&board, "note"));
    assert_eq!(emprise(&board, "absent"), None);
}

/// **🐞 367 — un rectangle prend une flèche par son trait, pas par la boîte qui l'entoure** : dans le vide d'une diagonale, d'un
/// coude ou d'une courbe, rien ; sur le trait, oui, même sans aucun de ses points.
#[test]
fn fleche_367_un_cadre_touche_le_trait_et_rien_d_autre() {
    let mut fleche = Annotation::arrow("f", 0.0, 0.0, 1000.0, 1000.0);
    let touche = |a: &Annotation, l: f64, t: f64, w: f64, h: f64| {
        super::touche_in(a, &Board::new("b", "b"), Rect::new(l, t, w, h))
    };
    assert!(
        !touche(&fleche, 600.0, 50.0, 350.0, 350.0),
        "le vide au-dessus"
    );
    assert!(
        !touche(&fleche, 50.0, 600.0, 350.0, 350.0),
        "le vide dessous"
    );
    assert!(
        touche(&fleche, 450.0, 450.0, 100.0, 100.0),
        "le milieu du trait"
    );
    assert!(touche(&fleche, -50.0, -50.0, 60.0, 60.0), "un bout");
    assert!(
        touche(&fleche, -10.0, -10.0, 2000.0, 2000.0),
        "toute entière"
    );
    if let Annotation::Arrow { waypoints, .. } = &mut fleche {
        waypoints.push(Point2D { x: 1000.0, y: 0.0 });
    }
    assert!(
        !touche(&fleche, 450.0, 450.0, 100.0, 100.0),
        "le coude passe ailleurs"
    );
    assert!(
        touche(&fleche, 950.0, 400.0, 100.0, 100.0),
        "la seconde branche"
    );
    if let Annotation::Arrow { arrow_type, .. } = &mut fleche {
        *arrow_type = Some("curved".into());
    }
    let droite = path_with(&fleche, |_: &str| None).expect("des points");
    assert!(super::est_courbe(&fleche), "{droite:?}");
    assert!(
        !touche(&fleche, 100.0, 600.0, 200.0, 200.0),
        "le creux de la courbe"
    );
}
