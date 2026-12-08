//! **Deux régions, et la seconde ne recouvre pas la première** (🐞 54). Chaque région se peint
//! dans le brouillon entier : ce qu'elle cadre se peint en entier, au-delà d'elle. Une membrane
//! qui touche deux régions se repeint donc sur la première en peignant la seconde — son corps
//! opaque efface ce qui s'y était posé, la grille de points. La première se met de côté avant.

use crate::app::GlucoseApp;
use glucose_core::geometry::Rect;
use glucose_core::types::{Annotation, Viewport};

const TAILLE: (u32, u32) = (
    crate::app::fenetre::TAILLE_INITIALE.0 as u32,
    crate::app::fenetre::TAILLE_INITIALE.1 as u32,
);

#[test]
fn test_bug_54_deux_regions_sur_une_membrane_donnent_l_image_entiere() {
    let mut app = GlucoseApp::new();
    app.ui.current_toast = None;
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.viewport = Viewport {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
        };
    }
    let membrane = Annotation::membrane("m", 200.0, 300.0, 800.0, 200.0);
    app.store.add_annotation(&board, membrane);
    app.store.clear_selection();
    app.une_image_sans_fenetre(TAILLE);
    // Deux taches aux deux bouts de la membrane : leurs régions, gonflées du débord des passes,
    // restent séparées.
    let sale = crate::salissure::Salissure::Rien
        .avec(Rect::new(210.0, 380.0, 10.0, 10.0))
        .avec(Rect::new(970.0, 380.0, 10.0, 10.0));
    app.salissure.set(sale);
    app.peindre_ce_qui_a_change(TAILLE, false);
    let decidees = super::DECIDEES.with(|d| d.borrow_mut().take());
    assert!(
        matches!(&decidees, Some(Some(r)) if r.len() == 2),
        "deux régions : {decidees:?}"
    );
    let par_regions = app.pixmap.as_ref().expect("une image").data().to_vec();
    app.tout_repeindre();
    app.peindre_ce_qui_a_change(TAILLE, false);
    let complete = app.pixmap.as_ref().expect("une image").data();
    let ecarts = (0..complete.len() / 4)
        .filter(|i| complete[i * 4..i * 4 + 4] != par_regions[i * 4..i * 4 + 4])
        .count();
    assert_eq!(ecarts, 0, "pixels qui diffèrent de l'image entière");
}
