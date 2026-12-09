//! **L'échelle d'une minimisée s'anime** (fiche 278, règle du chef du 09/12 : « une seule animation
//! de l'échelle, faite une fois, servira au lâcher et aux poignées ») : ce qui change l'échelle
//! hors d'un geste se voit glisser de l'ancienne à la nouvelle en 200 ms ; en plein geste, elle
//! suit la main sans retard ; une animation interrompue repart de ce qu'on voit.

use super::ReduitesDuRendu;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, MembraneMode};

/// Une minimisée de 200 × 200 dont le contenu va jusqu'à 800 : `k` = 1/4.
fn document() -> Store {
    let mut store = Store::new("Projet");
    let board = store.project.active_board_id.clone();
    let mut m = Annotation::membrane("m", 100.0, 200.0, 200.0, 200.0);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Minimized;
    }
    let mut grande = Annotation::membrane("grande", 100.0, 200.0, 800.0, 800.0);
    grande.set_membrane_id(Some("m".into()));
    store.add_annotation(&board, m);
    store.add_annotation(&board, grande);
    store
}

/// La boîte de `m` passe à `cote` × `cote` : l'échelle vraie devient `cote / 800`.
fn elargir(store: &mut Store, cote: f64) {
    if let Some(Annotation::Membrane { width, height, .. }) = store
        .active_board_mut()
        .and_then(|b| b.annotations.iter_mut().find(|a| a.id() == "m"))
    {
        (*width, *height) = (cote, cote);
    }
    store.version += 1;
}

fn k(r: &ReduitesDuRendu) -> f64 {
    r.carte().and_then(|c| c.de("grande")).expect("réduite").k
}

fn regler(r: &mut ReduitesDuRendu, store: &Store, ms: Option<f64>) {
    r.regler((store, store.active_board()), None, ms);
}

#[test]
fn echelle_1_un_changement_hors_geste_s_anime_en_200_ms() {
    let mut store = document();
    let mut r = ReduitesDuRendu::default();
    regler(&mut r, &store, Some(1000.0));
    assert!((k(&r) - 0.25).abs() < 1e-9);
    elargir(&mut store, 400.0);
    regler(&mut r, &store, Some(2000.0));
    assert!((k(&r) - 0.25).abs() < 1e-9, "elle part de ce qu'on voyait");
    regler(&mut r, &store, Some(2100.0));
    let milieu = k(&r);
    assert!(milieu > 0.26 && milieu < 0.49, "en route : {milieu}");
    assert!(
        r.demande_une_image(2100.0),
        "une image par tour tant qu'elle court"
    );
    regler(&mut r, &store, Some(2250.0));
    assert!(
        r.demande_une_image(2250.0),
        "et une de plus quand elle a fini"
    );
    regler(&mut r, &store, Some(2260.0));
    assert!((k(&r) - 0.5).abs() < 1e-9, "arrivée : l'échelle vraie");
    assert!(!r.demande_une_image(2300.0), "puis le repos");
}

#[test]
fn echelle_2_en_plein_geste_elle_suit_la_main_sans_retard() {
    let mut store = document();
    let mut r = ReduitesDuRendu::default();
    regler(&mut r, &store, Some(1000.0));
    store.begin_live_edit();
    elargir(&mut store, 400.0);
    regler(&mut r, &store, Some(1010.0));
    assert!((k(&r) - 0.5).abs() < 1e-9, "pas d'animation sous la main");
    assert!(!r.demande_une_image(1010.0));
}

#[test]
fn echelle_3_une_animation_interrompue_repart_de_ce_qu_on_voit() {
    let mut store = document();
    let mut r = ReduitesDuRendu::default();
    regler(&mut r, &store, Some(1000.0));
    elargir(&mut store, 400.0);
    regler(&mut r, &store, Some(2000.0));
    regler(&mut r, &store, Some(2100.0));
    let vue = k(&r);
    elargir(&mut store, 600.0);
    regler(&mut r, &store, Some(2100.0));
    assert!(
        (k(&r) - vue).abs() < 1e-9,
        "aucun saut : {vue} puis {}",
        k(&r)
    );
    assert!(r.demande_une_image(2200.0), "elle court encore");
    regler(&mut r, &store, Some(2400.0));
    assert!(
        r.demande_une_image(2400.0),
        "et une image de plus à l'arrivée"
    );
    regler(&mut r, &store, Some(2401.0));
    assert!((k(&r) - 0.75).abs() < 1e-9);
}

#[test]
fn echelle_4_sans_horloge_tout_se_pose_d_un_coup() {
    let mut store = document();
    let mut r = ReduitesDuRendu::default();
    regler(&mut r, &store, None);
    elargir(&mut store, 400.0);
    regler(&mut r, &store, None);
    assert!(
        (k(&r) - 0.5).abs() < 1e-9,
        "export, épreuves : la vraie place"
    );
}

/// Les clés des textures des cartes de texte que la carte graphique devra tenir à cette heure.
fn cles_des_cartes(r: &mut crate::renderer::Renderer, store: &Store, ms: f64) -> Vec<String> {
    use crate::params::{Pointer, SceneOverlay};
    r.horloge_ms = Some(ms);
    let guides = glucose_core::smart_align::SnapGuides::default();
    let mut ui = crate::ui::UiState::new();
    let (mut dessous, mut dessus) = (
        tiny_skia::Pixmap::new(1440, 900).expect("un dessous"),
        tiny_skia::Pixmap::new(1440, 900).expect("un dessus"),
    );
    let confie = r.rendre_les_couches(
        &mut dessous.as_mut(),
        &mut dessus.as_mut(),
        store,
        (&mut ui, Pointer { x: -1.0, y: -1.0 }),
        SceneOverlay::sans_rien(&guides),
        crate::renderer::Regard::immobile(),
    );
    r.reduites.demande_une_image(ms);
    let mut cles: Vec<String> = confie
        .cartes
        .iter()
        .map(|c| format!("{:?}", c.cle))
        .collect();
    cles.sort();
    cles
}

#[test]
fn echelle_5_pendant_l_animation_les_textes_gardent_leurs_textures() {
    let mut store = document();
    let board = store.project.active_board_id.clone();
    for i in 0..3 {
        let mut t = Annotation::text(
            format!("t{i}"),
            150.0 + 60.0 * f64::from(i),
            250.0,
            "Un texte",
        );
        t.set_membrane_id(Some("m".into()));
        store.add_annotation(&board, t);
    }
    let mut r = crate::renderer::Renderer::new();
    let repos = cles_des_cartes(&mut r, &store, 1000.0);
    assert_eq!(repos.len(), 3, "trois cartes de texte : {repos:?}");
    // Une demi-octave au plus : les textures du repos servent encore (REPOS-4).
    elargir(&mut store, 240.0);
    for ms in [2000.0, 2060.0, 2120.0, 2180.0] {
        assert_eq!(
            cles_des_cartes(&mut r, &store, ms),
            repos,
            "à {ms} : l'échelle s'anime, la mise en page du texte ne se refait pas"
        );
    }
    // L'image qui voit l'animation finie en demande une de plus : c'est celle-là, la nette.
    cles_des_cartes(&mut r, &store, 2400.0);
    let fin = cles_des_cartes(&mut r, &store, 2410.0);
    assert_ne!(
        fin, repos,
        "au dernier pas, la mise en page nette se refait, une fois"
    );
    assert_eq!(cles_des_cartes(&mut r, &store, 2420.0), fin);
}
