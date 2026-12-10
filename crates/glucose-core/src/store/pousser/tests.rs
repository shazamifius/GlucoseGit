//! TEXT-FIT-2 — un texte qui grandit pousse sa membrane (fiche 124).

use super::*;

fn texte(id: &str, (x, y, l, h): (f64, f64, f64, f64), dans: Option<&str>) -> Annotation {
    let mut a = Annotation::text(id, x, y, id);
    if let Annotation::Text { width, height, .. } = &mut a {
        (*width, *height) = (Some(l), Some(h));
    }
    a.set_membrane_id(dans.map(str::to_string));
    a
}

fn membrane(id: &str, (x, y, l, h): (f64, f64, f64, f64), dans: Option<&str>) -> Annotation {
    let mut a = Annotation::membrane(id, x, y, l, h);
    a.set_membrane_id(dans.map(str::to_string));
    a
}

fn bas_de(annotations: &[Annotation], id: &str) -> f64 {
    annotations
        .iter()
        .find(|a| a.id() == id)
        .and_then(Annotation::rect)
        .expect("une boîte")
        .bottom()
}

/// Les poussées appliquées, comme le chargement les applique.
fn pousser(annotations: &mut [Annotation], id: &str, bas: f64) {
    for (rang, bas) in membranes_poussees(annotations, id, bas) {
        poser_le_bas(&mut annotations[rang], bas);
    }
}

/// **Un texte qui grandit pousse le bas de sa membrane**, jusqu'à son bas plus l'écart du cadre ;
/// rien d'autre ne bouge. Preuve à l'envers : sans la loi, le texte grandi sortait de 50 unités.
#[test]
fn test_text_fit_2_un_texte_qui_grandit_pousse_le_bas_de_sa_membrane() {
    let mut a = vec![
        membrane("m", (0.0, 0.0, 500.0, 400.0), None),
        texte("t", (30.0, 42.0, 440.0, 300.0), Some("m")),
    ];
    let avant = a[0].rect().expect("le cadre");
    // Le texte grandit jusqu'à 450 : l'ancienne loi laissait la membrane à 400.
    assert!(450.0 > avant.bottom(), "le cas n'est pas exercé");
    pousser(&mut a, "t", 450.0);
    let apres = a[0].rect().expect("le cadre");
    assert_eq!(apres.bottom(), 450.0 + MARGE_DE_MEMBRANE);
    assert_eq!(
        (apres.left, apres.top, apres.width),
        (avant.left, avant.top, avant.width),
        "seul le bas bouge"
    );
}

/// **Ce qui tient encore ne pousse rien** : un texte qui grandit sans atteindre l'écart du bas
/// laisse sa membrane telle quelle, au bit près.
#[test]
fn test_text_fit_2_ce_qui_tient_encore_ne_pousse_rien() {
    let a = vec![
        membrane("m", (0.0, 0.0, 500.0, 400.0), None),
        texte("t", (30.0, 42.0, 440.0, 300.0), Some("m")),
    ];
    assert!(membranes_poussees(&a, "t", 400.0 - MARGE_DE_MEMBRANE).is_empty());
    assert_eq!(
        membranes_poussees(&a, "t", 400.0 - MARGE_DE_MEMBRANE + 1.0),
        vec![(0, 400.0 + 1.0)]
    );
}

/// **MEMB-7 : celle qui la contient suit à son tour**, et la première qui contient déjà arrête
/// la cascade.
#[test]
fn test_text_fit_2_la_membrane_qui_contient_suit_a_son_tour() {
    let mut a = vec![
        membrane("grand-mere", (-100.0, -100.0, 900.0, 2000.0), None),
        membrane("p", (0.0, 0.0, 600.0, 500.0), Some("grand-mere")),
        membrane("m", (20.0, 60.0, 500.0, 400.0), Some("p")),
        texte("t", (50.0, 100.0, 400.0, 300.0), Some("m")),
    ];
    pousser(&mut a, "t", 480.0);
    assert_eq!(bas_de(&a, "m"), 480.0 + MARGE_DE_MEMBRANE);
    assert_eq!(bas_de(&a, "p"), 480.0 + 2.0 * MARGE_DE_MEMBRANE);
    assert_eq!(bas_de(&a, "grand-mere"), 1900.0, "elle contenait déjà");
}

/// **Un nœud sans membrane ne pousse rien**, et un cycle de membranes — qui ne doit pas exister —
/// ne fait pas tourner la cascade sans fin : chacune n'est poussée qu'une fois.
#[test]
fn test_text_fit_2_sans_membrane_rien_et_un_cycle_s_arrete() {
    let seul = vec![texte("t", (0.0, 0.0, 400.0, 300.0), None)];
    assert!(membranes_poussees(&seul, "t", 900.0).is_empty());
    let cycle = vec![
        membrane("a", (0.0, 0.0, 500.0, 400.0), Some("b")),
        membrane("b", (0.0, 0.0, 500.0, 400.0), Some("a")),
        texte("t", (30.0, 42.0, 440.0, 300.0), Some("a")),
    ];
    // Sur un fil, avec un délai : une garde cassée fait tomber l'épreuve, elle ne la bloque pas.
    let (envoi, recu) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = envoi.send(membranes_poussees(&cycle, "t", 900.0));
    });
    let poussees = recu
        .recv_timeout(std::time::Duration::from_secs(30)) // un garde-fou contre une boucle sans fin, pas un budget
        .expect("un cycle de membranes a tourné sans fin");
    assert_eq!(poussees.len(), 2, "{poussees:?}");
}

/// **Par le journal** : la saisie qui fait grandir un texte et la poussée de sa membrane sont un
/// seul geste — un `Ctrl+Z` rend les deux hauteurs d'avant.
#[test]
fn test_text_fit_2_par_le_journal_un_seul_ctrl_z_defait_les_deux() {
    let mut store = Store::new("essai");
    let board = store.project.active_board_id.clone();
    // Un haut qui n'est pas zéro : la hauteur posée est le bas moins le haut, pas le bas.
    store.add_annotation(&board, membrane("m", (0.0, 10.0, 500.0, 390.0), None));
    store.add_annotation(&board, texte("t", (30.0, 42.0, 440.0, 300.0), None));
    let lire = |s: &Store, id: &str| bas_de(&s.active_board().expect("le tableau").annotations, id);
    assert_eq!(
        store
            .active_board()
            .and_then(|b| b.annotations.iter().find(|a| a.id() == "t"))
            .and_then(Annotation::membrane_id),
        Some("m"),
        "posé dans la membrane, il lui appartient (MEMB-1)"
    );
    store.begin_live_edit();
    store.set_annotation_rect(&board, "t", Rect::new(30.0, 42.0, 440.0, 600.0));
    let mut origines = vec![("t".to_string(), Rect::new(30.0, 42.0, 440.0, 300.0))];
    store.pousser_en_ecrivant(&board, &mut origines, "t");
    store.end_live_edit();
    assert_eq!(lire(&store, "m"), 642.0 + MARGE_DE_MEMBRANE);
    assert!(store.undo());
    assert_eq!(lire(&store, "m"), 400.0);
    assert_eq!(lire(&store, "t"), 342.0);
}

/// La boîte de `id`, son bas descendu à `bas`.
fn au_bas(annotations: &[Annotation], id: &str, bas: f64) -> Rect {
    let r = (annotations.iter().find(|a| a.id() == id))
        .and_then(Annotation::rect)
        .expect("une boîte");
    Rect::new(r.left, r.top, r.width, bas - r.top)
}

/// Les voisins poussés de `id`, son bas à `bas` : (id, haut neuf).
fn pousses(annotations: &[Annotation], id: &str, bas: f64) -> Vec<(String, f64)> {
    (voisins_pousses(annotations, id, au_bas(annotations, id, bas)).into_iter())
        .map(|(rang, neuve)| (annotations[rang].id().to_string(), neuve.top))
        .collect()
}

/// **Fiche 145** : le voisin dessous ne bouge qu'au contact, du strict nécessaire, et le suivant
/// à son tour — l'ordre gardé ; à côté ou déjà chevauché, rien ne bouge.
#[test]
fn test_pousser_pendant_l_ecriture_le_voisin_dessous_s_ecarte_et_pousse_le_suivant() {
    let a = [
        texte("t", (0.0, 0.0, 200.0, 100.0), None),
        texte("dessous", (50.0, 140.0, 200.0, 60.0), None),
        texte("encore", (100.0, 240.0, 100.0, 50.0), None),
        texte("a-cote", (300.0, 120.0, 100.0, 50.0), None),
        texte("deja", (0.0, 80.0, 100.0, 50.0), None),
    ];
    assert!(pousses(&a, "t", 100.0).is_empty(), "rien n'a grandi");
    assert!(
        pousses(&a, "t", 110.0).is_empty(),
        "l'écart de 30 tient encore"
    );
    assert_eq!(
        pousses(&a, "t", 150.0),
        vec![("dessous".into(), 180.0), ("encore".into(), 270.0)]
    );
}

/// **Effacer fait remonter** : une fonction de l'état de départ, sans dérive.
#[test]
fn test_pousser_pendant_l_ecriture_effacer_fait_remonter() {
    let a = [
        texte("t", (0.0, 0.0, 200.0, 100.0), None),
        texte("dessous", (0.0, 110.0, 200.0, 60.0), None),
    ];
    assert_eq!(pousses(&a, "t", 200.0), vec![("dessous".into(), 210.0)]);
    assert_eq!(pousses(&a, "t", 120.0), vec![("dessous".into(), 130.0)]);
    assert!(pousses(&a, "t", 100.0).is_empty(), "revenu à sa place");
}

/// **Seul son niveau** : ce qui est dans une autre membrane ne bouge pas avec lui.
#[test]
fn test_pousser_pendant_l_ecriture_seul_son_niveau() {
    let a = [
        texte("t", (0.0, 0.0, 200.0, 100.0), Some("m")),
        texte("ailleurs", (0.0, 120.0, 200.0, 60.0), None),
        texte("frere", (0.0, 130.0, 200.0, 60.0), Some("m")),
    ];
    assert_eq!(pousses(&a, "t", 150.0), vec![("frere".into(), 180.0)]);
}

/// **L'étage du dessus** : le voisin poussé sort du bas de la membrane — elle grandit jusqu'à lui,
/// et pousse à son tour ce qui était sous elle.
#[test]
fn test_pousser_pendant_l_ecriture_la_membrane_grandit_et_pousse_les_siens() {
    let a = [
        membrane("m", (0.0, 0.0, 300.0, 230.0), None),
        texte("t", (10.0, 10.0, 200.0, 100.0), Some("m")),
        texte("frere", (10.0, 140.0, 200.0, 60.0), Some("m")),
        texte("sous-m", (0.0, 260.0, 300.0, 50.0), None),
    ];
    let faits = pousser_en_ecrivant(&a, "t", au_bas(&a, "t", 150.0));
    assert_eq!(
        faits,
        vec![
            (2, Rect::new(10.0, 180.0, 200.0, 60.0)),
            (0, Rect::new(0.0, 0.0, 300.0, 240.0 + MARGE_DE_MEMBRANE)),
            (3, Rect::new(0.0, 270.0 + MARGE_DE_MEMBRANE, 300.0, 50.0))
        ]
    );
    assert!(
        pousser_en_ecrivant(&a, "t", au_bas(&a, "t", 110.0)).is_empty(),
        "rien n'atteint rien"
    );
}

/// **Par le journal** (fiche 145) : à chaque lettre, le voisin s'écarte ; effacer le fait remonter
/// à sa place ; un seul `Ctrl+Z` rend tout.
#[test]
fn test_pousser_pendant_l_ecriture_par_le_journal() {
    let mut store = Store::new("essai");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, texte("t", (0.0, 0.0, 200.0, 100.0), None));
    store.add_annotation(&board, texte("dessous", (0.0, 130.0, 200.0, 60.0), None));
    let haut = |s: &Store| {
        let b = s.active_board().expect("le tableau");
        bas_de(&b.annotations, "dessous") - 60.0
    };
    let mut origines = vec![("t".to_string(), Rect::new(0.0, 0.0, 200.0, 100.0))];
    store.begin_live_edit();
    for bas in [150.0, 200.0] {
        store.set_annotation_rect(&board, "t", Rect::new(0.0, 0.0, 200.0, bas));
        store.pousser_en_ecrivant(&board, &mut origines, "t");
    }
    assert_eq!(haut(&store), 230.0, "au contact, l'écart gardé");
    let bas_du_texte = bas_de(&store.active_board().expect("le tableau").annotations, "t");
    assert_eq!(bas_du_texte, 200.0, "le texte écrit garde sa hauteur");
    store.set_annotation_rect(&board, "t", Rect::new(0.0, 0.0, 200.0, 120.0));
    store.pousser_en_ecrivant(&board, &mut origines, "t");
    assert_eq!(haut(&store), 150.0, "effacer le fait remonter");
    store.set_annotation_rect(&board, "t", Rect::new(0.0, 0.0, 200.0, 100.0));
    store.pousser_en_ecrivant(&board, &mut origines, "t");
    assert_eq!(haut(&store), 130.0, "jusqu'à sa place de départ");
    // Revenu, il est oublié : une autre main le bouge, l'écriture ne le ramène pas.
    store.set_annotation_rect(&board, "dessous", Rect::new(0.0, 400.0, 200.0, 60.0));
    store.set_annotation_rect(&board, "t", Rect::new(0.0, 0.0, 200.0, 110.0));
    store.pousser_en_ecrivant(&board, &mut origines, "t");
    assert_eq!(haut(&store), 400.0, "là où l'autre main l'a mis");
    store.set_annotation_rect(&board, "dessous", Rect::new(0.0, 130.0, 200.0, 60.0));
    store.set_annotation_rect(&board, "t", Rect::new(0.0, 0.0, 200.0, 180.0));
    store.pousser_en_ecrivant(&board, &mut origines, "t");
    store.end_live_edit();
    assert_eq!(haut(&store), 210.0);
    assert!(store.undo());
    assert_eq!(haut(&store), 130.0, "un seul Ctrl+Z");
}

/// Les voisins poussés de `id` devenu `neuve` : (id, boîte neuve).
fn pousses_vers(annotations: &[Annotation], id: &str, neuve: Rect) -> Vec<(String, Rect)> {
    (voisins_pousses(annotations, id, neuve).into_iter())
        .map(|(rang, r)| (annotations[rang].id().to_string(), r))
        .collect()
}

/// **Fiche 198 — un texte libre qui s'élargit écarte son voisin de droite**, du strict nécessaire,
/// et celui-ci pousse le suivant ; ce qui était en bas à droite descend au lieu d'aller à droite ;
/// ce qui était à droite mais plus haut que ce qu'il garde de hauteur ne bouge pas.
#[test]
fn test_pousser_198_le_voisin_de_droite_s_ecarte_quand_le_texte_s_elargit() {
    let a = [
        texte("t", (0.0, 0.0, 200.0, 100.0), None),
        texte("droite", (240.0, 20.0, 100.0, 50.0), None),
        texte("encore", (360.0, 0.0, 100.0, 40.0), None),
        texte("bas-droite", (260.0, 130.0, 100.0, 50.0), None),
        texte("dessous", (0.0, 150.0, 100.0, 50.0), None),
    ];
    assert!(
        pousses_vers(&a, "t", Rect::new(0.0, 0.0, 210.0, 100.0)).is_empty(),
        "l'écart de 40 tient encore"
    );
    // Plus large de 100, et une ligne de plus : 300 de large, 140 de haut.
    assert_eq!(
        pousses_vers(&a, "t", Rect::new(0.0, 0.0, 300.0, 140.0)),
        vec![
            ("bas-droite".into(), Rect::new(260.0, 170.0, 100.0, 50.0)),
            ("dessous".into(), Rect::new(0.0, 170.0, 100.0, 50.0)),
            ("droite".into(), Rect::new(330.0, 20.0, 100.0, 50.0)),
            ("encore".into(), Rect::new(450.0, 0.0, 100.0, 40.0)),
        ]
    );
}

/// **Fiche 198, l'étage du dessus** : la membrane grandit à droite jusqu'au texte élargi (+ l'écart
/// du cadre) et écarte à son tour son voisin de droite ; un texte qui dépassait déjà son bas sans
/// avancer de ce côté ne la fait pas descendre.
#[test]
fn test_pousser_198_la_membrane_grandit_a_droite_et_pousse_les_siens() {
    let a = [
        membrane("m", (0.0, 0.0, 300.0, 120.0), None),
        texte("t", (10.0, 10.0, 200.0, 100.0), Some("m")),
        texte("voisin", (320.0, 0.0, 100.0, 50.0), None),
    ];
    let faits = pousser_en_ecrivant(&a, "t", Rect::new(10.0, 10.0, 400.0, 100.0));
    assert_eq!(
        faits,
        vec![
            (0, Rect::new(0.0, 0.0, 410.0 + MARGE_DE_MEMBRANE, 120.0)),
            (2, Rect::new(430.0 + MARGE_DE_MEMBRANE, 0.0, 100.0, 50.0))
        ]
    );
}

/// **Fiche 198, par le journal** : le voisin de droite s'écarte, revient quand le texte se
/// resserre, et un seul `Ctrl+Z` rend tout.
#[test]
fn test_pousser_198_par_le_journal_le_voisin_de_droite_revient() {
    let mut store = Store::new("essai");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, texte("t", (0.0, 0.0, 200.0, 100.0), None));
    store.add_annotation(&board, texte("droite", (230.0, 0.0, 100.0, 60.0), None));
    let gauche = |s: &Store| {
        let b = s.active_board().expect("le tableau");
        let r = b.annotations.iter().find(|a| a.id() == "droite");
        r.and_then(Annotation::rect).expect("une boîte").left
    };
    let mut origines = vec![("t".to_string(), Rect::new(0.0, 0.0, 200.0, 100.0))];
    store.begin_live_edit();
    store.set_annotation_rect(&board, "t", Rect::new(0.0, 0.0, 400.0, 100.0));
    store.pousser_en_ecrivant(&board, &mut origines, "t");
    assert_eq!(gauche(&store), 430.0, "au contact, l'écart gardé");
    store.set_annotation_rect(&board, "t", Rect::new(0.0, 0.0, 200.0, 100.0));
    store.pousser_en_ecrivant(&board, &mut origines, "t");
    assert_eq!(gauche(&store), 230.0, "resserré, il revient");
    store.set_annotation_rect(&board, "t", Rect::new(0.0, 0.0, 300.0, 100.0));
    store.pousser_en_ecrivant(&board, &mut origines, "t");
    store.end_live_edit();
    assert_eq!(gauche(&store), 330.0);
    assert!(store.undo());
    assert_eq!(gauche(&store), 230.0, "un seul Ctrl+Z");
}

/// **Des boîtes qui se touchent seulement par le bord ne se poussent pas** (singe du 06/12) :
/// ni à droite, ni à gauche du pousseur élargi.
#[test]
fn test_pousser_le_contact_par_le_bord_ne_pousse_pas() {
    let a = [
        texte("t", (0.0, 0.0, 200.0, 100.0), None),
        texte("droit", (200.0, 140.0, 100.0, 50.0), None),
        texte("gauche", (-100.0, 140.0, 100.0, 50.0), None),
    ];
    let neuve = Rect::new(0.0, 0.0, 200.0, 150.0);
    assert!(pousses_vers(&a, "t", neuve).is_empty());
}

/// **La membrane ne grandit que du côté où le texte avance** : un texte qui dépassait déjà à droite
/// ne l'élargit pas quand il descend ; l'élargie garde son coin (largeur comptée depuis sa gauche).
#[test]
fn test_pousser_la_membrane_grandit_seulement_du_cote_qui_avance() {
    let m = Rect::new(100.0, 0.0, 500.0, 400.0);
    let a = [
        texte("gros", (0.0, 2000.0, 10000.0, 10.0), None),
        membrane("m", (100.0, 0.0, 500.0, 400.0), None),
        texte("t", (130.0, 42.0, 500.0, 300.0), Some("m")),
    ];
    // Il s'élargit : sa droite passe de 630 à 730.
    let faits = pousser_en_ecrivant(&a, "t", Rect::new(130.0, 42.0, 600.0, 300.0));
    assert_eq!(
        faits,
        vec![(
            1,
            Rect::new(m.left, m.top, 730.0 + MARGE_DE_MEMBRANE - m.left, 400.0)
        )]
    );
    // Il descend seulement : sa droite, à 630, dépassait déjà la membrane (600) sans avancer.
    let faits = pousser_en_ecrivant(&a, "t", Rect::new(130.0, 42.0, 500.0, 360.0));
    assert_eq!(
        faits,
        vec![(
            1,
            Rect::new(m.left, m.top, 500.0, 402.0 + MARGE_DE_MEMBRANE)
        )]
    );
    // Il s'élargit seulement : son bas, à 500, dépassait déjà (400) sans avancer.
    let b = [
        texte("gros", (0.0, 2000.0, 10000.0, 10.0), None),
        membrane("m", (100.0, 0.0, 500.0, 400.0), None),
        texte("t", (130.0, 200.0, 440.0, 300.0), Some("m")),
    ];
    let faits = pousser_en_ecrivant(&b, "t", Rect::new(130.0, 200.0, 500.0, 300.0));
    assert_eq!(
        faits,
        vec![(
            1,
            Rect::new(m.left, m.top, 630.0 + MARGE_DE_MEMBRANE - m.left, 400.0)
        )]
    );
}

/// **Hors du journal, au chargement** : le bas du texte pousse celui de sa membrane.
#[test]
fn test_pousser_dans_le_tableau_descend_la_membrane() {
    let mut store = Store::new("charge");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, membrane("m", (0.0, 0.0, 500.0, 400.0), None));
    store.add_annotation(&board, texte("t", (30.0, 42.0, 440.0, 300.0), Some("m")));
    let b = store
        .project
        .boards
        .iter_mut()
        .find(|b| b.id == board)
        .expect("le tableau");
    pousser_dans_le_tableau(b, "t", 450.0);
    assert_eq!(bas_de(&b.annotations, "m"), 450.0 + MARGE_DE_MEMBRANE);
}

/// **Ce qui n'est plus poussé est oublié des origines** : deux voisins en cascade ; resserré, le
/// second revient et sort de la liste, le premier y reste.
#[test]
fn test_pousser_oublie_ce_qui_n_est_plus_pousse() {
    let mut store = Store::new("oubli");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, texte("t", (0.0, 0.0, 200.0, 100.0), None));
    store.add_annotation(&board, texte("d1", (0.0, 130.0, 200.0, 60.0), None));
    store.add_annotation(&board, texte("d2", (0.0, 330.0, 200.0, 60.0), None));
    let mut origines = vec![("t".to_string(), Rect::new(0.0, 0.0, 200.0, 100.0))];
    let a_des = |o: &[(String, Rect)], id: &str| o.iter().any(|x| x.0 == id);
    store.begin_live_edit();
    store.set_annotation_rect(&board, "t", Rect::new(0.0, 0.0, 200.0, 300.0));
    store.pousser_en_ecrivant(&board, &mut origines, "t");
    assert!(
        a_des(&origines, "d1") && a_des(&origines, "d2"),
        "{origines:?}"
    );
    store.set_annotation_rect(&board, "t", Rect::new(0.0, 0.0, 200.0, 150.0));
    store.pousser_en_ecrivant(&board, &mut origines, "t");
    store.end_live_edit();
    assert!(a_des(&origines, "d1"), "encore poussé : {origines:?}");
    assert!(!a_des(&origines, "d2"), "revenu, oublié : {origines:?}");
}

/// **Ce qui est seulement déplacé garde sa taille telle quelle** (singe du 06/12) : un voisin à
/// largeur automatique descend sans que la poussée lui écrive une largeur ; une membrane qui grandit,
/// elle, prend sa taille neuve.
#[test]
fn test_pousser_par_le_journal_deplace_sans_figer_la_taille_et_fait_grandir_la_membrane() {
    let mut store = Store::new("taille");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, texte("t", (0.0, 0.0, 200.0, 100.0), None));
    store.add_annotation(&board, Annotation::text("auto", 0.0, 130.0, "libre"));
    let largeur_auto = |s: &Store| match s.project.annotation(&board, "auto") {
        Some(Annotation::Text { width, y, .. }) => (*width, *y),
        _ => panic!("le texte"),
    };
    assert_eq!(
        largeur_auto(&store).0,
        None,
        "point de départ : largeur automatique"
    );
    let mut origines = vec![("t".to_string(), Rect::new(0.0, 0.0, 200.0, 100.0))];
    store.begin_live_edit();
    store.set_annotation_rect(&board, "t", Rect::new(0.0, 0.0, 200.0, 300.0));
    store.pousser_en_ecrivant(&board, &mut origines, "t");
    store.end_live_edit();
    let (largeur, y) = largeur_auto(&store);
    assert!(y > 130.0, "il est descendu : {y}");
    assert_eq!(
        largeur, None,
        "déplacé seulement : sa taille n'est pas figée"
    );

    let mut store = Store::new("membrane");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, membrane("m", (0.0, 0.0, 300.0, 230.0), None));
    store.add_annotation(&board, texte("t", (10.0, 10.0, 200.0, 100.0), Some("m")));
    store.add_annotation(
        &board,
        texte("frere", (10.0, 140.0, 200.0, 60.0), Some("m")),
    );
    let mut origines = vec![("t".to_string(), Rect::new(10.0, 10.0, 200.0, 100.0))];
    store.begin_live_edit();
    store.set_annotation_rect(&board, "t", Rect::new(10.0, 10.0, 200.0, 140.0));
    store.pousser_en_ecrivant(&board, &mut origines, "t");
    store.end_live_edit();
    let m = store
        .project
        .annotation(&board, "m")
        .and_then(Annotation::rect);
    assert_eq!(
        m,
        Some(Rect::new(0.0, 0.0, 300.0, 240.0 + MARGE_DE_MEMBRANE)),
        "la membrane a grandi"
    );

    // Elle grandit aussi par la seule largeur.
    let mut store = Store::new("large");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, membrane("m", (0.0, 0.0, 300.0, 120.0), None));
    store.add_annotation(&board, texte("t", (10.0, 10.0, 200.0, 100.0), Some("m")));
    let mut origines = vec![("t".to_string(), Rect::new(10.0, 10.0, 200.0, 100.0))];
    store.begin_live_edit();
    store.set_annotation_rect(&board, "t", Rect::new(10.0, 10.0, 400.0, 100.0));
    store.pousser_en_ecrivant(&board, &mut origines, "t");
    store.end_live_edit();
    let m = store
        .project
        .annotation(&board, "m")
        .and_then(Annotation::rect);
    assert_eq!(
        m,
        Some(Rect::new(0.0, 0.0, 410.0 + MARGE_DE_MEMBRANE, 120.0)),
        "plus large"
    );
}

/// **Une autre main bouge un voisin pendant que la poussée le tient** (🐞 70) : le voisin est déjà
/// poussé (ses origines sont gardées) ; un agent, un participant ou un `Ctrl+Z` le met ailleurs ;
/// l'image suivante ne doit pas l'écraser de ce que la loi lui donnait depuis son ancienne origine.
#[test]
fn test_pousser_70_un_voisin_bouge_par_une_autre_main_pendant_la_poussee_reste_la() {
    let mut store = Store::new("essai");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, texte("t", (0.0, 0.0, 200.0, 100.0), None));
    store.add_annotation(&board, texte("dessous", (0.0, 130.0, 200.0, 60.0), None));
    let haut = |s: &Store| {
        let b = s.active_board().expect("le tableau");
        bas_de(&b.annotations, "dessous") - 60.0
    };
    let mut origines = vec![("t".to_string(), Rect::new(0.0, 0.0, 200.0, 100.0))];
    store.begin_live_edit();
    store.set_annotation_rect(&board, "t", Rect::new(0.0, 0.0, 200.0, 150.0));
    store.pousser_en_ecrivant(&board, &mut origines, "t");
    assert_eq!(haut(&store), 180.0, "poussé");
    store.set_annotation_rect(&board, "dessous", Rect::new(0.0, 500.0, 200.0, 60.0));
    store.set_annotation_rect(&board, "t", Rect::new(0.0, 0.0, 200.0, 160.0));
    store.pousser_en_ecrivant(&board, &mut origines, "t");
    store.end_live_edit();
    assert_eq!(haut(&store), 500.0, "là où l'autre main l'a mis");
}

/// Le décor des épreuves du 🐞 70 : `t` s'allonge à 150, `dessous` (130, haut 60) est poussé à 180.
/// Rend le tableau, le journal ouvert, et les origines gardées.
fn decor_70() -> (Store, String, Vec<(String, Rect)>) {
    let mut store = Store::new("essai");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, texte("t", (0.0, 0.0, 200.0, 100.0), None));
    store.add_annotation(&board, texte("dessous", (0.0, 130.0, 200.0, 60.0), None));
    let mut origines = vec![("t".to_string(), Rect::new(0.0, 0.0, 200.0, 100.0))];
    store.begin_live_edit();
    store.set_annotation_rect(&board, "t", Rect::new(0.0, 0.0, 200.0, 150.0));
    store.pousser_en_ecrivant(&board, &mut origines, "t");
    (store, board, origines)
}

fn boite_de(store: &Store, id: &str) -> Option<Rect> {
    let b = store.active_board()?;
    b.annotations.iter().find(|a| a.id() == id)?.rect()
}

/// (i) L'autre main **retire** un poussé : rien ne le ressuscite ; elle en **ajoute** un sous le
/// bord : la loi le pousse comme n'importe quel voisin.
#[test]
fn test_pousser_70_retirer_ou_ajouter_pendant_la_poussee() {
    let (mut store, board, mut origines) = decor_70();
    store.remove_annotations(&board, &["dessous"]);
    store.add_annotation(&board, texte("neuf", (0.0, 160.0, 200.0, 40.0), None));
    store.set_annotation_rect(&board, "t", Rect::new(0.0, 0.0, 200.0, 170.0));
    store.pousser_en_ecrivant(&board, &mut origines, "t");
    assert!(
        boite_de(&store, "dessous").is_none(),
        "retiré, il reste retiré"
    );
    assert_eq!(
        boite_de(&store, "neuf").map(|r| r.top),
        Some(200.0),
        "ajouté, il est poussé"
    );
}

/// (ii) L'autre main ne change que la **taille** d'un poussé : la taille reste ; le haut reste celui
/// de la loi.
#[test]
fn test_pousser_70_la_taille_changee_par_une_autre_main_reste() {
    let (mut store, board, mut origines) = decor_70();
    let r = boite_de(&store, "dessous").expect("poussé");
    store.set_annotation_rect(&board, "dessous", Rect { height: 90.0, ..r });
    store.set_annotation_rect(&board, "t", Rect::new(0.0, 0.0, 200.0, 160.0));
    store.pousser_en_ecrivant(&board, &mut origines, "t");
    let r = boite_de(&store, "dessous").expect("poussé");
    assert_eq!(r.height, 90.0, "la taille de l'autre main");
    assert_eq!(r.top, 190.0, "la loi, depuis la place d'aujourd'hui");
}

/// (iii) L'autre main pose un poussé **exactement** où la dernière image l'avait écrit : le signal
/// ne voit rien — et c'est juste, il n'y a rien à voir : le nœud est où la loi le veut, et reste
/// lié à son origine (le bord qui recule le lui rend).
#[test]
fn test_pousser_70_poser_exactement_la_place_ecrite_ne_se_voit_pas() {
    let (mut store, board, mut origines) = decor_70();
    let r = boite_de(&store, "dessous").expect("poussé");
    store.set_annotation_rect(&board, "dessous", r);
    store.set_annotation_rect(&board, "t", Rect::new(0.0, 0.0, 200.0, 100.0));
    store.pousser_en_ecrivant(&board, &mut origines, "t");
    assert_eq!(boite_de(&store, "dessous").map(|r| r.top), Some(130.0));
}

/// **Au bit près** (🐞 70) : un voisin déplacé par une autre main au milieu du geste donne, à
/// l'image suivante, les mêmes boîtes qu'un geste neuf commencé après ce déplacement.
#[test]
fn test_pousser_70_le_geste_continue_egale_le_geste_commence_apres() {
    let (mut a, board, mut origines) = decor_70();
    let ailleurs = Rect::new(0.0, 300.0, 200.0, 60.0);
    a.set_annotation_rect(&board, "dessous", ailleurs);
    a.set_annotation_rect(&board, "t", Rect::new(0.0, 0.0, 200.0, 190.0));
    a.pousser_en_ecrivant(&board, &mut origines, "t");
    let mut b = Store::new("essai");
    let board_b = b.project.active_board_id.clone();
    b.add_annotation(&board_b, texte("t", (0.0, 0.0, 200.0, 100.0), None));
    b.add_annotation(&board_b, texte("dessous", (0.0, 300.0, 200.0, 60.0), None));
    let mut origines_b = vec![("t".to_string(), Rect::new(0.0, 0.0, 200.0, 100.0))];
    b.begin_live_edit();
    b.set_annotation_rect(&board_b, "t", Rect::new(0.0, 0.0, 200.0, 190.0));
    b.pousser_en_ecrivant(&board_b, &mut origines_b, "t");
    for id in ["t", "dessous"] {
        let (x, y) = (boite_de(&a, id).expect("a"), boite_de(&b, id).expect("b"));
        let bits = |r: Rect| [r.left, r.top, r.width, r.height].map(f64::to_bits);
        assert_eq!(bits(x), bits(y), "{id}");
    }
    assert_eq!(
        boite_de(&a, "dessous").map(|r| r.top),
        Some(300.0),
        "là où l autre main l a mis"
    );
}

/// **Le travail du balayage, compté, pas chronométré** (🐞 69, fiche 299) : six mille cartes en
/// 100 colonnes, poussées par un cadre qui les couvre ; chaque voisin ne relit que les pousseurs de
/// ses colonnes — ~660 000 mesurés (60 lignes par colonne), pas les 18 millions (6 000² / 2) d'un
/// balayage qui relit tout. Un nombre, le même sur toutes les machines.
#[test]
fn test_pousser_299_six_mille_voisins_ne_relisent_pas_tous_les_pousseurs() {
    let voisins: Vec<(usize, Rect)> = (0..6000)
        .map(|i| {
            let (x, y) = (f64::from(i % 100) * 70.0, 10.0 + f64::from(i / 100) * 50.0);
            (i as usize, Rect::new(x, y, 60.0, 40.0))
        })
        .collect();
    let cadre = Rect::new(0.0, -100.0, 7000.0, 100.0);
    let neuve = Rect::new(0.0, -100.0, 7000.0, 160.0);
    let (poussees, lectures) = balayer_compte(&voisins, cadre, neuve);
    assert_eq!(poussees.len(), 6000, "tout le mur descend");
    assert!(
        lectures <= 1_000_000,
        "{lectures} pousseurs relus pour 6 000 voisins : le balayage relit trop"
    );
}
