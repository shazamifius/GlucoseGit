//! 🐞 78 — les photos obéissent à la loi de poussée comme les textes : une photo sur la route
//! glisse, une photo qu'on étire pousse, une photo verrouillée est un mur.

use super::mur::se_recouvrent;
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

/// Un tableau pour les murs : le texte `t` (0,0,100,50), un voisin `n` dessous (0,60,100,30), un
/// mur — la photo verrouillée `p` — plus bas (0,100,100,60).
fn tableau_du_mur() -> (Store, String) {
    let mut s = Store::new("essai");
    let b = s.project.active_board_id.clone();
    s.add_annotation(&b, texte("t", (0.0, 0.0, 100.0, 50.0)));
    s.add_annotation(&b, texte("n", (0.0, 60.0, 100.0, 30.0)));
    s.add_image(&b, photo("p", (0.0, 200.0, 100.0, 60.0), true));
    (s, b)
}

fn mur() -> Rect {
    Rect::new(0.0, 200.0, 100.0, 60.0)
}

fn poussee(s: &Store, b: &str, neuve: Rect) -> Vec<(usize, Rect)> {
    let tableau = s
        .project
        .boards
        .iter()
        .find(|t| t.id == b)
        .expect("le tableau");
    pousser_en_ecrivant(&a_l_origine(tableau, &[]), "t", neuve)
}

fn borne(s: &Store, b: &str, neuve: Rect) -> Rect {
    s.borner_au_mur(b, &[], "t", neuve)
}

/// **Une poignée tirée vers un mur s'arrête à son bord** : sans voisin entre eux, elle va jusqu'au
/// mur et pas au-delà (témoin : sans le mur, elle irait à 300).
#[test]
fn test_78_une_poignee_tiree_vers_un_mur_s_arrete_a_son_bord() {
    let mut s = Store::new("essai");
    let b = s.project.active_board_id.clone();
    s.add_annotation(&b, texte("t", (0.0, 0.0, 100.0, 50.0)));
    s.add_image(&b, photo("p", (0.0, 100.0, 100.0, 60.0), true));
    let voulue = Rect::new(0.0, 0.0, 100.0, 300.0);
    let r = borne(&s, &b, voulue);
    assert!(r.height > 50.0, "elle n'a pas bougé : {r:?}");
    // Au même écart du mur qu'entre deux nœuds poussés (ECART), ni plus près ni plus loin.
    assert!(
        r.bottom() <= 100.0 - ECART + 1e-3,
        "elle est trop près du mur : {r:?}"
    );
    assert!(
        r.bottom() >= 100.0 - ECART - 0.1,
        "elle s'arrête loin du mur : {r:?}"
    );
    assert!(!se_recouvrent(r, mur()));
    // Un mur déverrouillé n'arrête rien.
    s.project.boards[0].images[0].locked = false;
    assert_eq!(borne(&s, &b, voulue), voulue);
}

/// **Un voisin poussé contre un mur arrête la poignée** : le texte ne touche pas le mur, c'est le
/// voisin qu'il pousse qui le toucherait — la poignée s'arrête avant, et rien ne le recouvre.
#[test]
fn test_78_un_voisin_pousse_contre_un_mur_arrete_la_poignee() {
    let (s, b) = tableau_du_mur();
    let voulue = Rect::new(0.0, 0.0, 100.0, 200.0);
    // Témoin : sans borne, le voisin (30 de haut) descend sur le mur.
    assert!(
        poussee(&s, &b, voulue)
            .iter()
            .any(|(_, n)| se_recouvrent(*n, mur())),
        "le cas n'est pas exercé"
    );
    let r = borne(&s, &b, voulue);
    assert!(r.height > 50.0 && r.height < 200.0, "{r:?}");
    // Le voisin poussé s'arrête, lui aussi, à l'écart habituel du mur.
    for (_, n) in poussee(&s, &b, r) {
        assert!(n.bottom() <= 200.0 - ECART + 1e-3, "{n:?} trop près du mur");
    }
    for (_, n) in poussee(&s, &b, r) {
        assert!(!se_recouvrent(n, mur()), "{n:?} sur le mur");
    }
}

/// **Rien ne finit sous un mur**, quelle que soit la hauteur demandée : la boîte bornée, son voisin
/// poussé et la membrane qui grandit n'ont jamais un pied sur le mur.
#[test]
fn test_78_rien_ne_finit_sous_un_mur() {
    let (s, b) = tableau_du_mur();
    for hauteur in (50..=400).step_by(10) {
        let r = borne(&s, &b, Rect::new(0.0, 0.0, 100.0, f64::from(hauteur)));
        assert!(!se_recouvrent(r, mur()), "{hauteur} : {r:?}");
        for (_, n) in poussee(&s, &b, r) {
            assert!(!se_recouvrent(n, mur()), "{hauteur} : {n:?} sur le mur");
        }
    }
}

/// **Ce qui est déjà sur un mur n'est pas bloqué par lui** : un texte posé à moitié sous la photo
/// peut encore grandir ailleurs (la loi ne bloque que ce qu'elle crée).
#[test]
fn test_78_ce_qui_chevauche_deja_un_mur_n_est_pas_gele() {
    let mut s = Store::new("essai");
    let b = s.project.active_board_id.clone();
    s.add_annotation(&b, texte("t", (0.0, 80.0, 100.0, 50.0)));
    s.add_image(&b, photo("p", (0.0, 100.0, 100.0, 60.0), true));
    let voulue = Rect::new(0.0, 80.0, 150.0, 50.0);
    let tableau = &s.project.boards[0];
    let r = jusqu_au_mur(&a_l_origine(tableau, &[]), "t", voulue);
    assert_eq!(r, voulue);
}
