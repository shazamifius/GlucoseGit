//! **Une image qui ne repeint qu'une région se sert des tuiles comme l'image entière** (🐞 401).

use super::*;

/// La bande de droite que découvre une vue qui glisse de quelques pixels.
fn bande() -> Cadrage {
    Cadrage::region((ECRAN.0 as f32 - 30.0, 0.0, ECRAN.0 as f32, ECRAN.1 as f32))
}

/// Rien n'a changé : la région ne peint aucune tuile, et l'image entière d'après non plus.
#[test]
fn test_401_une_region_ne_repeint_aucune_tuile() {
    let (store, mut renderer) = document(vue(0.0, 0.0, 1.0));
    une_image(&mut renderer, &store, Cadrage::plein());
    let peintes = renderer.tuiles.peintes();
    une_image(&mut renderer, &store, bande());
    assert_eq!(renderer.tuiles.peintes() - peintes, 0, "la région");
    une_image(&mut renderer, &store, Cadrage::plein());
    assert_eq!(renderer.tuiles.peintes() - peintes, 0, "l'image d'après");
}

/// Une photo retirée juste après une région ne reste pas à l'écran.
#[test]
fn test_401_une_photo_retiree_apres_une_region_disparait() {
    let (mut store, mut renderer) = document(vue(0.0, 0.0, 1.0));
    let board = store.project.active_board_id.clone();
    une_image(&mut renderer, &store, Cadrage::plein());
    une_image(&mut renderer, &store, bande());
    // La première colonne, hors de portée de la bande ; la deuxième déborde sur sa tuile.
    store.remove_images(&board, &["i0", "i3"]);
    renderer.sync_spatial_index(&store);
    let vue_ici = une_image(&mut renderer, &store, Cadrage::plein());
    let autour = pixel(&vue_ici, 5, 5);
    assert_eq!(
        pixel(&vue_ici, 100, 100),
        autour,
        "une photo retirée se voit encore"
    );
}

/// Le focus cache une photo qui partage sa tuile avec une photo montrée.
#[test]
fn test_401_le_focus_cache_aussi_dans_les_tuiles() {
    let (mut store, mut renderer) = document(vue(0.0, 0.0, 1.0));
    let board = store.project.active_board_id.clone();
    let membrane = glucose_core::types::Annotation::membrane("m", 30.0, 45.0, 145.0, 110.0);
    store.add_annotation(&board, membrane);
    store.clear_selection();
    renderer.sync_spatial_index(&store);
    renderer.focus.cacher_le_dehors = true;
    renderer.regler_le_focus(&store, Some("m"));
    let vue_ici = une_image(&mut renderer, &store, Cadrage::plein());
    let autour = pixel(&vue_ici, 200, 180);
    assert_ne!(
        pixel(&vue_ici, 100, 100),
        autour,
        "la photo du focus se voit"
    );
    assert_eq!(
        pixel(&vue_ici, 240, 100),
        autour,
        "sa voisine cachée se voit"
    );
}

/// Une photo pas encore décodée ne retient que sa tuile : les autres se gardent dès cette image.
#[test]
fn test_401_une_photo_en_chemin_ne_retient_que_sa_tuile() {
    let gardees = |en_chemin: bool| {
        let (mut store, mut renderer) = document(vue(0.0, 0.0, 1.0));
        if en_chemin {
            let board = store.project.active_board_id.clone();
            let mut img = glucose_core::types::BoardImage::new("tard", 400.0, 320.0, 60.0, 40.0);
            img.src = Some("tard.png".to_string());
            store.add_image(&board, img);
            store.clear_selection();
            renderer.sync_spatial_index(&store);
        }
        une_image(&mut renderer, &store, Cadrage::plein());
        renderer.tuiles.peintes()
    };
    let toutes = gardees(false);
    assert!(toutes > 1, "l'épreuve veut plusieurs tuiles : {toutes}");
    assert_eq!(gardees(true), toutes - 1);
}

/// Une région ne peint que les tuiles qu'elle touche ; le reste attend l'image entière.
#[test]
fn test_401_une_region_laisse_les_autres_tuiles() {
    let (store, mut renderer) = document(vue(0.0, 0.0, 1.0));
    une_image(&mut renderer, &store, bande());
    let bande = renderer.tuiles.peintes();
    une_image(&mut renderer, &store, Cadrage::plein());
    let toutes = renderer.tuiles.peintes();
    assert!(
        0 < bande && bande < toutes,
        "la région : {bande}, l'écran entier : {toutes}"
    );
}
