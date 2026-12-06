//! Le singe sur `annotations.rs` (fiche 230 § 4) : les coudes, le lanceur, le suivi des flèches,
//! le miroir et la chaîne de ce qui part.

use super::*;
use crate::types::ArrowPredicate;

fn coudes(s: &Store, b: &str, id: &str) -> Vec<(f64, f64)> {
    let b = s.project.boards.iter().find(|x| x.id == b).unwrap();
    match b.annotations.iter().find(|a| a.id() == id) {
        Some(Annotation::Arrow { waypoints, .. }) => waypoints.iter().map(|p| (p.x, p.y)).collect(),
        _ => panic!("pas de flèche {id}"),
    }
}

fn relier(s: &mut Store, b: &str, id: &str, de: &str, vers: &str) {
    let mut f = Annotation::arrow(id, 0.0, 0.0, 10.0, 10.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut f
    {
        (*source_id, *target_id) = (Some(de.into()), Some(vers.into()));
    }
    s.add_annotation(b, f);
}

fn depart() -> (Store, String) {
    let mut s = Store::new("singe");
    let b = s.project.active_board_id.clone();
    s.add_annotation(&b, Annotation::arrow("f", 0.0, 0.0, 100.0, 0.0));
    (s, b)
}

#[test]
fn test_les_coudes_s_inserent_se_deplacent_se_retirent() {
    let (mut s, b) = depart();
    s.insert_arrow_bend(&b, "f", 0, (1.0, 1.0));
    s.insert_arrow_bend(&b, "f", 0, (2.0, 2.0));
    s.insert_arrow_bend(&b, "f", 99, (3.0, 3.0));
    assert_eq!(coudes(&s, &b, "f"), [(2.0, 2.0), (1.0, 1.0), (3.0, 3.0)]);
    s.move_arrow_bend(&b, "f", 1, (9.0, 9.0));
    s.move_arrow_bend(&b, "f", 7, (8.0, 8.0));
    assert_eq!(coudes(&s, &b, "f"), [(2.0, 2.0), (9.0, 9.0), (3.0, 3.0)]);
    s.remove_arrow_bend(&b, "f", 3);
    assert_eq!(
        coudes(&s, &b, "f").len(),
        3,
        "un index inconnu ne fait rien"
    );
    s.remove_arrow_bend(&b, "f", 0);
    assert_eq!(coudes(&s, &b, "f"), [(9.0, 9.0), (3.0, 3.0)]);
    s.redresser_les_fleches(&b, &["f".to_string()]);
    assert!(coudes(&s, &b, "f").is_empty());
}

#[test]
fn test_figer_l_itineraire_en_coudes() {
    let (mut s, b) = depart();
    s.figer_arrow_route(&b, "f", &[]);
    assert!(coudes(&s, &b, "f").is_empty());
    s.figer_arrow_route(&b, "f", &[(5.0, 6.0), (7.0, 8.0)]);
    assert_eq!(coudes(&s, &b, "f"), [(5.0, 6.0), (7.0, 8.0)]);
}

#[test]
fn test_le_predicat_rend_le_nombre_de_fleches_touchees() {
    let (mut s, b) = depart();
    s.add_annotation(&b, Annotation::text("t", 0.0, 0.0, "t"));
    let ids = ["f".to_string(), "t".to_string()];
    assert_eq!(
        s.set_arrow_predicate(&b, &ids, Some(ArrowPredicate::Contredit)),
        1
    );
}

#[test]
fn test_le_lanceur_est_la_tuile_de_cet_identifiant() {
    let mut s = Store::new("singe");
    let b = s.project.active_board_id.clone();
    s.add_annotation(&b, Annotation::sticky("a", 0.0, 0.0, "a"));
    s.add_annotation(&b, Annotation::sticky("c", 0.0, 0.0, "c"));
    s.add_annotation(&b, Annotation::text("t", 0.0, 0.0, "t"));
    for (id, chemin) in [("a", "a.txt"), ("c", "c.txt")] {
        s.update_annotation(&b, id, |x| {
            if let Annotation::Sticky { source_file, .. } = x {
                *source_file = Some(chemin.into());
            }
        });
    }
    s.add_annotation(&b, Annotation::sticky("sans", 0.0, 0.0, "s"));
    assert_eq!(s.launcher_target("a"), Some("a.txt"));
    assert_eq!(s.launcher_target("c"), Some("c.txt"));
    assert_eq!(s.launcher_target("sans"), None);
    assert_eq!(s.launcher_target("t"), None);
    assert_eq!(s.launcher_target("inconnu"), None);
}

#[test]
fn test_deplacer_un_texte_fait_suivre_la_bonne_extremite() {
    let mut s = Store::new("singe");
    let b = s.project.active_board_id.clone();
    s.add_annotation(&b, Annotation::text("A", 0.0, 0.0, "a"));
    s.add_annotation(&b, Annotation::text("B", 500.0, 0.0, "b"));
    s.add_annotation(&b, Annotation::text("C", 900.0, 0.0, "c"));
    relier(&mut s, &b, "ab", "A", "B");
    relier(&mut s, &b, "bc", "B", "C");
    s.update_annotation(&b, "B", |x| x.translate(40.0, 30.0));
    let bout = |s: &Store, id: &str| {
        let bd = s.project.boards.iter().find(|x| x.id == b).unwrap();
        match bd.annotations.iter().find(|a| a.id() == id) {
            Some(Annotation::Arrow { x, y, x2, y2, .. }) => (*x, *y, *x2, *y2),
            _ => panic!(),
        }
    };
    assert_eq!(
        bout(&s, "ab"),
        (0.0, 0.0, 540.0, 30.0),
        "B est la cible de ab"
    );
    assert_eq!(
        bout(&s, "bc"),
        (540.0, 30.0, 10.0, 10.0),
        "B est la source de bc"
    );
}

#[test]
fn test_le_miroir_d_une_fleche_garde_sa_forme_et_se_rend() {
    let mut s = Store::new("singe");
    let b = s.project.active_board_id.clone();
    s.add_annotation(&b, Annotation::arrow("f", 100.0, 20.0, 150.0, 70.0));
    #[allow(deprecated)]
    let m = s
        .mirror_annotation(&b, "f", 300.0, 40.0)
        .expect("un miroir");
    let bd = s.project.boards.iter().find(|x| x.id == b).unwrap();
    match bd.annotations.iter().find(|a| a.id() == m) {
        Some(Annotation::Arrow { x, y, x2, y2, .. }) => {
            assert_eq!((*x, *y, *x2, *y2), (300.0, 40.0, 350.0, 90.0));
        }
        _ => panic!("le miroir d'une flèche est une flèche"),
    }
}

#[test]
fn test_une_chaine_de_fleches_part_entiere_meme_dans_le_desordre() {
    let mut s = Store::new("singe");
    let b = s.project.active_board_id.clone();
    s.add_annotation(&b, Annotation::text("A", 0.0, 0.0, "a"));
    s.add_annotation(&b, Annotation::text("B", 500.0, 0.0, "b"));
    // La seconde flèche vise la première, mais se lit avant elle : il faut deux passes.
    relier(&mut s, &b, "f2", "B", "f1");
    relier(&mut s, &b, "f1", "B", "A");
    let partent = ce_qui_part(&s.project.boards, &["A"]);
    assert!(
        partent.contains("f1") && partent.contains("f2"),
        "{partent:?}"
    );
    assert!(!partent.contains("B"));
}
