use super::Place;
use crate::geometry::Rect;
use crate::store::Store;
use crate::types::{Annotation, BoardImage};

/// Un tableau neuf : ces nœuds, puis deux images carrées de 200, posées en pile là où le
/// rangement les mettra — elles ne doivent pas se gêner elles-mêmes.
fn un_tableau(noeuds: Vec<Annotation>, membrane: Option<&str>) -> (Store, String) {
    let mut store = Store::new("ordonner");
    let board = store.project.active_board_id.clone();
    for n in noeuds {
        store.add_annotation(&board, n);
    }
    for id in ["a", "b"] {
        let mut img = BoardImage::new(id, 150.0, 150.0, 200.0, 200.0);
        img.membrane_id = membrane.map(str::to_string);
        store.add_image(&board, img);
    }
    store.journal.clear();
    (store, board)
}

/// Les deux images côte à côte, le coin du bloc en (0, 0).
fn en_ligne() -> Vec<Place> {
    vec![
        ("a".into(), 100.0, 100.0, 200.0, 200.0),
        ("b".into(), 310.0, 100.0, 200.0, 200.0),
    ]
}

fn boite(s: &Store, board: &str, id: &str) -> Rect {
    s.boite_d_un_noeud(board, id).expect("le nœud")
}

/// **Le bloc rangé ne recouvre plus un texte** : il glisse, d'un seul bloc (l'écart entre les
/// images reste), et `Ctrl+Z` le rend d'un coup.
#[test]
fn le_rangement_glisse_hors_d_un_texte() {
    let t = Annotation::text("t", 150.0, 50.0, "un texte au milieu");
    let (mut s, b) = un_tableau(vec![t], None);
    s.poser_le_rangement(&b, &en_ligne(), true);
    let (ra, rb, rt) = (boite(&s, &b, "a"), boite(&s, &b, "b"), boite(&s, &b, "t"));
    assert!(
        !ra.overlaps(rt) && !rb.overlaps(rt),
        "{ra:?} {rb:?} sur {rt:?}"
    );
    assert_eq!(
        (rb.left - ra.left, rb.top - ra.top),
        (210.0, 0.0),
        "un seul bloc"
    );
    assert_eq!(s.image(&b, "a").and_then(|i| i.membrane_id.clone()), None);
    assert!(s.undo());
    assert_eq!(boite(&s, &b, "b").left, 50.0, "défait d'un coup");
    assert!(!s.undo(), "une seule entrée");
}

/// **Libre, la place du rangement reste la sienne** ; les zones d'un gabarit ne cherchent pas.
#[test]
fn libre_ou_dans_ses_zones_il_reste_ou_on_le_pose() {
    for chercher in [true, false] {
        let (mut s, b) = un_tableau(vec![], None);
        s.poser_le_rangement(&b, &en_ligne(), chercher);
        assert_eq!(boite(&s, &b, "a"), Rect::new(0.0, 0.0, 200.0, 200.0));
    }
    let t = Annotation::text("t", 150.0, 50.0, "un texte au milieu");
    let (mut s, b) = un_tableau(vec![t], None);
    s.poser_le_rangement(&b, &en_ligne(), false);
    assert_eq!(
        boite(&s, &b, "a"),
        Rect::new(0.0, 0.0, 200.0, 200.0),
        "une zone est déjà sa place"
    );
}

/// **Des images d'une membrane y restent, et elle grandit pour elles** — rangées hors d'elle, elles
/// y reviennent pas : elles restent siennes, et son cadre les contient.
#[test]
fn ses_images_restent_dans_leur_membrane_qui_grandit() {
    let m = Annotation::membrane("m", -50.0, -50.0, 150.0, 150.0);
    let (mut s, b) = un_tableau(vec![m], Some("m"));
    s.poser_le_rangement(&b, &en_ligne(), true);
    let cadre = boite(&s, &b, "m");
    for id in ["a", "b"] {
        assert_eq!(
            s.image(&b, id)
                .and_then(|i| i.membrane_id.clone())
                .as_deref(),
            Some("m")
        );
        assert!(
            cadre.contains_rect(boite(&s, &b, id)),
            "{id} dans {cadre:?}"
        );
    }
    assert!(s.undo());
    assert_eq!(
        boite(&s, &b, "m"),
        Rect::new(-50.0, -50.0, 150.0, 150.0),
        "un seul geste"
    );
    assert_eq!(boite(&s, &b, "b").left, 50.0, "les images avec elle");
}

/// **Des images sans membrane n'y tombent pas** en se rangeant : ranger n'est pas déposer.
#[test]
fn des_images_sans_membrane_n_y_tombent_pas() {
    let m = Annotation::membrane("m", -100.0, -100.0, 1000.0, 1000.0);
    let (mut s, b) = un_tableau(vec![m], None);
    // Posées dans son cadre, elles y sont tombées : les en sortir, elles restent posées là.
    for id in ["a", "b"] {
        s.update_image(&b, id, |i| i.membrane_id = None);
    }
    s.poser_le_rangement(&b, &en_ligne(), true);
    let cadre = boite(&s, &b, "m");
    for id in ["a", "b"] {
        assert_eq!(s.image(&b, id).and_then(|i| i.membrane_id.clone()), None);
        assert!(!cadre.overlaps(boite(&s, &b, id)), "{id} hors de {cadre:?}");
    }
}
