//! **ORIGINE-1 — sa taille et son angle d'origine** (fiche 213) : le « Reset transform » de
//! PureRef. Droite, sans miroir, un pixel de son original par unité, recadrage compris, autour
//! de son centre ; un geste qui se défait.

use glucose_core::store::Store;
use glucose_core::types::{BoardImage, Recadrage, Retournement};

/// Une photo de 4 000 × 3 000 posée en 400 × 300, penchée et retournée.
fn penchee() -> BoardImage {
    let mut img = BoardImage::new("a", 50.0, 70.0, 400.0, 300.0);
    img.original_width = 4000.0;
    img.original_height = 3000.0;
    img.rotation = 0.7;
    img.retourner(Retournement::Vertical);
    img
}

/// **Droite, sans miroir, un pixel par unité, sur place** — et le recadrage reste : seule sa
/// fenêtre visible compte, un quart de la largeur et la moitié de la hauteur ici.
#[test]
fn test_origine_1_droite_sans_miroir_un_pixel_par_unite_sur_place() {
    let mut img = penchee();
    img.remettre_a_l_origine();
    assert_eq!(
        (img.rotation, img.miroir),
        (0.0, false),
        "droite, sans miroir"
    );
    assert_eq!(
        (img.width, img.height),
        (4000.0, 3000.0),
        "un pixel par unité"
    );
    assert_eq!((img.x, img.y), (50.0, 70.0), "autour de son centre");
    assert_eq!(img.pixels_par_unite(), 1.0);
    assert!(img.est_a_l_origine(), "la remettre ne changerait rien");
    assert!(!penchee().est_a_l_origine());
    let mut seulement_penchee = img.clone();
    seulement_penchee.rotation = 0.2;
    assert!(!seulement_penchee.est_a_l_origine(), "l'angle seul suffit");

    let mut cadree = penchee();
    cadree.crop = Recadrage::depuis_les_marges(0.5, 0.25, 0.25, 0.25);
    let garde = cadree.crop;
    cadree.remettre_a_l_origine();
    assert_eq!(
        (cadree.width, cadree.height),
        (1000.0, 1500.0),
        "sa fenêtre visible"
    );
    assert_eq!(cadree.crop, garde, "le recadrage reste");
}

/// **La taille reste quand rien ne la dit** : un original inconnu, ou une case de storyboard
/// qui la règle. L'angle, lui, revient toujours.
#[test]
fn test_origine_1_la_taille_reste_sans_original_ou_dans_une_case() {
    let mut inconnue = penchee();
    inconnue.original_width = 0.0;
    inconnue.remettre_a_l_origine();
    assert_eq!(
        (inconnue.width, inconnue.height),
        (400.0, 300.0),
        "original inconnu"
    );
    assert_eq!(inconnue.rotation, 0.0);

    let mut dans_la_case = penchee();
    dans_la_case.slot_id = Some("case-1".into());
    dans_la_case.remettre_a_l_origine();
    assert_eq!(
        (dans_la_case.width, dans_la_case.height),
        (400.0, 300.0),
        "la case la règle"
    );
    assert!(!dans_la_case.miroir);
}

/// **Le geste remet chaque image nommée, épargne la verrouillée, et se défait d'un `Ctrl+Z`.**
#[test]
fn test_origine_1_le_geste_sauf_le_verrou_et_se_defait() {
    let mut store = Store::new("origine");
    let board = store.project.active_board_id.clone();
    store.add_image(&board, penchee());
    let mut fermee = penchee();
    fermee.id = "v".into();
    fermee.x = 900.0;
    fermee.locked = true;
    store.add_image(&board, fermee);
    store.journal.clear();

    store.begin_live_edit();
    store.remettre_les_images_a_l_origine(&board, &["a".into(), "v".into()]);
    store.end_live_edit();
    assert_eq!(store.image(&board, "a").expect("a").width, 4000.0, "remise");
    let v = store.image(&board, "v").expect("v");
    assert_eq!((v.width, v.miroir), (400.0, true), "le verrou la garde");

    store.undo();
    let a = store.image(&board, "a").expect("a");
    assert_eq!(
        (a.width, a.rotation, a.miroir),
        (400.0, penchee().rotation, true),
        "un Ctrl+Z"
    );
}
