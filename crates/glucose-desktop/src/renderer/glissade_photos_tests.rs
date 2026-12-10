//! 🐞 80 : **une photo poussée glisse comme un texte** — au pixel près sur la voie du processeur, et
//! dans ce que la voie de la carte graphique pose, lot compris.

use super::{Cadrage, Renderer};
use crate::params::{Pointer, SceneOverlay};
use glucose_core::store::Store;
use glucose_core::types::{BoardImage, Viewport};
use tiny_skia::Pixmap;

const ECRAN: (u32, u32) = (480, 360);
const SRC: &str = "photo-80.png";

/// Une photo seule, centrée en `(x, y)`.
fn document(x: f64, y: f64) -> Store {
    let mut store = Store::new("Glissade des photos");
    let board = store.project.active_board_id.clone();
    if let Some(b) = store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
        b.viewport = Viewport {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
        };
    }
    let mut img = BoardImage::new("p", x, y, 120.0, 80.0);
    img.src = Some(SRC.to_string());
    store.add_image(&board, img);
    store.clear_selection();
    store
}

/// Un rendu dont le magasin tient la photo, décodée.
fn renderer() -> Renderer {
    let mut renderer = Renderer::new();
    let mut pixmap = Pixmap::new(64, 64).expect("une image");
    for bloc in pixmap.data_mut().as_chunks_mut::<4>().0 {
        bloc.copy_from_slice(&[200, 60, 30, 255]);
    }
    let pyramide = super::photo::Pyramide::nouvelle(pixmap);
    let entree = super::magasin::Entree::pour_test(pyramide);
    renderer.magasin.cache.insert(SRC.to_string(), entree);
    renderer
}

fn overlay() -> SceneOverlay<'static> {
    let guides: &'static glucose_core::smart_align::SnapGuides =
        Box::leak(Box::new(glucose_core::smart_align::SnapGuides::default()));
    SceneOverlay::sans_rien(guides)
}

/// La voie du processeur : l'image entière.
fn pixels(renderer: &mut Renderer, store: &Store) -> Pixmap {
    let mut pixmap = Pixmap::new(ECRAN.0, ECRAN.1).expect("une image");
    let mut ui = crate::ui::UiState::new();
    ui.current_toast = None;
    let region = Cadrage::region((0.0, 0.0, ECRAN.0 as f32, ECRAN.1 as f32));
    renderer.magasin.ouvrir();
    renderer.rendre_la_region(&mut pixmap.as_mut(), store, &ui, overlay(), 0.0, region);
    renderer.magasin.fermer();
    pixmap
}

/// La voie de la carte graphique, une image : le coin de la photo posée une à une (`None` si le lot
/// la tient), et le lot que la carte reprend ou qu'on lui propose.
fn pose(renderer: &mut Renderer, store: &Store) -> (Option<(f32, f32)>, bool, Option<u64>) {
    let mut dessous = Pixmap::new(ECRAN.0, ECRAN.1).expect("une image");
    let mut dessus = Pixmap::new(ECRAN.0, ECRAN.1).expect("une image");
    let mut ui = crate::ui::UiState::new();
    let pointeur = Pointer { x: 0.0, y: 0.0 };
    let confie = renderer.rendre_les_couches(
        &mut dessous.as_mut(),
        &mut dessus.as_mut(),
        store,
        (&mut ui, pointeur),
        overlay(),
        super::Regard::immobile(),
    );
    let coin = confie.photos.first().map(|p| (p.pose.x, p.pose.y));
    (coin, confie.lot.is_some(), confie.lot_propose)
}

/// La photo est vraiment en `vrai`, elle se voyait en `de` à l'instant 0.
fn glissant(de: (f64, f64), vrai: (f64, f64), ms: f64) -> Renderer {
    let mut renderer = renderer();
    renderer.glissements.declarer("p", de, vrai, 0.0);
    renderer.horloge_ms = Some(ms);
    renderer
}

#[test]
fn test_80_la_photo_poussee_se_voit_ou_elle_etait_puis_glisse() {
    let (de, vers) = ((120.0, 100.0), (120.0, 240.0));
    let vrai = document(vers.0, vers.1);
    let depart = pixels(&mut glissant(de, vers, 0.0), &vrai);
    let la_d_avant = pixels(&mut renderer(), &document(de.0, de.1));
    let la_vraie = pixels(&mut renderer(), &vrai);
    assert!(
        la_d_avant.data() != la_vraie.data(),
        "l'épreuve est aveugle : les deux places donnent la même image"
    );
    assert!(
        depart.data() == la_d_avant.data(),
        "au départ, la photo doit se voir à son ancienne place, pixel pour pixel"
    );
    let milieu = pixels(&mut glissant(de, vers, 80.0), &vrai);
    assert!(milieu.data() != la_d_avant.data() && milieu.data() != la_vraie.data());
    let arrivee = pixels(&mut glissant(de, vers, 5000.0), &vrai);
    assert!(
        arrivee.data() == la_vraie.data(),
        "à l'arrivée, sa place vraie"
    );
    // Coupée à mi-course (Ctrl+Z, un autre tableau) : sa place vraie à l'image suivante.
    let mut coupe = glissant(de, vers, 80.0);
    coupe.glissements.poser_tout();
    assert!(
        pixels(&mut coupe, &vrai).data() == la_vraie.data(),
        "la glissade coupée, la photo ne reste pas à mi-chemin"
    );
}

/// La carte graphique pose la photo à sa place vue, **même quand un lot la tenait** — le lot ne
/// connaît que le document, qui ne change pas pendant la glissade ; et **le lot reprend la parole
/// quand la glissade est coupée en route** (le chef, 16 h 31) : `poser_tout`, ce que Ctrl+Z,
/// Ctrl+Y et le changement de tableau appellent.
#[test]
fn test_80_la_carte_graphique_pose_la_photo_qui_glisse_et_le_lot_reprend() {
    let (de, vers) = ((120.0, 100.0), (120.0, 240.0));
    let vrai = document(vers.0, vers.1);
    let mut renderer = renderer();
    // Au repos : la première image propose un lot, la carte le tient, la seconde le reprend.
    let (repos, _, propose) = pose(&mut renderer, &vrai);
    let repos = repos.expect("la photo se pose au repos");
    renderer.carte.lot_de_la_carte = Some(propose.expect("un lot proposé au repos"));
    let (_, lot, _) = pose(&mut renderer, &vrai);
    assert!(
        lot,
        "l'épreuve est aveugle : au repos, le lot doit être repris"
    );
    // Elle glisse : plus de lot, la photo se pose une à une, entre ses deux places.
    renderer.glissements.declarer("p", de, vers, 0.0);
    renderer.horloge_ms = Some(80.0);
    let (milieu, lot, _) = pose(&mut renderer, &vrai);
    assert!(!lot, "aucun lot ne tient une photo qui glisse");
    let milieu = milieu.expect("pendant la glissade, la photo se pose une à une");
    let ecart = repos.1 - milieu.1;
    assert!(
        ecart > 1.0 && ecart < (vers.1 - de.1) as f32,
        "à mi-course, la photo se pose entre ses deux places (écart {ecart})"
    );
    assert_eq!(milieu.0, repos.0, "elle ne glisse que verticalement");
    // Coupée en route : le lot reprend, à la place vraie — ni à mi-chemin, ni muet.
    renderer.glissements.poser_tout();
    let (_, lot, _) = pose(&mut renderer, &vrai);
    assert!(lot, "la glissade coupée, le lot doit reprendre la parole");
}
