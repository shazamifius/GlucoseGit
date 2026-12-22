use super::super::Lien;
use super::{segment_traverse, Appartenance, Cadres};
use crate::geometry::Rect;
use crate::store::Store;
use crate::types::{Annotation, Point2D};

fn tableau() -> (Store, String) {
    let store = Store::new("verifier");
    let board = store.project.active_board_id.clone();
    (store, board)
}

fn texte(store: &mut Store, board: &str, id: &str, x: f64, y: f64) {
    store.add_annotation(board, Annotation::text(id, x, y, id));
}

fn relier(store: &mut Store, board: &str, id: &str, de: &str, a: &str) {
    let lien = Lien {
        id,
        source: de,
        cible: a,
        passage_source: None,
        passage_cible: None,
        relation: None,
        texte: None,
    };
    store.relier_pour_un_agent(board, lien).expect("la flèche");
}

/// Des nœuds bien rangés, une membrane qui les contient et le sait, une flèche entre eux : rien.
#[test]
fn verifier_un_tableau_propre_ne_dit_rien() {
    let (mut store, board) = tableau();
    store.add_annotation(
        &board,
        Annotation::membrane("m", -100.0, -100.0, 1200.0, 600.0),
    );
    texte(&mut store, &board, "a", 0.0, 0.0);
    texte(&mut store, &board, "b", 600.0, 0.0);
    for id in ["a", "b"] {
        store.update_annotation(&board, id, |n| n.set_membrane_id(Some("m".into())));
    }
    relier(&mut store, &board, "f", "a", "b");
    let constat = store.verifier_le_tableau(&board).expect("le tableau");
    assert!(constat.est_propre(), "{constat:?}");
}

/// Deux textes qui se recouvrent ; un texte à cheval sur une membrane.
#[test]
fn verifier_les_chevauchements_et_ce_qui_est_a_cheval() {
    let (mut store, board) = tableau();
    texte(&mut store, &board, "a", 0.0, 0.0);
    texte(&mut store, &board, "b", 100.0, 10.0);
    store.add_annotation(&board, Annotation::membrane("m", 1000.0, 0.0, 400.0, 300.0));
    texte(&mut store, &board, "c", 900.0, 50.0);
    let constat = store.verifier_le_tableau(&board).expect("le tableau");
    let paires: Vec<(&str, &str)> = (constat.chevauchements.iter())
        .map(|(p, q)| (p.as_str(), q.as_str()))
        .collect();
    assert_eq!(paires, [("a", "b"), ("m", "c")]);
}

/// **Dedans à l'œil, dehors pour l'IA** (le 26/11, deux membranes à 98 % dans « 🐞 ») — et
/// l'inverse : rangé dans une membrane qu'il a quittée.
#[test]
fn verifier_les_appartenances_contredites() {
    let (mut store, board) = tableau();
    store.add_annotation(&board, Annotation::membrane("m", 0.0, 0.0, 800.0, 600.0));
    store.add_annotation(&board, Annotation::membrane("n", 50.0, 50.0, 300.0, 300.0));
    texte(&mut store, &board, "dedans", 80.0, 100.0);
    texte(&mut store, &board, "parti", 2000.0, 0.0);
    store.update_annotation(&board, "n", |a| a.set_membrane_id(Some("m".into())));
    store.update_annotation(&board, "parti", |a| a.set_membrane_id(Some("m".into())));
    // « dedans » n'a pas de membrane pour l'IA : à l'œil, la plus petite qui le contient, « n ».
    store.update_annotation(&board, "dedans", |a| a.set_membrane_id(None));
    let constat = store.verifier_le_tableau(&board).expect("le tableau");
    assert_eq!(
        constat.appartenances,
        [
            Appartenance {
                id: "dedans".into(),
                a_l_oeil: Some("n".into()),
                pour_l_ia: None
            },
            Appartenance {
                id: "parti".into(),
                a_l_oeil: None,
                pour_l_ia: Some("m".into())
            },
        ]
    );
}

/// **Le tracé dessiné, pas la droite des bouts** : un texte entre deux autres, la flèche qui les
/// relie le contourne — rien ; un coude posé au milieu de lui, elle le traverse.
#[test]
fn verifier_une_fleche_mesuree_sur_son_trace() {
    let (mut store, board) = tableau();
    texte(&mut store, &board, "a", 0.0, 0.0);
    texte(&mut store, &board, "milieu", 600.0, 0.0);
    texte(&mut store, &board, "b", 1200.0, 0.0);
    relier(&mut store, &board, "f", "a", "b");
    let constat = store.verifier_le_tableau(&board).expect("le tableau");
    assert!(constat.traversees.is_empty(), "contournée : {constat:?}");
    let centre = store.boite_d_un_noeud(&board, "milieu").expect("le milieu");
    let coude = Point2D {
        x: centre.left + centre.width / 2.0,
        y: centre.top + centre.height / 2.0,
    };
    store.update_annotation(&board, "f", |a| {
        if let Annotation::Arrow { waypoints, .. } = a {
            waypoints.push(coude);
        }
    });
    let constat = store.verifier_le_tableau(&board).expect("le tableau");
    assert_eq!(
        constat.traversees,
        [("f".to_string(), vec!["milieu".to_string()])]
    );
}

/// **Sortir de la membrane de sa source n'est pas la traverser** ; en traverser une autre, si.
#[test]
fn verifier_une_fleche_qui_sort_de_sa_membrane() {
    let (mut store, board) = tableau();
    store.add_annotation(
        &board,
        Annotation::membrane("chez-a", -50.0, -50.0, 400.0, 300.0),
    );
    texte(&mut store, &board, "a", 0.0, 0.0);
    store.update_annotation(&board, "a", |n| n.set_membrane_id(Some("chez-a".into())));
    store.add_annotation(
        &board,
        Annotation::membrane("passage", 500.0, -400.0, 200.0, 1000.0),
    );
    texte(&mut store, &board, "b", 1000.0, 0.0);
    relier(&mut store, &board, "f", "a", "b");
    let constat = store.verifier_le_tableau(&board).expect("le tableau");
    let traverses: Vec<&str> = (constat.traversees.iter())
        .flat_map(|(_, ids)| ids.iter().map(String::as_str))
        .collect();
    assert!(!traverses.contains(&"chez-a"), "{constat:?}");
    assert!(constat.traversees.is_empty(), "{constat:?}");
    // Le tracé dessiné (fiche 229, bulle 26) : il sort tout droit de « chez-a », qui contient sa
    // source, et longe « passage », qui ne contient aucun de ses bouts, au lieu de le couper.
    let fleche = (store.active_board().expect("le tableau").annotations.iter())
        .find(|a| a.id() == "f")
        .cloned()
        .expect("la flèche");
    let tableau = store.active_board().expect("le tableau");
    let cadres = Cadres::de(tableau);
    let regard = super::Regard::de(tableau, &cadres, None);
    let morceaux =
        crate::arrow::morceaux_with(&fleche, &regard as &dyn crate::arrow::Noeuds).expect("tracé");
    let brisee = crate::arrow::trace::aplatir(&morceaux, 1.0);
    let boite = |id: &str| store.boite_d_un_noeud(&board, id).expect(id);
    let coupe = |r: Rect| brisee.windows(2).any(|s| segment_traverse(s[0], s[1], r));
    assert!(
        !coupe(boite("passage")),
        "la flèche coupe « passage » : {brisee:?}"
    );
    assert!(
        coupe(boite("chez-a")),
        "elle ne sort plus de sa membrane : {brisee:?}"
    );
}

/// **D'un texte vers la membrane qui le contient** (le 03/12, « arrow-cec2-2722 » : il visait le
/// centre de la membrane puis finissait à son bord opposé, en retraversant son propre texte).
/// La flèche va de son nœud au bord le plus proche, de l'intérieur — dans les deux sens.
#[test]
fn verifier_une_fleche_entre_un_noeud_et_sa_membrane() {
    for (de, a) in [("a", "m"), ("m", "a")] {
        let (mut store, board) = tableau();
        store.add_annotation(&board, Annotation::membrane("m", 0.0, 0.0, 1500.0, 900.0));
        // Le texte est à droite du centre : le bord le plus proche est à sa droite.
        texte(&mut store, &board, "a", 1100.0, 300.0);
        store.update_annotation(&board, "a", |n| n.set_membrane_id(Some("m".into())));
        relier(&mut store, &board, "f", de, a);
        let constat = store.verifier_le_tableau(&board).expect("le tableau");
        assert!(constat.traversees.is_empty(), "{de} → {a} : {constat:?}");
        let boite = store.boite_d_un_noeud(&board, "a").expect("a");
        let tableau = store.active_board().expect("le tableau");
        let fleche = (tableau.annotations.iter())
            .find(|n| matches!(n, Annotation::Arrow { .. }))
            .expect("la flèche");
        let cadres = Cadres::de(tableau);
        let regard = super::Regard::de(tableau, &cadres, None);
        let points =
            crate::arrow::path_with(fleche, &regard as &dyn crate::arrow::Noeuds).expect("tracé");
        // Les deux bouts du même côté du texte : entre son bord droit et celui de la membrane.
        assert!(
            (points.iter()).all(|p| p.0 >= boite.right() && p.0 <= 1500.0),
            "{de} → {a} : {points:?} / {boite:?}"
        );
    }
}

/// Liang et Barsky : traverser, passer à côté, longer un bord, finir avant.
#[test]
fn verifier_un_segment_et_une_boite() {
    let r = Rect::new(0.0, 0.0, 100.0, 100.0);
    assert!(
        segment_traverse((-50.0, 50.0), (150.0, 50.0), r),
        "de part en part"
    );
    assert!(
        segment_traverse((50.0, 50.0), (50.0, 300.0), r),
        "depuis l'intérieur"
    );
    assert!(
        !segment_traverse((-50.0, 150.0), (150.0, 150.0), r),
        "à côté"
    );
    assert!(
        !segment_traverse((-50.0, 0.0), (150.0, 0.0), r),
        "le long du bord"
    );
    assert!(
        !segment_traverse((-50.0, 50.0), (-1.0, 50.0), r),
        "finit avant"
    );
    assert!(
        !segment_traverse((-50.0, 50.0), (0.0, 50.0), r),
        "finit sur le bord"
    );
    assert!(
        segment_traverse((-50.0, -50.0), (150.0, 150.0), r),
        "en diagonale"
    );
}

/// Un tableau n'est propre que si ses trois constats sont vides : un seul suffit à le salir.
#[test]
fn verifier_un_constat_sale_par_un_seul_champ() {
    use super::Constat;
    assert!(Constat::default().est_propre());
    let paire = vec![("a".to_string(), "b".to_string())];
    let sale = [
        Constat {
            chevauchements: paire.clone(),
            ..Constat::default()
        },
        Constat {
            appartenances: vec![Appartenance {
                id: "a".into(),
                a_l_oeil: None,
                pour_l_ia: Some("m".into()),
            }],
            ..Constat::default()
        },
        Constat {
            traversees: vec![("f".into(), vec!["a".into()])],
            ..Constat::default()
        },
        Constat {
            superpositions: vec![("f".into(), "g".into())],
            ..Constat::default()
        },
    ];
    for c in sale {
        assert!(!c.est_propre(), "{c:?}");
    }
}

/// Le regard du dessin ne rend que les obstacles qui touchent la zone, bords compris : un
/// obstacle qui échoue à une seule des quatre comparaisons est écarté.
#[test]
fn verifier_les_obstacles_du_regard_touchent_la_zone_bords_compris() {
    use super::Regard;
    use crate::arrow::Noeuds;
    use crate::types::Board;
    let board = Board::new("b", "b");
    let zone = Rect::new(100.0, 100.0, 100.0, 100.0);
    let dedans = Rect::new(120.0, 120.0, 10.0, 10.0);
    let contre_a_gauche = Rect::new(50.0, 120.0, 50.0, 10.0);
    let contre_en_haut = Rect::new(120.0, 50.0, 10.0, 50.0);
    let contre_a_droite = Rect::new(200.0, 120.0, 10.0, 10.0);
    let contre_en_bas = Rect::new(120.0, 200.0, 10.0, 10.0);
    // Chacun échoue à une seule comparaison.
    let a_gauche = Rect::new(0.0, 120.0, 99.0, 10.0);
    let en_haut = Rect::new(120.0, 0.0, 10.0, 99.0);
    let a_droite = Rect::new(201.0, 120.0, 10.0, 10.0);
    let en_bas = Rect::new(120.0, 201.0, 10.0, 10.0);
    let cadres = Cadres::de(&board);
    let regard = Regard {
        board: &board,
        obstacles: vec![
            dedans,
            contre_a_gauche,
            contre_en_haut,
            contre_a_droite,
            contre_en_bas,
            a_gauche,
            en_haut,
            a_droite,
            en_bas,
        ],
        ..Regard::de(&board, &cadres, None)
    };
    let mut sortie = Vec::new();
    regard.obstacles(zone, &mut sortie);
    assert_eq!(
        sortie,
        [
            dedans,
            contre_a_gauche,
            contre_en_haut,
            contre_a_droite,
            contre_en_bas
        ]
    );
}

/// Toucher un coin n'est pas traverser, et un segment qui monte vers la boîte la traverse.
#[test]
fn verifier_un_segment_qui_effleure_un_coin_ou_qui_monte() {
    let r = Rect::new(0.0, 0.0, 100.0, 100.0);
    assert!(
        !segment_traverse((-50.0, 50.0), (50.0, -50.0), r),
        "effleure le coin"
    );
    assert!(
        segment_traverse((-50.0, 150.0), (150.0, 50.0), r),
        "monte de biais dans la boîte"
    );
    assert!(
        !segment_traverse((-50.0, 250.0), (150.0, 150.0), r),
        "passe dessous"
    );
}

/// **🐞 146 — deux flèches qui partagent un trait** : le contrôleur les nomme, une fois ; deux
/// flèches parallèles à 20 unités l'une de l'autre, ou qui se suivent sans se chevaucher, non.
#[test]
fn bug_146_deux_fleches_sur_le_meme_trait_se_superposent() {
    let (mut store, board) = tableau();
    for (id, x1, y1, x2, y2) in [
        ("f", 0.0, 0.0, 200.0, 0.0),
        ("g", 100.0, 0.0, 300.0, 0.0),
        ("h", 100.0, 20.0, 300.0, 20.0),
        ("i", 300.0, 20.0, 500.0, 20.0),
    ] {
        store.add_annotation(&board, Annotation::arrow(id, x1, y1, x2, y2));
    }
    let constat = store.verifier_le_tableau(&board).expect("le constat");
    assert_eq!(
        constat.superpositions,
        vec![("f".to_string(), "g".to_string())]
    );
    assert!(!constat.est_propre());
}
