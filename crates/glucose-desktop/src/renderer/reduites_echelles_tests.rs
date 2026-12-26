//! **L'échelle d'une minimisée s'anime** (fiche 278, règle : « une seule animation
//! de l'échelle, faite une fois, servira au lâcher et aux poignées ») : ce qui change l'échelle
//! hors d'un geste se voit glisser de l'ancienne à la nouvelle en 200 ms ; en plein geste, elle
//! suit la main sans retard ; une animation interrompue repart de ce qu'on voit.

use super::ReduitesDuRendu;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, MembraneMode};

/// La marge de la membrane : sa boîte recule d'une marge et en compte deux de plus que sa place
/// utile ; son point fixe (le coin intérieur) tombe sur l'ancien coin.
const P: f64 = glucose_core::membrane_space::MARGE_DE_MEMBRANE;

/// Une minimisée de 200 × 200 utiles (plus sa marge) dont le contenu va jusqu'à 800 : `k` = 1/4.
fn document() -> Store {
    let mut store = Store::new("Projet");
    let board = store.project.active_board_id.clone();
    let mut m = Annotation::membrane("m", 100.0 - P, 200.0 - P, 200.0 + 2.0 * P, 200.0 + 2.0 * P);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Minimized;
    }
    let mut grande = Annotation::membrane("grande", 100.0, 200.0, 800.0, 800.0);
    grande.set_membrane_id(Some("m".into()));
    store.add_annotation(&board, m);
    store.add_annotation(&board, grande);
    store
}

/// La boîte utile de `m` passe à `cote` × `cote` : l'échelle vraie devient `cote / 800`.
fn elargir(store: &mut Store, cote: f64) {
    if let Some(Annotation::Membrane { width, height, .. }) = store
        .active_board_mut()
        .and_then(|b| b.annotations.iter_mut().find(|a| a.id() == "m"))
    {
        (*width, *height) = (cote + 2.0 * P, cote + 2.0 * P);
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

/// La première image a duré plus que l'animation : elle montre encore l'échelle d'avant.
#[test]
fn echelle_1_bis_une_image_plus_longue_que_l_animation_en_demande_une_autre() {
    let mut store = document();
    let mut r = ReduitesDuRendu::default();
    regler(&mut r, &store, Some(1000.0));
    elargir(&mut store, 400.0);
    regler(&mut r, &store, Some(2000.0));
    assert!((k(&r) - 0.25).abs() < 1e-9, "l'image peinte");
    assert!(r.demande_une_image(2600.0), "elle n'est pas la dernière");
    regler(&mut r, &store, Some(2610.0));
    assert!((k(&r) - 0.5).abs() < 1e-9, "l'échelle vraie");
    assert!(!r.demande_une_image(2620.0), "puis le repos");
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

/// La largeur à l'écran de la carte de texte `t`, et son centre, à cette heure ; et combien de
/// textures la portent (une : jamais dessinée deux fois).
fn carte_de_t(
    r: &mut crate::renderer::Renderer,
    store: &Store,
    ms: f64,
) -> (usize, f32, f32, String) {
    use crate::params::{Pointer, SceneOverlay};
    r.horloge_ms = Some(ms);
    let guides = glucose_core::smart_align::SnapGuides::default();
    let mut ui = crate::ui::UiState::new();
    let mut dessous = tiny_skia::Pixmap::new(1440, 900).expect("un dessous");
    let mut dessus = tiny_skia::Pixmap::new(1440, 900).expect("un dessus");
    let confie = r.rendre_les_couches(
        &mut dessous.as_mut(),
        &mut dessus.as_mut(),
        store,
        (&mut ui, Pointer { x: -1.0, y: -1.0 }),
        SceneOverlay::sans_rien(&guides),
        crate::renderer::Regard::immobile(),
    );
    r.reduites.demande_une_image(ms);
    let ses: Vec<_> = (confie.cartes.iter())
        .filter(|c| format!("{:?}", c.cle).contains("carte:t:"))
        .collect();
    let p = ses.first().map(|c| c.pose);
    (
        ses.len(),
        p.map_or(0.0, |p| p.largeur),
        p.map_or(0.0, |p| p.x + p.largeur / 2.0),
        ses.first()
            .map(|c| format!("{:?}", c.cle))
            .unwrap_or_default(),
    )
}

/// **L'entrée animée** (fiche 278, un retour d'usage : « l'objet prend la bonne taille en douceur ») : un objet
/// tenu qui entre dans une minimisée passe de sa taille vraie à la taille réduite en 200 ms, son
/// centre ne bouge pas, et il n'est dessiné qu'une fois.
#[test]
fn echelle_6_l_objet_tenu_prend_la_bonne_taille_en_douceur() {
    let mut store = document();
    let board = store.project.active_board_id.clone();
    let mut t = Annotation::text("t", 300.0, 400.0, "Un texte");
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(200.0), Some(60.0));
    }
    t.set_membrane_id(Some("m".into()));
    store.add_annotation(&board, t);
    let mut r = crate::renderer::Renderer::new();
    let (n, fin, centre, cle_fin) = carte_de_t(&mut r, &store, 900.0);
    assert_eq!(n, 1);
    r.reduites.lancer_l_entree(vec!["t".into()], 1.0, 1000.0);
    let (n0, debut, c0, cle0) = carte_de_t(&mut r, &store, 1000.0);
    let (n1, milieu, c1, cle1) = carte_de_t(&mut r, &store, 1100.0);
    assert_eq!((n0, n1), (1, 1), "dessiné une seule fois");
    // Deux octaves de variation : la mise en page change par paliers (une par octave au plus),
    // jamais à chaque image — l'objet tenu seul, et non la minimisée entière.
    let mut cles = vec![cle0, cle1];
    for ms in [
        1020.0, 1040.0, 1060.0, 1080.0, 1120.0, 1140.0, 1160.0, 1180.0,
    ] {
        cles.push(carte_de_t(&mut r, &store, ms).3);
    }
    cles.sort();
    cles.dedup();
    assert!(
        cles.len() <= 3,
        "des textures par palier, pas par image : {cles:?}"
    );
    assert!(
        debut / fin > 3.0 && debut / fin < 4.2,
        "au départ, sa taille vraie : {debut} contre {fin}"
    );
    assert!(
        milieu < debut - 1.0 && milieu > fin + 1.0,
        "en route : {milieu}"
    );
    assert!(
        (c0 - centre).abs() < 1.0 && (c1 - centre).abs() < 1.0,
        "son centre ne bouge pas"
    );
    let (n2, arrivee, _, cle2) = carte_de_t(&mut r, &store, 1300.0);
    assert_eq!(cle2, cle_fin, "arrivé : la vraie mise en page");
    assert_eq!(n2, 1);
    assert!(
        (arrivee - fin).abs() < 0.5,
        "arrivé : {arrivee} contre {fin}"
    );
}

/// **Un nœud poussé glisse aussi dans une minimisée** (fiche 278, étirer = pousser ; fiche 292) :
/// le texte `t` de `m`, déclaré en glissade de 120 unités vers la droite, se dessine d'abord là où
/// il était, puis glisse jusqu'à sa place vraie en 200 ms ; son échelle ne bouge pas.
#[test]
fn echelle_7_un_noeud_pousse_glisse_dans_la_minimisee() {
    let mut store = document();
    let board = store.project.active_board_id.clone();
    let mut t = Annotation::text("t", 300.0, 400.0, "Un texte");
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(200.0), Some(60.0));
    }
    t.set_membrane_id(Some("m".into()));
    store.add_annotation(&board, t);
    let mut r = crate::renderer::Renderer::new();
    r.glissements
        .declarer("t", (180.0, 400.0), (300.0, 400.0), 1000.0);
    let (_, l0, c0, _) = carte_de_t(&mut r, &store, 1000.0);
    let (_, _, c1, _) = carte_de_t(&mut r, &store, 1100.0);
    let (_, l2, c2, _) = carte_de_t(&mut r, &store, 1300.0);
    assert!(
        c0 < c1 - 1.0 && c1 < c2 - 1.0,
        "le centre avance de l'ancienne place à la vraie : {c0} {c1} {c2}"
    );
    assert!((l0 - l2).abs() < 0.5, "la taille ne bouge pas : {l0} {l2}");
}
