//! Tests de l'index spatial — la grille, ses invariants de coût, ses requêtes.

use super::*;

#[test]
fn test_spatial_hash_query() {
    let mut sh = SpatialHash::new(1000.0);
    let items = [
        ("img1", 500.0, 500.0, 100.0, 100.0),
        ("img2", 2500.0, 2500.0, 100.0, 100.0),
    ];
    sh.build(items);

    let visible = sh.query_ids(0.0, 0.0, 1000.0, 1000.0, 0.0);
    assert!(visible.contains("img1"));
    assert!(!visible.contains("img2"));
}

#[test]
fn test_insert_remove_update_incremental() {
    let mut sh = SpatialHash::new(1000.0);
    sh.insert("a", 0.0, 0.0, 10.0, 10.0);
    assert!(sh.contains("a"));
    assert_eq!(sh.len(), 1);

    assert!(sh.update("a", 5000.0, 5000.0, 5010.0, 5010.0));
    assert!(sh.query_rect_refs(0.0, 0.0, 100.0, 100.0, 0.0).is_empty());
    assert!(sh
        .query_rect_refs(4900.0, 4900.0, 5100.0, 5100.0, 0.0)
        .contains("a"));

    assert!(sh.remove("a"));
    assert!(!sh.remove("a"));
    assert!(sh.is_empty());
    assert!(sh
        .query_rect_refs(4900.0, 4900.0, 5100.0, 5100.0, 0.0)
        .is_empty());
}

#[test]
fn test_reindex_same_id_does_not_duplicate() {
    let mut sh = SpatialHash::new(1000.0);
    for _ in 0..10 {
        sh.insert("a", 0.0, 0.0, 10.0, 10.0);
    }
    assert_eq!(sh.len(), 1);
    assert_eq!(sh.query_rect_refs(0.0, 0.0, 100.0, 100.0, 0.0).len(), 1);
    // Une seule écriture de cellule pour 10 insertions identiques (SPAT-1).
    assert_eq!(sh.cell_write_count(), 1);
}

#[test]
fn test_free_slot_is_reused_after_remove() {
    let mut sh = SpatialHash::new(1000.0);
    sh.insert("a", 0.0, 0.0, 10.0, 10.0);
    sh.remove("a");
    sh.insert("b", 0.0, 0.0, 10.0, 10.0);
    assert_eq!(
        sh.slots.len(),
        1,
        "l'emplacement libéré doit être réutilisé"
    );
    let hit = sh.query_rect_refs(0.0, 0.0, 100.0, 100.0, 0.0);
    assert!(hit.contains("b"));
    assert!(!hit.contains("a"));
}

/// **Une photo tournée se range par son englobante** : le coin qui dépasse de sa boîte droite
/// est de la photo, et une requête qui ne touche que lui la trouve (FLECHE-5, et le tri des
/// visibles).
#[test]
fn test_une_photo_tournee_se_range_par_son_englobante() {
    let mut board = crate::types::Board::new("b", "tableau");
    let mut img = crate::types::BoardImage::new("i", 0.0, 0.0, 3000.0, 20.0);
    img.rotation = std::f64::consts::FRAC_PI_2;
    board.images.push(img);
    let mut sh = SpatialHash::new(1000.0);
    sh.index_board(&board);
    // Debout, la photo monte à 1 500 unités ; droite, elle n'en dépasserait pas 10.
    assert!(
        sh.query_rect_refs(-50.0, 1200.0, 50.0, 1400.0, 0.0)
            .contains("i"),
        "le haut de la photo debout"
    );
}

/// **Les rangs des images sont les premiers**, et rien d'autre (LOT-1) : une carte de texte qui entre
/// à l'écran ne doit pas faire croire que les photos ont changé.
#[test]
fn test_visibles_les_rangs_des_images_sont_les_premiers() {
    let mut board = crate::types::Board::new("b", "b");
    board.images = vec![
        crate::types::BoardImage::new("a", 0.0, 0.0, 1.0, 1.0),
        crate::types::BoardImage::new("b", 0.0, 0.0, 1.0, 1.0),
    ];
    let rangs = [0, 1, 2, 3];
    assert_eq!(
        super::Visibles::nouvelles(&rangs, &board).rangs_des_images(),
        [0, 1]
    );
    assert_eq!(
        super::Visibles::nouvelles(&[1], &board).rangs_des_images(),
        [1]
    );
    assert!(super::Visibles::nouvelles(&[2, 3], &board)
        .rangs_des_images()
        .is_empty());
}

/// **GRANDE-1** (bulle 32) : une boîte énorme — une flèche entre deux nœuds très éloignés, un
/// nœud posé à 10¹² — n'écrit pas une entrée par cellule : la grille y laissait 8,8 Go d'un
/// coup. Elle reste trouvable, et une requête aussi grande ne parcourt que ce qui est occupé.
#[test]
fn une_boite_enorme_ne_remplit_pas_la_grille() {
    let mut sh = SpatialHash::new(1000.0);
    sh.insert("petit", 500.0, 500.0, 10.0, 10.0);
    // Cent cellules de côté : dix mille entrées dans la grille, si rien ne la protège.
    let avant = sh.cell_writes;
    sh.insert("moyenne", 0.0, 0.0, 1.0e5, 1.0e5);
    assert!(
        sh.cell_writes - avant <= 2,
        "{} écritures",
        sh.cell_writes - avant
    );
    sh.remove("moyenne");
    let avant = sh.cell_writes;
    sh.insert("enorme", 0.0, 0.0, 3.0e11, 3.0e11);
    assert!(
        sh.cell_writes - avant <= 2,
        "{} écritures",
        sh.cell_writes - avant
    );

    let vu = sh.query_rect_refs(400.0, 400.0, 600.0, 600.0, 0.0);
    assert!(vu.contains("petit") && vu.contains("enorme"));
    // La boîte énorme ne recoupe pas ce coin : elle n'y est pas.
    let ailleurs = sh.query_rect_refs(-9.0e11, -9.0e11, -8.0e11, -8.0e11, 0.0);
    assert!(!ailleurs.contains("enorme"));
    // Une requête immense parcourt les cellules occupées, pas des milliards de cellules.
    let tout = sh.query_rect_refs(-1.0e13, -1.0e13, 1.0e13, 1.0e13, 0.0);
    assert!(tout.contains("petit") && tout.contains("enorme"));

    // La boîte énorme se retire et se déplace comme les autres.
    assert!(sh.update("enorme", 5000.0, 5000.0, 5100.0, 5100.0));
    assert!(!sh
        .query_rect_refs(400.0, 400.0, 600.0, 600.0, 0.0)
        .contains("enorme"));
    assert!(sh
        .query_rect_refs(5000.0, 5000.0, 5100.0, 5100.0, 0.0)
        .contains("enorme"));
    assert!(sh.remove("petit") && !sh.is_empty());
}

// ── Les compteurs et les grandes boîtes, au cordeau (cargo-mutants) ─────────

fn planche(ids: &[&str]) -> crate::types::Board {
    let mut s = crate::store::Store::new("P");
    let b = s.project.active_board_id.clone();
    for (i, id) in ids.iter().enumerate() {
        s.add_annotation(
            &b,
            crate::types::Annotation::text(*id, 100.0 * i as f64, 0.0, "x"),
        );
    }
    s.active_board().expect("un tableau").clone()
}

/// **Les compteurs disent la vérité** : une reconstruction par `clear`, deux écritures pour une
/// boîte à cheval sur deux cellules, un hachage par nœud neuf d'une première passe.
#[test]
fn les_compteurs_comptent() {
    let mut sh = SpatialHash::new(1000.0);
    assert_eq!(sh.rebuild_count(), 0);
    sh.clear();
    assert_eq!(sh.rebuild_count(), 1);
    sh.insert("deux_cellules", 900.0, 0.0, 1100.0, 10.0);
    assert_eq!(sh.cell_write_count(), 2);
    let mut passe = SpatialHash::new(1000.0);
    passe.index_board(&planche(&["a", "b", "c"]));
    assert_eq!(passe.hash_count(), 3);
    // La même passe : plus un seul hachage.
    passe.index_board(&planche(&["a", "b", "c"]));
    assert_eq!(passe.hash_count(), 3);
}

/// **Une boîte énorme coûte une écriture à l'entrée et une à la sortie**, et en retirer une
/// n'emporte pas les autres.
#[test]
fn les_grandes_boites_s_ecrivent_et_s_effacent_une_a_une() {
    let mut sh = SpatialHash::new(1000.0);
    sh.insert("e1", 0.0, 0.0, 3.0e11, 3.0e11);
    assert_eq!(sh.cell_write_count(), 1);
    sh.insert("e2", 0.0, 0.0, 4.0e11, 4.0e11);
    assert_eq!(sh.cell_write_count(), 2);
    assert!(sh.remove("e1"));
    assert_eq!(sh.cell_write_count(), 3);
    let vu = sh.query_rect_refs(10.0, 10.0, 20.0, 20.0, 0.0);
    assert!(vu.contains("e2") && !vu.contains("e1"), "{vu:?}");
}

/// **Une petite boîte : une écriture pour entrer, une pour sortir.**
#[test]
fn une_petite_boite_coute_une_ecriture_a_sortir() {
    let mut sh = SpatialHash::new(1000.0);
    sh.insert("a", 0.0, 0.0, 10.0, 10.0);
    sh.remove("a");
    assert_eq!(sh.cell_write_count(), 2);
}

/// **L'ancien nom d'`insert` insère.**
#[test]
fn insert_bbox_insere() {
    let mut sh = SpatialHash::new(1000.0);
    sh.insert_bbox("a", 0.0, 0.0, 10.0, 10.0);
    assert!(sh.contains("a"));
}

/// **Une insertion en tête et une suppression au milieu** : le nœud qui suit la suppression se
/// retrouve à sa place nue, sans hachage — il n'en coûte que le neuf et le premier décalé.
#[test]
fn un_noeud_apres_une_suppression_se_retrouve_sans_hacher() {
    let mut sh = SpatialHash::new(1000.0);
    sh.index_board(&planche(&["a", "b", "c", "d"]));
    let avant = sh.hash_count();
    sh.index_board(&planche(&["x", "a", "b", "d"]));
    assert_eq!(
        sh.hash_count() - avant,
        2,
        "x, puis a, qui apprend le glissement"
    );
    assert!(sh.contains("d") && !sh.contains("c"));
}

/// **`build` prend des centres et des tailles** : une boîte de 100 centrée en (150, 150) couvre de
/// 100 à 200, soit quatre cellules de côté 100.
#[test]
fn build_lit_un_centre_et_une_taille() {
    let mut sh = SpatialHash::new(100.0);
    sh.build([("a", 150.0, 150.0, 100.0, 100.0)]);
    assert_eq!(sh.cell_write_count(), 4);
    assert!(sh.query_ids(110.0, 110.0, 10.0, 10.0, 0.0).contains("a"));
    assert!(sh.query_ids(190.0, 190.0, 5.0, 5.0, 0.0).contains("a"));
    assert!(sh.query_ids(300.0, 300.0, 5.0, 5.0, 0.0).is_empty());
}

/// **`query_ids` prend un coin et une taille** : la fenêtre va de x à x + w, pas à x × w.
#[test]
fn query_ids_va_du_coin_au_coin_plus_la_taille() {
    let mut sh = SpatialHash::new(1000.0);
    sh.build([
        ("pres", 500.0, 500.0, 20.0, 20.0),
        ("loin_x", 3500.0, 500.0, 20.0, 20.0),
        ("loin_y", 500.0, 3500.0, 20.0, 20.0),
    ]);
    let vu = sh.query_ids(450.0, 450.0, 100.0, 100.0, 0.0);
    assert!(vu.contains("pres") && vu.len() == 1, "{vu:?}");
}

/// **Un texte se range à la hauteur qu'il montre, ses flèches avec lui** (🐞 215) ; la passe suivante qui
/// ne la dit plus le remet à sa boîte enregistrée, sans rien reconstruire.
#[test]
fn bug_215_un_texte_se_range_a_la_hauteur_qu_il_montre() {
    use crate::types::{Annotation, Board};
    let mut board = Board::new("b", "b");
    let mut texte = Annotation::text("t", 0.0, 0.0, "x");
    if let Annotation::Text { height, .. } = &mut texte {
        *height = Some(300.0);
    }
    let mut fleche = Annotation::arrow("f", 100.0, 10.0, 200.0, 10.0);
    if let Annotation::Arrow { source_id, .. } = &mut fleche {
        *source_id = Some("t".into());
    }
    board.annotations.extend([texte, fleche]);
    let mut index = SpatialHash::new(100.0);
    let au_bas = |i: &SpatialHash| i.query_rect_ranks(50.0, 750.0, 60.0, 760.0, 0.0);
    index.index_board(&board);
    assert!(au_bas(&index).is_empty());
    index.index_board_montre(&board, &mut |a| (a.id() == "t").then_some(790.0));
    assert_eq!(au_bas(&index), [0, 1], "le texte et sa flèche");
    assert_eq!(
        index.query_rect_ranks(50.0, 850.0, 60.0, 860.0, 0.0),
        [0u32; 0]
    );
    index.index_board_montre(&board, &mut |a| (a.id() == "t").then_some(1.0));
    assert_eq!(
        index.query_rect_ranks(5.0, 250.0, 6.0, 260.0, 0.0),
        [0, 1],
        "jamais moins que sa boîte"
    );
    index.index_board(&board);
    assert!(au_bas(&index).is_empty());
    assert_eq!(index.rebuild_count(), 0);
}

/// **🐞 50 — ce qui touche vraiment le rectangle** : la grille rend ses cellules entières ; le
/// filtre garde ce dont la boîte, élargie de la marge, touche le rectangle — une flèche accrochée
/// toujours (sa boîte dépend de ses nœuds), le texte qu'on écrit par sa boîte vivante aussi.
#[test]
fn bug_50_garder_ce_qui_touche() {
    use crate::geometry::Rect;
    use crate::types::{Annotation, Board};
    let mut board = Board::new("b", "b");
    board
        .annotations
        .push(Annotation::text("pres", 0.0, 0.0, "x"));
    board
        .annotations
        .push(Annotation::text("loin", 900.0, 900.0, "x"));
    board
        .annotations
        .push(Annotation::text("vivant", 0.0, -500.0, "x"));
    let mut fleche = Annotation::arrow("f", 900.0, 900.0, 950.0, 950.0);
    if let Annotation::Arrow { source_id, .. } = &mut fleche {
        *source_id = Some("loin".into());
    }
    board.annotations.push(fleche);
    let mut rangs: Vec<u32> = (0..4).collect();
    let grandie = Rect::new(0.0, -500.0, 240.0, 520.0);
    super::garder_ce_qui_touche(
        &board,
        (0.0, 0.0, 100.0, 100.0),
        10.0,
        &|a| (a.id() == "vivant").then_some(grandie),
        &mut rangs,
    );
    assert_eq!(
        rangs,
        vec![0, 2, 3],
        "le proche, le vivant par la boîte qu'il montre, la flèche accrochée"
    );
    let mut rangs: Vec<u32> = (0..4).collect();
    super::garder_ce_qui_touche(
        &board,
        (0.0, 0.0, 100.0, 100.0),
        10.0,
        &|_| None,
        &mut rangs,
    );
    assert_eq!(
        rangs,
        vec![0, 3],
        "sans boîte vivante, le texte loin au-dessus ne touche pas"
    );
}
