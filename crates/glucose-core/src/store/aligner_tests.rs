//! Les épreuves d'ALIGNER (fiche 223) : le bord le plus avancé, la boîte que l'œil voit, une
//! membrane avec son contenu, un seul geste, rien quand rien ne changerait.

use super::Bord;
use crate::store::Store;
use crate::types::{Annotation, BoardImage};

/// Un texte de 100 × 40 à ce coin.
fn texte(id: &str, x: f64, y: f64) -> Annotation {
    let mut t = Annotation::text(id, x, y, id);
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(100.0), Some(40.0));
    }
    t
}

/// Un tableau, ces annotations et ces images posées et toutes choisies.
fn choisis(annotations: Vec<Annotation>, images: Vec<BoardImage>) -> (Store, String) {
    let mut store = Store::new("aligner");
    let board = store.project.active_board_id.clone();
    // Poser change la sélection : on choisit après.
    let ids: Vec<String> = annotations.iter().map(|a| a.id().to_string()).collect();
    let photos: Vec<String> = images.iter().map(|i| i.id.clone()).collect();
    for a in annotations {
        store.add_annotation(&board, a);
    }
    for i in images {
        store.add_image(&board, i);
    }
    store.clear_selection();
    for id in ids {
        store.select_annotation(id, true);
    }
    for id in photos {
        store.select_image(id, true);
    }
    (store, board)
}

fn coin(store: &Store, board: &str, id: &str) -> (f64, f64) {
    let b = store.project.boards.iter().find(|b| b.id == board).unwrap();
    let a = b.annotations.iter().find(|a| a.id() == id).unwrap();
    (a.x(), a.y())
}

fn centre(store: &Store, board: &str, id: &str) -> (f64, f64) {
    let b = store.project.boards.iter().find(|b| b.id == board).unwrap();
    let i = b.images.iter().find(|i| i.id == id).unwrap();
    (i.x, i.y)
}

/// **À gauche : chacun vient sur le bord le plus à gauche**, rien ne bouge sur l'autre axe ; un
/// seul `Ctrl+Z` rend tout.
#[test]
fn aligner_a_gauche_sur_le_bord_le_plus_avance_en_un_geste() {
    let image = BoardImage::new("i", 500.0, 50.0, 100.0, 60.0);
    let (mut store, board) = choisis(
        vec![texte("a", 300.0, 10.0), texte("b", 120.0, 90.0)],
        vec![image],
    );
    assert!(store.peut_aligner_la_selection(&board, Bord::Gauche));
    assert_eq!(
        store.aligner_la_selection(&board, Bord::Gauche),
        2,
        "b y est déjà"
    );
    assert_eq!(coin(&store, &board, "a"), (120.0, 10.0));
    assert_eq!(coin(&store, &board, "b"), (120.0, 90.0));
    assert_eq!(
        centre(&store, &board, "i"),
        (170.0, 50.0),
        "son bord gauche, pas son centre"
    );
    assert!(
        !store.peut_aligner_la_selection(&board, Bord::Gauche),
        "plus rien à faire"
    );
    assert!(store.undo());
    assert_eq!(coin(&store, &board, "a"), (300.0, 10.0));
    assert_eq!(centre(&store, &board, "i"), (500.0, 50.0), "un seul geste");
}

/// **À droite, en haut, en bas** : le bord le plus avancé de chaque côté.
#[test]
fn aligner_chaque_bord() {
    for (bord, a, b) in [
        (Bord::Droite, (300.0, 10.0), (300.0, 90.0)),
        (Bord::Haut, (300.0, 10.0), (120.0, 10.0)),
        (Bord::Bas, (300.0, 90.0), (120.0, 90.0)),
    ] {
        let (mut store, board) = choisis(
            vec![texte("a", 300.0, 10.0), texte("b", 120.0, 90.0)],
            vec![],
        );
        assert_eq!(store.aligner_la_selection(&board, bord), 1, "{bord:?}");
        assert_eq!(coin(&store, &board, "a"), a, "{bord:?}");
        assert_eq!(coin(&store, &board, "b"), b, "{bord:?}");
    }
}

/// **Une image tournée s'aligne par la boîte que l'œil voit** : couchée, sa largeur est sa
/// hauteur.
#[test]
fn aligner_une_image_tournee_par_sa_boite_vue() {
    let mut image = BoardImage::new("i", 500.0, 50.0, 100.0, 40.0);
    image.rotation = std::f64::consts::FRAC_PI_2;
    let (mut store, board) = choisis(vec![texte("a", 100.0, 10.0)], vec![image]);
    store.aligner_la_selection(&board, Bord::Gauche);
    let (x, _) = centre(&store, &board, "i");
    assert!((x - 120.0).abs() < 1e-9, "couchée, 40 de large : {x}");
}

/// **Une membrane s'aligne avec son contenu** ; ce qu'elle emporte ne s'aligne pas pour son
/// compte, même choisi.
#[test]
fn aligner_une_membrane_emporte_son_contenu() {
    let mut dedans = texte("t", 420.0, 60.0);
    dedans.set_membrane_id(Some("m".into()));
    let membrane = Annotation::membrane("m", 400.0, 40.0, 300.0, 200.0);
    let (mut store, board) = choisis(vec![texte("a", 100.0, 10.0), membrane, dedans], vec![]);
    assert_eq!(
        store.aligner_la_selection(&board, Bord::Gauche),
        1,
        "la membrane seule"
    );
    assert_eq!(coin(&store, &board, "m"), (100.0, 40.0));
    assert_eq!(
        coin(&store, &board, "t"),
        (120.0, 60.0),
        "emporté, à sa place dans elle"
    );
}

/// **Rien quand rien ne changerait** : un seul nœud, ou tous déjà sur le bord — aucun geste à
/// défaire.
#[test]
fn aligner_rien_quand_rien_ne_changerait() {
    let (mut seul, board) = choisis(vec![texte("a", 300.0, 10.0)], vec![]);
    assert!(!seul.peut_aligner_la_selection(&board, Bord::Gauche));
    assert_eq!(seul.aligner_la_selection(&board, Bord::Gauche), 0);
    let (mut alignes, board) = choisis(
        vec![texte("a", 100.0, 10.0), texte("b", 100.0, 90.0)],
        vec![],
    );
    let avant = alignes.undo_depth();
    assert_eq!(alignes.aligner_la_selection(&board, Bord::Gauche), 0);
    assert_eq!(alignes.undo_depth(), avant, "aucun geste écrit");
}

/// **Une image verrouillée ne s'aligne pas** et ne compte pas : avec un seul autre nœud, rien
/// n'est offert.
#[test]
fn aligner_une_image_verrouillee_ne_compte_pas() {
    let mut image = BoardImage::new("i", 500.0, 50.0, 100.0, 60.0);
    image.locked = true;
    let (store, board) = choisis(vec![texte("a", 300.0, 10.0)], vec![image]);
    assert!(!store.peut_aligner_la_selection(&board, Bord::Gauche));
}

/// **Un nœud aligné dans une membrane y entre**, comme un cran poussé (MEMB-1) — dans le même
/// geste.
#[test]
fn aligner_depose_dans_la_membrane_ou_l_on_tombe() {
    let mut store = Store::new("aligner");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, Annotation::membrane("m", 100.0, 40.0, 300.0, 200.0));
    let mut b = texte("b", 150.0, 60.0);
    b.set_membrane_id(Some("m".into()));
    store.add_annotation(&board, b);
    store.add_annotation(&board, texte("a", 600.0, 100.0));
    store.clear_selection();
    store.select_annotation("a".into(), true);
    store.select_annotation("b".into(), true);
    store.aligner_la_selection(&board, Bord::Gauche);
    let membrane_de = |s: &Store, id: &str| {
        let b = s.project.boards.iter().find(|b| b.id == board).unwrap();
        b.annotations
            .iter()
            .find(|a| a.id() == id)
            .unwrap()
            .membrane_id()
            .map(str::to_string)
    };
    assert_eq!(membrane_de(&store, "a"), Some("m".to_string()));
    assert!(store.undo());
    assert_eq!(membrane_de(&store, "a"), None, "le même geste");
}

/// **En ligne : côte à côte dans l'ordre où ils se tiennent**, depuis le coin de la sélection,
/// séparés par l'écart, alignés en haut ; en un seul geste, et rien à refaire ensuite.
#[test]
fn distribuer_en_ligne_dans_l_ordre_ou_ils_se_tiennent() {
    use super::Rangee;
    let (mut store, board) = choisis(
        vec![
            texte("a", 300.0, 10.0),
            texte("b", 100.0, 50.0),
            texte("c", 500.0, 90.0),
        ],
        vec![],
    );
    assert_eq!(
        store.distribuer_la_selection(&board, Rangee::Ligne, 16.0),
        3
    );
    assert_eq!(coin(&store, &board, "b"), (100.0, 10.0));
    assert_eq!(coin(&store, &board, "a"), (216.0, 10.0));
    assert_eq!(coin(&store, &board, "c"), (332.0, 10.0));
    assert!(
        !store.peut_distribuer_la_selection(&board, Rangee::Ligne, 16.0),
        "déjà distribués"
    );
    assert!(store.undo());
    assert_eq!(coin(&store, &board, "c"), (500.0, 90.0), "un seul geste");
}

/// **En colonne : de haut en bas**, alignés à gauche ; l'écart est celui qu'on donne.
#[test]
fn distribuer_en_colonne_de_haut_en_bas() {
    use super::Rangee;
    let (mut store, board) = choisis(
        vec![texte("a", 300.0, 200.0), texte("b", 100.0, 50.0)],
        vec![],
    );
    assert_eq!(
        store.distribuer_la_selection(&board, Rangee::Colonne, 8.0),
        1,
        "b y est déjà"
    );
    assert_eq!(coin(&store, &board, "b"), (100.0, 50.0));
    assert_eq!(coin(&store, &board, "a"), (100.0, 98.0));
}

/// Un texte de `l` × `h` à ce coin.
fn texte_de(id: &str, x: f64, y: f64, l: f64, h: f64) -> Annotation {
    let mut t = texte(id, x, y);
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(l), Some(h));
    }
    t
}

/// **Le bord droit et le bord bas se lisent par la largeur et la hauteur** (singe du 06/12) :
/// deux boîtes de tailles différentes finissent sur le même bord, pas sur le même coin.
#[test]
fn aligner_droite_et_bas_de_boites_de_tailles_differentes() {
    let (mut store, board) = choisis(
        vec![
            texte_de("a", 300.0, 200.0, 100.0, 40.0),
            texte_de("b", 100.0, 10.0, 40.0, 90.0),
        ],
        vec![],
    );
    assert_eq!(store.aligner_la_selection(&board, Bord::Droite), 1);
    assert_eq!(coin(&store, &board, "b"), (360.0, 10.0), "droite à 400");
    let (mut store, board) = choisis(
        vec![
            texte_de("a", 300.0, 200.0, 100.0, 40.0),
            texte_de("b", 100.0, 10.0, 40.0, 90.0),
        ],
        vec![],
    );
    assert_eq!(store.aligner_la_selection(&board, Bord::Bas), 1);
    assert_eq!(coin(&store, &board, "b"), (100.0, 150.0), "bas à 240");
}

/// La palette propose la distribution quand elle changerait quelque chose.
#[test]
fn peut_distribuer_dit_vrai_quand_ca_bougerait() {
    use super::Rangee;
    let (store, board) = choisis(
        vec![texte("a", 300.0, 10.0), texte("b", 100.0, 50.0)],
        vec![],
    );
    assert!(store.peut_distribuer_la_selection(&board, Rangee::Ligne, 16.0));
}

/// L'égalité au flottant près est relative : un écart d'un millionième compte sur 10⁶.
#[test]
fn proche_est_relatif_a_la_grandeur() {
    use super::proche;
    assert!(proche(1.0e6, 1.0e6 + 1.0e-4));
    assert!(!proche(1.0e6, 1.0e6 + 1.0));
    assert!(proche(0.0, 1.0e-10));
    assert!(!proche(0.0, 1.0e-6));
}

/// **Une membrane choisie emporte ce qui est dans ses membranes, à tout niveau** ; une boucle
/// dans un document abîmé ne tourne pas et n'emporte rien.
#[test]
fn une_membrane_choisie_emporte_a_tout_niveau_et_la_boucle_s_arrete() {
    use super::dans_une_membrane_choisie;
    use std::collections::HashSet;
    let mut store = Store::new("niveaux");
    let board = store.project.active_board_id.clone();
    for (id, parent) in [
        ("m1", Some("m2")),
        ("m2", None),
        ("x", Some("y")),
        ("y", Some("x")),
    ] {
        let mut m = Annotation::membrane(id, 0.0, 0.0, 10.0, 10.0);
        m.set_membrane_id(parent.map(Into::into));
        store.add_annotation(&board, m);
    }
    let b = store.project.boards.iter().find(|b| b.id == board).unwrap();
    let choisie = |m: &'static str| HashSet::from([m]);
    assert!(dans_une_membrane_choisie(b, Some("m1"), &choisie("m2")));
    assert!(dans_une_membrane_choisie(b, Some("m1"), &choisie("m1")));
    assert!(!dans_une_membrane_choisie(b, Some("m2"), &choisie("m1")));
    assert!(!dans_une_membrane_choisie(b, None, &choisie("m1")));
    assert!(!dans_une_membrane_choisie(b, Some("x"), &choisie("zzz")));
}
