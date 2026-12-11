//! **🐞 102 — la lueur suit le texte qu'on glisse** (le chef, 11/12, `text-pjur-3423` : « quand on
//! deplace un block texte son halo ne suis pas »). Depuis le 10/12 (fiche 305), les lueurs vivent
//! dans les tuiles du monde, qui ne se refont que quand la version du document avance — à la fin
//! d'un geste. Pendant le glisser, la tuile posait la lueur à la place de départ, et aucune boucle
//! ne la dessinait à la place vue. Vu au pilote : la lueur et le fond restaient derrière, puis
//! sautaient au relâché.
//!
//! L'épreuve joue le geste comme la main : ouvert, glissé en deux pas, fermé ; à chaque pas, les
//! lueurs que la voie graphique confie (tuiles comprises) sont lues par les entrées du rendu.

use super::tests::rendus_de_l_application;
use crate::present::lueurs_gpu::Lueur;
use glucose_core::types::{Annotation, Viewport};

const VUE: (f64, f64) = (200.0, 150.0);
const TAILLE: (f64, f64) = (240.0, 60.0);

/// Le centre d'une lueur, à l'écran : sa carte, ou sa boîte quand elle n'en découpe pas.
fn centre(l: &Lueur) -> (f32, f32) {
    let [g, h, d, b] = if l.carte[2] >= l.carte[0] {
        l.carte
    } else {
        [l.gauche, l.haut, l.droite, l.bas]
    };
    ((g + d) / 2.0, (h + b) / 2.0)
}

/// Combien de lueurs se centrent sur la carte posée en `(x, y)` du monde.
fn autour(lueurs: &[Lueur], (x, y): (f64, f64)) -> usize {
    let (cx, cy) = (
        (x + VUE.0 + TAILLE.0 / 2.0) as f32,
        (y + VUE.1 + TAILLE.1 / 2.0) as f32,
    );
    (lueurs.iter())
        .filter(|l| {
            let (lx, ly) = centre(l);
            (lx - cx).abs() < 2.0 && (ly - cy).abs() < 2.0
        })
        .count()
}

fn application() -> (crate::app::GlucoseApp, String) {
    let mut app = crate::app::GlucoseApp::new();
    let tableau = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
        b.folders.clear();
    }
    app.store.set_viewport(
        &tableau,
        Viewport {
            scale: 1.0,
            x: VUE.0,
            y: VUE.1,
        },
    );
    let mut carte = Annotation::text("t", 0.0, 0.0, "court");
    if let Annotation::Text {
        width,
        height,
        color,
        ..
    } = &mut carte
    {
        (*width, *height) = (Some(TAILLE.0), Some(TAILLE.1));
        // Une couleur choisie : sa lueur est pleine.
        *color = Some("#f472b6".into());
    }
    app.store.add_annotation(&tableau, carte);
    app.ui.current_toast = None;
    (app, tableau)
}

/// Quelques images, comme l'écran : la tuile a le temps de se relever.
fn lueurs(app: &mut crate::app::GlucoseApp) -> Vec<Lueur> {
    for _ in 0..3 {
        rendus_de_l_application(app);
    }
    rendus_de_l_application(app).1
}

#[test]
fn test_102_la_lueur_suit_le_texte_pendant_qu_on_le_glisse() {
    let (mut app, tableau) = application();
    assert_eq!(
        autour(&lueurs(&mut app), (0.0, 0.0)),
        1,
        "au repos, une lueur, à sa place"
    );

    app.store.select_annotation("t".into(), false);
    app.store.begin_live_edit();
    for pas in [(400.0, 200.0), (430.0, 260.0)] {
        app.store.glisser_la_selection(&tableau, pas);
        let vues = lueurs(&mut app);
        assert_eq!(
            autour(&vues, pas),
            1,
            "pendant le geste, la lueur suit le texte en {pas:?}"
        );
        assert_eq!(
            autour(&vues, (0.0, 0.0)),
            0,
            "aucune lueur ne reste au départ"
        );
    }
    app.store.end_live_edit();
    let vues = lueurs(&mut app);
    assert_eq!(
        autour(&vues, (430.0, 260.0)),
        1,
        "relâché, une seule lueur, à l'arrivée"
    );
    assert_eq!(autour(&vues, (0.0, 0.0)), 0);
}
