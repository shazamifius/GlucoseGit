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
