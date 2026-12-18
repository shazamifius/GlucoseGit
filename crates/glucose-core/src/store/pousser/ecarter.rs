//! 🐞 182, A (fiche 424) — **le texte qui grandit s'écarte du mur** : contre une photo verrouillée
//! ou le bord du monde, il monte en bas, il passe à la ligne à droite ; rien ne finit dessous, aucune
//! lettre n'est refusée.

use super::mur::se_recouvrent;
use super::*;
use crate::monde::MONDE;
use crate::store::zones::ECART;
use crate::types::BoardImage;

fn texte(id: &str, (x, y, l, h): (f64, f64, f64, f64)) -> Annotation {
    let mut a = Annotation::text(id, x, y, id);
    if let Annotation::Text { width, height, .. } = &mut a {
        (*width, *height) = (Some(l), Some(h));
    }
    a
}

/// Une photo verrouillée dont le coin haut-gauche est `(x, y)`.
fn mur(id: &str, (x, y, l, h): (f64, f64, f64, f64)) -> BoardImage {
    let mut p = BoardImage::new(id, x + l / 2.0, y + h / 2.0, l, h);
    p.locked = true;
    p
}

fn boite(s: &Store, id: &str) -> Rect {
    let b = s.active_board().expect("le tableau");
    (b.annotations.iter().find(|a| a.id() == id))
        .and_then(Annotation::rect)
        .or_else(|| b.images.iter().find(|i| i.id == id).map(|i| i.rect()))
        .expect("une boîte")
}

/// Un texte dont le contenu garde sa surface : à la moitié de la largeur, le double de hauteur.
fn surface(aire: f64) -> impl Fn(f64) -> f64 {
    move |l| aire / l
}

/// Un pas de saisie : le texte `id` veut `voulue`, depuis les origines de la saisie.
fn pas(s: &mut Store, origines: &mut Vec<(String, Rect)>, id: &str, voulue: Rect) -> Rect {
    let b = s.project.active_board_id.clone();
    s.begin_live_edit();
    let hauteur_a = surface(voulue.width * voulue.height);
    let r = s.grandir_en_ecrivant(&b, origines, id, voulue, &hauteur_a);
    s.end_live_edit();
    r
}

fn store(noeuds: Vec<Annotation>, murs: Vec<BoardImage>) -> Store {
    let mut s = Store::new("essai");
    let b = s.project.active_board_id.clone();
    for n in noeuds {
        s.add_annotation(&b, n);
    }
    for m in murs {
        s.add_image(&b, m);
    }
    s
}

/// **En bas, il monte** : le texte qui grandit vers une photo verrouillée garde son bas à l'écart
/// d'elle et monte d'autant ; ce qui est au-dessus monte avec lui ; effacer le fait redescendre ;
/// un `Ctrl+Z` rend tout.
#[test]
fn bug_182_le_texte_qui_grandit_vers_un_mur_en_bas_monte() {
    let t = (0.0, 0.0, 100.0, 50.0);
    let mut s = store(
        vec![texte("t", t), texte("h", (0.0, -100.0, 100.0, 50.0))],
        vec![mur("p", (0.0, 100.0, 100.0, 60.0))],
    );
    let mut origines = vec![("t".to_string(), Rect::new(t.0, t.1, t.2, t.3))];
    let r = pas(
        &mut s,
        &mut origines,
        "t",
        Rect::new(0.0, 0.0, 100.0, 130.0),
    );
    assert_eq!(r, boite(&s, "t"));
    assert!(
        (r.height - 130.0).abs() < 1e-9,
        "aucune lettre refusée : {r:?}"
    );
    assert!(
        (r.bottom() - (100.0 - ECART)).abs() < 0.01,
        "son bas s'arrête à l'écart du mur : {r:?}"
    );
    assert!(boite(&s, "p").top == 100.0, "le mur ne bouge pas");
    assert!(
        boite(&s, "h").bottom() <= r.top - ECART + 0.01,
        "ce qui est au-dessus monte : {:?}",
        boite(&s, "h")
    );
    // Effacer : il redescend à sa place, et ce qu'il avait poussé revient.
    let r = pas(&mut s, &mut origines, "t", Rect::new(0.0, 0.0, 100.0, 50.0));
    assert_eq!(r, Rect::new(0.0, 0.0, 100.0, 50.0));
    assert_eq!(boite(&s, "h"), Rect::new(0.0, -100.0, 100.0, 50.0));
    pas(
        &mut s,
        &mut origines,
        "t",
        Rect::new(0.0, 0.0, 100.0, 130.0),
    );
    assert!(s.undo());
    assert_eq!(boite(&s, "t").top, 0.0, "un Ctrl+Z rend sa place");
}

/// **Ce qu'il pousse ne finit pas sous le mur non plus** : le voisin de dessous n'est pas poussé
/// sur la photo ; c'est le texte qui monte.
#[test]
fn bug_182_le_voisin_pousse_vers_un_mur_fait_monter_le_texte() {
    let mut s = store(
        vec![
            texte("t", (0.0, 0.0, 100.0, 50.0)),
            texte("u", (0.0, 80.0, 100.0, 30.0)),
        ],
        vec![mur("p", (0.0, 170.0, 100.0, 60.0))],
    );
    let mut origines = vec![("t".to_string(), Rect::new(0.0, 0.0, 100.0, 50.0))];
    let r = pas(
        &mut s,
        &mut origines,
        "t",
        Rect::new(0.0, 0.0, 100.0, 120.0),
    );
    let u = boite(&s, "u");
    assert!(
        !se_recouvrent(u, boite(&s, "p")) && u.bottom() <= 170.0 - ECART + 0.01,
        "le voisin reste hors du mur : {u:?}"
    );
    assert!(r.top < 0.0, "le texte est monté : {r:?}");
    assert!((r.height - 120.0).abs() < 1e-9);
}

/// **À droite, il passe à la ligne** : un texte libre qui s'élargit vers une photo verrouillée
/// s'arrête à l'écart d'elle, et prend la hauteur que son contenu demande à cette largeur.
#[test]
fn bug_182_le_texte_qui_s_elargit_vers_un_mur_passe_a_la_ligne() {
    let mut s = store(
        vec![texte("t", (0.0, 0.0, 100.0, 50.0))],
        vec![mur("p", (200.0, 0.0, 100.0, 400.0))],
    );
    let mut origines = vec![("t".to_string(), Rect::new(0.0, 0.0, 100.0, 50.0))];
    let r = pas(&mut s, &mut origines, "t", Rect::new(0.0, 0.0, 300.0, 50.0));
    assert!(
        (r.right() - (200.0 - ECART)).abs() < 0.01,
        "sa largeur s'arrête à l'écart : {r:?}"
    );
    assert!(
        (r.height - 300.0 * 50.0 / r.width).abs() < 1e-6,
        "il passe à la ligne : {r:?}"
    );
    assert_eq!(r.top, 0.0, "rien ne bute en bas : il ne monte pas");
    assert!(!se_recouvrent(r, boite(&s, "p")));
}

/// **Le bord du monde est un mur comme un autre** : en bas, le texte monte ; à droite, il passe à
/// la ligne ; rien ne sort du monde, rien qu'une ouverture aurait à ramener.
#[test]
fn bug_182_le_texte_qui_grandit_au_bord_du_monde_reste_dedans() {
    let bas = (0.0, MONDE - 100.0, 100.0, 50.0);
    let droite = (MONDE - 150.0, 0.0, 100.0, 50.0);
    let mut s = store(vec![texte("bas", bas), texte("droite", droite)], vec![]);
    let mut origines = vec![("bas".to_string(), Rect::new(bas.0, bas.1, bas.2, bas.3))];
    let r = pas(
        &mut s,
        &mut origines,
        "bas",
        Rect::new(bas.0, bas.1, 100.0, 300.0),
    );
    assert!(
        (r.bottom() - (MONDE - ECART)).abs() < 0.01,
        "en bas, il monte : {r:?}"
    );
    assert!((r.height - 300.0).abs() < 1e-9);
    let d = Rect::new(droite.0, droite.1, droite.2, droite.3);
    let mut origines = vec![("droite".to_string(), d)];
    let r = pas(&mut s, &mut origines, "droite", Rect { width: 400.0, ..d });
    assert!(
        r.right() <= MONDE - ECART + 0.01,
        "à droite, il passe à la ligne : {r:?}"
    );
    assert!(r.height > 50.0 && r.top == 0.0, "{r:?}");
    assert!(s.project.ramener_au_monde().is_empty(), "rien à ramener");
}

/// **Serré entre deux murs, aucune lettre n'est refusée** : il ne peut ni monter ni rester au
/// large ; il grandit comme avant, et recouvre celui du bas (la limite, fiche 424).
#[test]
fn bug_182_serre_entre_deux_murs_le_texte_grandit_quand_meme() {
    let mut s = store(
        vec![texte("t", (0.0, 0.0, 100.0, 50.0))],
        vec![
            mur("haut", (0.0, -100.0, 100.0, 60.0)),
            mur("bas", (0.0, 100.0, 100.0, 60.0)),
        ],
    );
    let mut origines = vec![("t".to_string(), Rect::new(0.0, 0.0, 100.0, 50.0))];
    let r = pas(
        &mut s,
        &mut origines,
        "t",
        Rect::new(0.0, 0.0, 100.0, 200.0),
    );
    assert_eq!(r, Rect::new(0.0, 0.0, 100.0, 200.0));
}

/// **Déjà plus près du mur que l'écart, il ne s'en approche pas davantage** : son bas reste où il
/// était, il monte ; et la poignée peut encore l'élargir de côté (avant, tout geste butait).
#[test]
fn bug_182_deja_pres_du_mur_il_garde_son_ecart() {
    let mut s = store(
        vec![texte("t", (0.0, 40.0, 100.0, 50.0))],
        vec![mur("p", (0.0, 100.0, 100.0, 60.0))],
    );
    let mut origines = vec![("t".to_string(), Rect::new(0.0, 40.0, 100.0, 50.0))];
    let r = pas(
        &mut s,
        &mut origines,
        "t",
        Rect::new(0.0, 40.0, 100.0, 120.0),
    );
    assert!(
        (r.bottom() - 90.0).abs() < 0.01,
        "son bas reste à 10 du mur : {r:?}"
    );
    let b = s.project.active_board_id.clone();
    let large = Rect::new(r.left, r.top, 300.0, r.height);
    assert_eq!(
        s.borner_au_mur(&b, &[], "t", large),
        large,
        "de côté, rien ne bute"
    );
}

/// **Par la porte des agents, la même loi** : une IA qui allonge un texte posé au-dessus d'une
/// photo verrouillée le fait monter, et reçoit la boîte où il est vraiment.
#[test]
fn bug_182_le_texte_qu_une_ia_allonge_monte_aussi() {
    let mut s = store(
        vec![texte("t", (0.0, 0.0, 100.0, 50.0))],
        vec![mur("p", (0.0, 100.0, 100.0, 60.0))],
    );
    let b = s.project.active_board_id.clone();
    s.geste_d_agent(|s| s.tenir_la_taille_pour_un_agent(&b, "t", 100.0, &|_| 200.0))
        .expect("le geste");
    let t = boite(&s, "t");
    assert!((t.height - 200.0).abs() < 1e-9, "{t:?}");
    assert!(
        (t.bottom() - (100.0 - ECART)).abs() < 0.01,
        "il monte : {t:?}"
    );
}
