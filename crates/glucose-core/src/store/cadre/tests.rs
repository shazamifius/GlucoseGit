//! La loi du cadre au lâcher (🐞 92, fiche 315).

use super::*;
use crate::store::Store;

fn carte(id: &str, x: f64, y: f64, membrane: Option<&str>) -> Annotation {
    let mut t = Annotation::text(id, x, y, "t");
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(100.0), Some(40.0));
    }
    t.set_membrane_id(membrane.map(str::to_string));
    t
}

/// Une membrane `M` (0, 0, 400 × 300) du mode donné, ses nœuds, et la sélection `choisis`.
fn monde(mode: MembraneMode, noeuds: Vec<Annotation>, choisis: &[&str]) -> (Store, String) {
    let mut store = Store::new("Cadre");
    let b = store.project.active_board_id.clone();
    let mut m = Annotation::membrane("M", 0.0, 0.0, 400.0, 300.0);
    if let Annotation::Membrane { mode: le_mode, .. } = &mut m {
        *le_mode = mode;
    }
    if let Some(board) = store.active_board_mut() {
        board.annotations = std::iter::once(m).chain(noeuds).collect();
    }
    for c in choisis {
        store.select_annotation((*c).to_string(), true);
    }
    (store, b)
}

fn coin(store: &Store, b: &str, id: &str) -> (f64, f64) {
    let r = (store.project.annotation(b, id).and_then(Annotation::rect)).expect("une boîte");
    (r.left, r.top)
}

/// **Contre le bord gauche et haut d'une classique, ce qu'on lâche glisse jusqu'à la marge du
/// cadre** — l'écart à gauche, le titre en haut, là où un agent pose le premier nœud
/// (`place_pour_un_agent`) ; et un seul `Ctrl+Z` le rend.
#[test]
fn cadre_1_la_classique_garde_l_ecart_et_le_titre() {
    let (mut store, b) = monde(
        MembraneMode::Classic,
        vec![carte("T", 4.0, 6.0, Some("M"))],
        &["T"],
    );
    assert!(store.cadrer_la_selection(&b));
    assert_eq!(
        coin(&store, &b, "T"),
        (MARGE_DE_MEMBRANE, MARGE_DE_MEMBRANE)
    );
    assert!(store.undo());
    assert_eq!(coin(&store, &b, "T"), (4.0, 6.0));
}

/// **L'étirée garde la sienne**, le coin d'où se réduit une minimisée ; une minimisée, aucune.
#[test]
fn cadre_2_l_etiree_sa_marge_la_minimisee_aucune() {
    let (mut store, b) = monde(
        MembraneMode::Stretched,
        vec![carte("T", 4.0, 6.0, Some("M"))],
        &["T"],
    );
    assert!(store.cadrer_la_selection(&b));
    assert_eq!(
        coin(&store, &b, "T"),
        (MARGE_DE_MEMBRANE, MARGE_DE_MEMBRANE)
    );
    let (mut store, b) = monde(
        MembraneMode::Minimized,
        vec![carte("T", 4.0, 6.0, Some("M"))],
        &["T"],
    );
    assert!(!store.cadrer_la_selection(&b));
    assert_eq!(coin(&store, &b, "T"), (4.0, 6.0));
}

/// **La sélection glisse d'un seul vecteur**, celui de sa boîte : ce qui tenait dans la marge ne
/// bouge pas seul ; une sélection partagée entre deux membranes, libre, ou déjà dans la marge, ne
/// bouge pas.
#[test]
fn cadre_3_un_seul_vecteur_pour_toute_la_selection() {
    let noeuds = vec![
        carte("A", 4.0, 100.0, Some("M")),
        carte("B", 200.0, 50.0, Some("M")),
    ];
    let (mut store, b) = monde(MembraneMode::Classic, noeuds, &["A", "B"]);
    assert!(store.cadrer_la_selection(&b));
    assert_eq!(coin(&store, &b, "A"), (MARGE_DE_MEMBRANE, 100.0));
    assert_eq!(
        coin(&store, &b, "B"),
        (200.0 + MARGE_DE_MEMBRANE - 4.0, 50.0)
    );

    let noeuds = vec![
        carte("A", 4.0, 100.0, Some("M")),
        carte("L", 900.0, 0.0, None),
    ];
    let (mut store, b) = monde(MembraneMode::Classic, noeuds, &["A", "L"]);
    assert!(!store.cadrer_la_selection(&b), "deux destins");
    let (mut store, b) = monde(
        MembraneMode::Classic,
        vec![carte("L", -4.0, 0.0, None)],
        &["L"],
    );
    assert!(!store.cadrer_la_selection(&b), "libre");
    let (mut store, b) = monde(
        MembraneMode::Classic,
        vec![carte("A", 50.0, 60.0, Some("M"))],
        &["A"],
    );
    assert!(!store.cadrer_la_selection(&b), "déjà dans la marge");
}

/// **À droite et en bas, la classique grandit jusqu'à la marge du cadre et pousse** (la loi de
/// l'étirée, fiche 278) ; sa gauche et son haut ne bougent pas. Une classique qui contient déjà
/// tout avec sa marge ne change pas.
#[test]
fn cadre_4_la_classique_grandit_a_droite_et_en_bas_et_pousse() {
    let noeuds = vec![
        carte("T", 350.0, 280.0, Some("M")),
        carte("V", 420.0, 0.0, None),
    ];
    let (mut store, b) = monde(MembraneMode::Classic, noeuds, &[]);
    // Le chemin du lâcher : la membrane où « T » vient d'arriver.
    assert!(store.etirer_autour(&b, &["T".to_string()], &mut Vec::new()));
    let m = (store.project.annotation(&b, "M").and_then(Annotation::rect)).expect("M");
    assert_eq!((m.left, m.top), (0.0, 0.0));
    assert_eq!(
        (m.right(), m.bottom()),
        (450.0 + MARGE_DE_MEMBRANE, 320.0 + MARGE_DE_MEMBRANE)
    );
    assert!(coin(&store, &b, "V").0 >= m.right(), "le voisin est poussé");
    assert!(
        !store.contenir(&b, "M", &mut Vec::new()),
        "elle contient déjà tout"
    );
}

/// **🐞 93 — la marge se mesure sur ce que l'œil voit** : une membrane titrée, grande (son titre
/// grandit avec sa surface), lâchée contre le haut de sa mère, glisse jusqu'à ce que le haut de son
/// **titre** soit à la marge — pas seulement son trait.
#[test]
fn cadre_93_le_titre_d_une_fille_tient_dans_la_marge() {
    let mut fille = Annotation::membrane("F", 4.0, 6.0, 300.0, 200.0);
    fille.set_membrane_id(Some("M".to_string()));
    if let Annotation::Membrane { text, .. } = &mut fille {
        *text = Some("Un grand titre".to_string());
    }
    let (mut store, b) = monde(MembraneMode::Classic, vec![fille], &["F"]);
    if let Some(Annotation::Membrane { width, height, .. }) =
        (store.active_board_mut()).and_then(|bd| bd.annotations.iter_mut().find(|a| a.id() == "M"))
    {
        (*width, *height) = (2000.0, 1500.0);
    }
    let haut = crate::membrane_titre::elevation(300.0, 200.0);
    assert!(store.cadrer_la_selection(&b));
    assert_eq!(
        coin(&store, &b, "F"),
        (MARGE_DE_MEMBRANE, MARGE_DE_MEMBRANE + haut),
        "le haut du titre à la marge"
    );
    let encre = (store.project.annotation(&b, "F").map(Annotation::encre)).expect("F");
    assert_eq!(encre.top, MARGE_DE_MEMBRANE);
}

/// **Sans titre, la marge reste sur le trait** : rien ne s'ajoute pour une membrane qui n'en a pas.
#[test]
fn cadre_93_sans_titre_la_marge_reste_sur_le_trait() {
    let mut fille = Annotation::membrane("F", 4.0, 6.0, 300.0, 200.0);
    fille.set_membrane_id(Some("M".to_string()));
    let (mut store, b) = monde(MembraneMode::Classic, vec![fille], &["F"]);
    if let Some(Annotation::Membrane { width, height, .. }) =
        (store.active_board_mut()).and_then(|bd| bd.annotations.iter_mut().find(|a| a.id() == "M"))
    {
        (*width, *height) = (2000.0, 1500.0);
    }
    assert!(store.cadrer_la_selection(&b));
    assert_eq!(
        coin(&store, &b, "F"),
        (MARGE_DE_MEMBRANE, MARGE_DE_MEMBRANE)
    );
}
