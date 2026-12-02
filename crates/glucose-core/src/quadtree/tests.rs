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
