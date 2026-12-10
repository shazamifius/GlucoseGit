//! L'étirée arrêtée par un mur (fiche 314, l'avertissement de Mary).

use super::*;
use crate::store::zones::ECART;
use crate::types::{BoardImage, MembraneMode};

/// Une étirée « E » de 200 × 200 à l'origine, un texte dedans, et une photo verrouillée « mur »
/// dont le bord gauche est en x = 400.
fn serre() -> (Store, String) {
    serre_en(MembraneMode::Stretched)
}

/// La même serre, « E » dans ce mode.
fn serre_en(le_mode: MembraneMode) -> (Store, String) {
    let mut s = Store::new("Serre");
    let b = s.project.active_board_id.clone();
    if let Some(board) = s.active_board_mut() {
        board.annotations.clear();
        board.images.clear();
    }
    let mut e = Annotation::membrane("E", 0.0, 0.0, 200.0, 200.0);
    if let Annotation::Membrane { mode, .. } = &mut e {
        *mode = le_mode;
    }
    let mut t = Annotation::text("dedans", 20.0, 20.0, "t");
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(100.0), Some(40.0));
    }
    t.set_membrane_id(Some("E".into()));
    let mut mur = BoardImage::new("mur", 450.0, 50.0, 100.0, 100.0);
    mur.locked = true;
    if let Some(board) = s.active_board_mut() {
        board.annotations = vec![e, t];
        board.images = vec![mur];
    }
    (s, b)
}

fn boite(s: &Store, b: &str, id: &str) -> Rect {
    let board = s
        .project
        .boards
        .iter()
        .find(|x| x.id == b)
        .expect("tableau");
    (board.annotation(id).and_then(Annotation::rect))
        .or_else(|| board.images.iter().find(|i| i.id == id).map(|i| i.rect()))
        .expect("une boîte")
}

/// Le texte de E tiré jusqu'à x = 700, dans un geste : E voudrait 732 de large.
fn tirer_le_texte_loin(s: &mut Store, b: &str) {
    s.begin_live_edit();
    s.set_annotation_rect(b, "dedans", Rect::new(600.0, 20.0, 100.0, 40.0));
    s.etirer_autour(b, &["dedans".to_string()], &mut Vec::new());
    s.end_live_edit();
}

fn deverrouiller(s: &mut Store, b: &str) {
    s.clear_selection();
    s.select_image("mur".to_string(), false);
    assert_eq!(s.toggle_lock_selection(b), Some(false));
}

/// **L'étirée bute au mur et dit lequel** : elle grandit jusqu'à l'écart habituel du mur, jamais
/// par-dessus, et `membranes_arretees` nomme la photo qui l'arrête.
#[test]
fn arret_1_l_etiree_bute_au_mur_et_dit_lequel() {
    let (mut s, b) = serre();
    tirer_le_texte_loin(&mut s, &b);
    let e = boite(&s, &b, "E");
    assert!(e.width > 200.0, "elle a grandi jusqu'au mur : {e:?}");
    assert!(
        e.right() <= 400.0 - ECART + 1e-6,
        "jamais sur le mur : {e:?}"
    );
    assert_eq!(boite(&s, &b, "mur").left, 400.0, "le mur n'a pas bougé");
    assert_eq!(
        s.membranes_arretees(&b),
        vec![Arret {
            membrane: "E".into(),
            murs: vec!["mur".into()],
        }]
    );
}

/// **Déverrouillé, le mur la libère : elle finit de grandir, dans un geste à part** — un Ctrl+Z
/// défait l'étirement seul, un second le déverrouillage.
#[test]
fn arret_2_liberee_elle_finit_de_grandir_dans_un_geste_a_part() {
    let (mut s, b) = serre();
    tirer_le_texte_loin(&mut s, &b);
    let arretee = boite(&s, &b, "E");
    deverrouiller(&mut s, &b);
    let e = boite(&s, &b, "E");
    assert!(
        e.right() >= 700.0 + MARGE_DE_MEMBRANE - 1e-6,
        "elle contient : {e:?}"
    );
    assert!(s.membranes_arretees(&b).is_empty(), "l'avertissement tombe");
    assert!(s.undo());
    assert_eq!(
        boite(&s, &b, "E"),
        arretee,
        "le premier Ctrl+Z défait l'étirement"
    );
    let mur = s
        .active_board()
        .and_then(|x| x.images.first())
        .expect("mur");
    assert!(!mur.locked, "… et lui seul");
    assert!(s.undo());
    let mur = s
        .active_board()
        .and_then(|x| x.images.first())
        .expect("mur");
    assert!(mur.locked, "le second, le déverrouillage");
}

/// **Un événement, pas un état** (le chef, 18 h 57) : la croissance défaite par Ctrl+Z ne revient
/// pas au geste suivant, posé ailleurs.
#[test]
fn arret_3_un_ctrl_z_de_la_reprise_tient_au_geste_suivant() {
    let (mut s, b) = serre();
    tirer_le_texte_loin(&mut s, &b);
    let arretee = boite(&s, &b, "E");
    deverrouiller(&mut s, &b);
    assert!(s.undo());
    assert!(s.membranes_arretees(&b).is_empty(), "plus de mur à montrer");
    s.add_annotation(&b, Annotation::text("ailleurs", 3000.0, 3000.0, "a"));
    assert_eq!(
        boite(&s, &b, "E"),
        arretee,
        "elle reste comme il l'a voulue"
    );
}

/// **Une photo verrouillée de son propre contenu ne l'arrête pas.**
#[test]
fn arret_4_son_propre_contenu_n_est_pas_un_mur() {
    let (mut s, b) = serre();
    if let Some(i) = s.active_board_mut().and_then(|x| x.images.first_mut()) {
        i.membrane_id = Some("E".into());
    }
    let mut origines = Vec::new();
    s.begin_live_edit();
    s.etirer_pour_contenir(&b, "E", &mut origines);
    s.end_live_edit();
    assert!(boite(&s, &b, "E").right() >= 500.0 + MARGE_DE_MEMBRANE - 1e-6);
    assert!(s.membranes_arretees(&b).is_empty());
}

/// **Même loi, même avertissement** (fiche 315, le chef 10/12 20 h 08) : une classique qui grandit
/// pour contenir ce qu'on y tire bute au même mur et le dit ; libérée, elle finit de grandir. Une
/// minimisée ne grandit pas : rien à dire.
#[test]
fn arret_5_la_classique_bute_au_mur_et_le_dit_comme_l_etiree() {
    let (mut s, b) = serre_en(MembraneMode::Classic);
    tirer_le_texte_loin(&mut s, &b);
    let e = boite(&s, &b, "E");
    assert!(
        e.width > 200.0 && e.right() <= 400.0 - ECART + 1e-6,
        "{e:?}"
    );
    assert_eq!(
        s.membranes_arretees(&b),
        vec![Arret {
            membrane: "E".into(),
            murs: vec!["mur".into()],
        }]
    );
    deverrouiller(&mut s, &b);
    assert!(s.membranes_arretees(&b).is_empty(), "libérée");
    assert!(
        boite(&s, &b, "E").right() >= 700.0 + MARGE_DE_MEMBRANE,
        "elle a fini de grandir"
    );

    let (mut s, b) = serre_en(MembraneMode::Minimized);
    tirer_le_texte_loin(&mut s, &b);
    assert!(s.membranes_arretees(&b).is_empty());
}
