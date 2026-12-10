//! 🐞 78 — les photos obéissent à la loi de poussée comme les textes : une photo sur la route
//! glisse, une photo qu'on étire pousse, une photo verrouillée est un mur.

use super::*;
use crate::types::BoardImage;

fn texte(id: &str, (x, y, l, h): (f64, f64, f64, f64)) -> Annotation {
    let mut a = Annotation::text(id, x, y, id);
    if let Annotation::Text { width, height, .. } = &mut a {
        (*width, *height) = (Some(l), Some(h));
    }
    a
}

/// Une photo dont le coin haut-gauche est `(x, y)` (le modèle l'ancre par son centre).
fn photo(id: &str, (x, y, l, h): (f64, f64, f64, f64), verrou: bool) -> BoardImage {
    let mut p = BoardImage::new(id, x + l / 2.0, y + h / 2.0, l, h);
    p.locked = verrou;
    p
}

fn haut(store: &Store, id: &str) -> f64 {
    let b = store.active_board().expect("le tableau");
    (b.annotations.iter().find(|a| a.id() == id))
        .and_then(Annotation::rect)
        .or_else(|| b.images.iter().find(|i| i.id == id).map(|i| i.rect()))
        .expect("une boîte")
        .top
}

/// Un tableau : le texte `t` (0,0,100,50), la photo `p` dessous (0,100,100,60), le texte `u` sous
/// la photo (0,200,100,50) ; la photo est verrouillée ou non.
fn tableau(verrou: bool) -> (Store, String) {
    let mut s = Store::new("essai");
    let b = s.project.active_board_id.clone();
    s.add_annotation(&b, texte("t", (0.0, 0.0, 100.0, 50.0)));
    s.add_image(&b, photo("p", (0.0, 100.0, 100.0, 60.0), verrou));
    s.add_annotation(&b, texte("u", (0.0, 200.0, 100.0, 50.0)));
    (s, b)
}

/// Le texte `t` grandit jusqu'à `hauteur`, dans un geste.
fn grandir(s: &mut Store, b: &str, hauteur: f64) {
    s.begin_live_edit();
    s.set_annotation_rect(b, "t", Rect::new(0.0, 0.0, 100.0, hauteur));
    let mut origines = vec![("t".to_string(), Rect::new(0.0, 0.0, 100.0, 50.0))];
    s.pousser_en_ecrivant(b, &mut origines, "t");
    s.end_live_edit();
}

/// **Une photo sur la route glisse**, et ce qui est dessous la suit — un seul `Ctrl+Z` rend tout.
#[test]
fn test_78_une_photo_sur_la_route_est_poussee_et_un_ctrl_z_la_rend() {
    let (mut s, b) = tableau(false);
    grandir(&mut s, &b, 130.0);
    assert!(haut(&s, "p") >= 130.0, "la photo n'a pas été poussée");
    assert!(
        haut(&s, "u") >= haut(&s, "p") + 60.0,
        "ce qui est dessous suit"
    );
    assert!(s.undo());
    assert_eq!((haut(&s, "p"), haut(&s, "u")), (100.0, 200.0));
}

/// **Une photo verrouillée est un mur** : elle ne bouge pas, et ce qui est dessous non plus.
#[test]
fn test_78_une_photo_verrouillee_est_un_mur() {
    let (mut s, b) = tableau(true);
    grandir(&mut s, &b, 130.0);
    assert_eq!(haut(&s, "p"), 100.0, "le mur a bougé");
    assert_eq!(haut(&s, "u"), 200.0, "ce qui est sous le mur a descendu");
}

/// **Une photo qu'on étire pousse ce qui est dessous**, comme un texte.
#[test]
fn test_78_une_photo_etiree_pousse_ses_voisins() {
    let (mut s, b) = tableau(false);
    s.begin_live_edit();
    let rect = Rect::new(0.0, 100.0, 100.0, 140.0);
    if let Some(i) = s.project.boards[0].images.iter_mut().find(|i| i.id == "p") {
        (i.x, i.y, i.width, i.height) = (50.0, 170.0, 100.0, 140.0);
    }
    let mut origines = vec![("p".to_string(), Rect::new(0.0, 100.0, 100.0, 60.0))];
    s.pousser_en_ecrivant(&b, &mut origines, "p");
    s.end_live_edit();
    assert!(
        haut(&s, "u") >= rect.bottom(),
        "le texte dessous n'a pas été poussé"
    );
    assert!(s.undo());
    assert_eq!(haut(&s, "u"), 200.0);
}
