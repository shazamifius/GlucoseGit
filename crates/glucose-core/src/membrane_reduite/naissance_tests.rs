//! Un nœud naît là où on le voit (🐞 341) : la géométrie seule, membrane par membrane.

use super::*;
use crate::membrane_space::MARGE_DE_MEMBRANE as P;
use crate::store::Store;
use crate::types::{BoardImage, MembraneMode};

/// Une minimisée de 400 × 400 utiles, son point fixe en (0, 0), dont le contenu va jusqu'à 800 :
/// k = 1/2. Rend le document et son tableau.
fn monde() -> (Store, String) {
    let mut s = Store::new("naissance");
    let b = s.project.active_board_id.clone();
    if let Some(board) = s.active_board_mut() {
        board.annotations.clear();
        board.images.clear();
        let mut m = Annotation::membrane("m", -P, -P, 400.0 + 2.0 * P, 400.0 + 2.0 * P);
        if let Annotation::Membrane { mode, .. } = &mut m {
            *mode = MembraneMode::Minimized;
        }
        let mut fond = Annotation::membrane("fond", 700.0, 700.0, 100.0, 100.0);
        fond.set_membrane_id(Some("m".into()));
        board.annotations.extend([m, fond]);
    }
    (s, b)
}

fn boite(s: &Store, b: &str, id: &str) -> Rect {
    s.project
        .annotation(b, id)
        .and_then(Annotation::rect)
        .expect("une boîte")
}

fn dans(s: &Store, b: &str, id: &str) -> Option<String> {
    let a = s.project.annotation(b, id).expect("un nœud");
    a.membrane_id().map(str::to_string)
}

/// Où l'œil voit ce nœud, `focus` compris : la définition même du rendu.
fn vue(s: &Store, b: &str, id: &str) -> Rect {
    let carte = carte_des_reductions(s.board(b).expect("un tableau"), s.focus.as_deref());
    boite_dessinee(carte.as_ref(), id, boite(s, b, id))
}

fn texte(id: &str, (x, y): (f64, f64)) -> Annotation {
    let mut a = Annotation::text(id, x, y, "neuf");
    if let Annotation::Text { width, height, .. } = &mut a {
        (*width, *height) = (Some(80.0), Some(40.0));
    }
    a
}

#[test]
fn bug_341_un_texte_nait_sous_le_curseur_a_sa_taille_vraie() {
    let (mut s, b) = monde();
    s.add_annotation(&b, texte("t", (100.0, 120.0)));
    assert_eq!(dans(&s, &b, "t").as_deref(), Some("m"));
    assert_eq!(boite(&s, &b, "t"), Rect::new(200.0, 240.0, 80.0, 40.0));
    assert_eq!(vue(&s, &b, "t"), Rect::new(100.0, 120.0, 40.0, 20.0));
}

#[test]
fn bug_341_une_photo_nait_par_son_centre() {
    let (mut s, b) = monde();
    s.add_image(&b, BoardImage::new("p", 100.0, 120.0, 60.0, 40.0));
    let p = s.image(&b, "p").expect("la photo");
    assert_eq!((p.x, p.y, p.width, p.height), (200.0, 240.0, 60.0, 40.0));
    assert_eq!(p.membrane_id.as_deref(), Some("m"));
}

/// Une membrane tracée garde la boîte qu'on a tracée, vue : elle entoure ce qu'on a entouré.
#[test]
fn bug_341_une_membrane_tracee_entoure_ce_qu_on_voit() {
    let (mut s, b) = monde();
    let trace = Rect::new(280.0, 280.0, 130.0, 130.0);
    s.add_annotation(
        &b,
        Annotation::membrane("n", trace.left, trace.top, trace.width, trace.height),
    );
    s.adopter_ce_qu_elle_entoure(&b, "n");
    assert_eq!(boite(&s, &b, "n"), Rect::new(560.0, 560.0, 260.0, 260.0));
    assert_eq!(
        dans(&s, &b, "fond").as_deref(),
        Some("n"),
        "ce que l'œil y voit"
    );
}

/// Une minimisée dans une autre : les deux échelles se défont.
#[test]
fn bug_341_une_minimisee_dans_une_autre() {
    let (mut s, b) = monde();
    if let Some(board) = s.active_board_mut() {
        let mut n =
            Annotation::membrane("n", 200.0 - P, 200.0 - P, 200.0 + 2.0 * P, 200.0 + 2.0 * P);
        if let Annotation::Membrane { mode, .. } = &mut n {
            *mode = MembraneMode::Minimized;
        }
        n.set_membrane_id(Some("m".into()));
        let mut bout = texte("bout", (520.0, 560.0));
        bout.set_membrane_id(Some("n".into()));
        board.annotations.extend([n, bout]);
    }
    // « n » se voit de (100, 100) à (200, 200), et son contenu à l'échelle 1/4.
    s.add_annotation(&b, texte("t", (110.0, 120.0)));
    assert_eq!(dans(&s, &b, "t").as_deref(), Some("n"));
    let v = vue(&s, &b, "t");
    assert!(
        (v.left - 110.0).abs() < 1e-9 && (v.top - 120.0).abs() < 1e-9,
        "{v:?}"
    );
    assert!((v.width - 20.0).abs() < 1e-9, "à l'échelle 1/4 : {v:?}");
}

/// Une membrane **ordinaire** dans une minimisée n'a pas d'échelle à elle : c'est celle de la minimisée
/// qui place ce qu'on pose dedans.
#[test]
fn bug_341_dans_une_ordinaire_d_une_minimisee() {
    let (mut s, b) = monde();
    let mut n = Annotation::membrane("n", 200.0, 200.0, 200.0, 200.0);
    n.set_membrane_id(Some("m".into()));
    if let Some(board) = s.active_board_mut() {
        board.annotations.push(n);
    }
    s.add_annotation(&b, texte("t", (110.0, 120.0)));
    assert_eq!(dans(&s, &b, "t").as_deref(), Some("n"));
    assert_eq!(boite(&s, &b, "t"), Rect::new(220.0, 240.0, 80.0, 40.0));
    assert_eq!(vue(&s, &b, "t"), Rect::new(110.0, 120.0, 40.0, 20.0));
}

/// **Entré dans la minimisée**, on la voit en grand : ce qu'on y pose reste là, et lui appartient,
/// même au-delà de la petite boîte qu'elle a vue du dehors.
#[test]
fn bug_341_entre_dans_la_minimisee_rien_ne_se_convertit() {
    let (mut s, b) = monde();
    s.focus = Some("m".into());
    s.add_annotation(&b, texte("t", (600.0, 500.0)));
    assert_eq!(dans(&s, &b, "t").as_deref(), Some("m"));
    assert_eq!(boite(&s, &b, "t"), Rect::new(600.0, 500.0, 80.0, 40.0));
}

/// Une petite minimisée qui en contient une grande, vue du dedans : on pose chez soi.
#[test]
fn bug_341_de_l_interieur_on_pose_chez_soi() {
    let (mut s, b) = monde();
    if let Some(board) = s.active_board_mut() {
        let mut dehors = Annotation::membrane("dehors", 0.0, 0.0, 300.0, 300.0);
        if let Annotation::Membrane { mode, .. } = &mut dehors {
            *mode = MembraneMode::Minimized;
        }
        board.annotations.push(dehors);
        for a in board.annotations.iter_mut().filter(|a| a.id() == "m") {
            a.set_membrane_id(Some("dehors".into()));
        }
    }
    s.focus = Some("m".into());
    s.add_annotation(&b, texte("t", (100.0, 100.0)));
    assert_eq!(dans(&s, &b, "t").as_deref(), Some("m"));
}

/// Dehors, rien ne change ; et une membrane ordinaire ne convertit rien.
#[test]
fn bug_341_dehors_et_dans_une_ordinaire_la_place_est_la_place() {
    let (mut s, b) = monde();
    s.add_annotation(&b, Annotation::membrane("o", 2000.0, 0.0, 500.0, 500.0));
    s.add_annotation(&b, texte("dehors", (1000.0, 0.0)));
    s.add_annotation(&b, texte("dedans", (2100.0, 100.0)));
    assert_eq!(dans(&s, &b, "dehors"), None);
    assert_eq!(dans(&s, &b, "dedans").as_deref(), Some("o"));
    assert_eq!(boite(&s, &b, "dehors"), Rect::new(1000.0, 0.0, 80.0, 40.0));
    assert_eq!(
        boite(&s, &b, "dedans"),
        Rect::new(2100.0, 100.0, 80.0, 40.0)
    );
}

/// Grouper des nœuds d'une minimisée part de leurs places vraies : le cadre ne se convertit pas.
#[test]
fn bug_341_un_groupe_reste_autour_des_siens() {
    // « près » a sa place vraie sous la petite boîte de la minimisée : lue comme une place vue, elle
    // partirait deux fois plus loin. Celle de « fond » est au-delà, où rien ne la convertirait.
    for id in ["fond", "près"] {
        let (mut s, b) = monde();
        let mut pres = Annotation::membrane("près", 200.0, 200.0, 100.0, 100.0);
        pres.set_membrane_id(Some("m".into()));
        if let Some(board) = s.active_board_mut() {
            board.annotations.push(pres);
        }
        let groupe = s.grouper(&b, &[id.to_string()]).expect("un groupe");
        let (g, n) = (boite(&s, &b, &groupe), boite(&s, &b, id));
        assert!(
            g.left < n.left && g.right() > n.right(),
            "{g:?} autour de {n:?}"
        );
        assert_eq!(dans(&s, &b, &groupe).as_deref(), Some("m"));
        assert_eq!(dans(&s, &b, id).as_deref(), Some(groupe.as_str()));
    }
}

/// Une IA qui nomme la membrane dit une place du dedans ; sans nom, une place du tableau.
#[test]
fn bug_341_une_ia_dit_la_place_du_dedans_ou_celle_du_tableau() {
    let (mut s, b) = monde();
    let dedans = texte("dedans", (100.0, 120.0));
    s.poser_pour_un_agent(&b, dedans, Some("m")).expect("posé");
    assert_eq!(
        boite(&s, &b, "dedans").left,
        100.0,
        "sa place est celle qu'elle dit"
    );
    s.poser_pour_un_agent(&b, texte("vu", (100.0, 120.0)), None)
        .expect("posé");
    assert_eq!(
        vue(&s, &b, "vu").left,
        100.0,
        "elle se voit là où elle l'a dit"
    );
}

/// Deux textes copiés ailleurs, collés au point `centre` du tableau tel qu'on le voit : leurs boîtes.
fn coller_deux_textes(s: &mut Store, b: &str, centre: (f64, f64)) -> Vec<(Option<String>, Rect)> {
    use crate::store::{Provenance, Reponses};
    let mut source = Store::new("source");
    let t = source.project.active_board_id.clone();
    if let Some(board) = source.active_board_mut() {
        board.annotations.clear();
        (board.annotations).extend([texte("x", (0.0, 0.0)), texte("y", (160.0, 0.0))]);
    }
    source.set_selected_annotation_ids(vec!["x".into(), "y".into()]);
    let lot = source.extraire_la_selection(&t).expect("un lot");
    let poses = s.coller_un_lot(b, lot, centre, Provenance::Ailleurs, &Reponses::default());
    let poses = poses.expect("collé");
    poses
        .iter()
        .map(|id| (dans(s, b, id), boite(s, b, id)))
        .collect()
}

/// Un lot collé garde ses écarts, et son milieu reste sous la main.
#[test]
fn bug_341_un_lot_colle_reste_sous_la_main() {
    let (mut s, b) = monde();
    let poses = coller_deux_textes(&mut s, &b, (200.0, 200.0));
    let m = Some("m".to_string());
    // Le milieu vu, (200, 200), est (400, 400) dans la minimisée : le lot vrai, 240 × 40, autour.
    assert_eq!(
        poses,
        [
            (m.clone(), Rect::new(280.0, 380.0, 80.0, 40.0)),
            (m, Rect::new(440.0, 380.0, 80.0, 40.0)),
        ]
    );
}

/// Entré dans la minimisée, on colle dans le cadre qu'on lui voit, sans rien convertir.
#[test]
fn bug_341_un_lot_colle_de_l_interieur_y_reste() {
    let (mut s, b) = monde();
    s.focus = Some("m".into());
    let poses = coller_deux_textes(&mut s, &b, (600.0, 500.0));
    let m = Some("m".to_string());
    assert_eq!(
        poses,
        [
            (m.clone(), Rect::new(480.0, 480.0, 80.0, 40.0)),
            (m, Rect::new(640.0, 480.0, 80.0, 40.0)),
        ]
    );
}
