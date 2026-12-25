//! **Une membrane n'entre jamais dans une plus petite qu'elle** (🐞 342) : tracée, glissée, déposée ou
//! collée. Seul son milieu décidait : tracée autour d'une petite, la grande naissait dedans.

use super::*;
use crate::types::MembraneMode;

/// Une petite membrane en (100, 100), 100 × 100, libre.
fn petite() -> (Store, String) {
    let mut s = Store::new("342");
    let t = s.project.active_board_id.clone();
    s.active_board_mut()
        .expect("un tableau")
        .annotations
        .clear();
    s.add_annotation(
        &t,
        Annotation::membrane("petite", 100.0, 100.0, 100.0, 100.0),
    );
    (s, t)
}

fn chez(s: &Store, id: &str) -> Option<String> {
    let t = s.active_board_id().to_string();
    let a = s.project.annotation(&t, id).expect("une annotation");
    a.membrane_id().map(str::to_string)
}

#[test]
fn bug_342_tracee_autour_d_une_petite_elle_la_prend() {
    let (mut s, t) = petite();
    s.add_annotation(&t, Annotation::membrane("grande", 0.0, 0.0, 300.0, 300.0));
    assert_eq!(chez(&s, "grande"), None, "son milieu est dans la petite");
    s.adopter_ce_qu_elle_entoure(&t, "grande");
    assert_eq!(chez(&s, "petite").as_deref(), Some("grande"));
    // Un texte, lui, entre où son milieu tombe, même plus grand qu'elle.
    let mut mot = Annotation::text("mot", 0.0, 120.0, "un mot");
    if let Annotation::Text { width, height, .. } = &mut mot {
        (*width, *height) = (Some(300.0), Some(60.0));
    }
    s.add_annotation(&t, mot);
    assert_eq!(chez(&s, "mot").as_deref(), Some("petite"));
}

#[test]
fn bug_342_dans_une_minimisee_l_aire_est_celle_qu_on_voit() {
    let (mut s, t) = petite();
    let b = s.active_board_mut().expect("un tableau");
    if let Annotation::Membrane { mode, .. } = &mut b.annotations[0] {
        *mode = MembraneMode::Minimized;
    }
    let mut loin = Annotation::membrane("loin", 1000.0, 1000.0, 80.0, 80.0);
    loin.set_membrane_id(Some("petite".into()));
    b.annotations.push(loin);
    // Plus petite à l'œil que la minimisée : elle y entre, et sa boîte vraie est plus grande qu'elle.
    s.add_annotation(&t, Annotation::membrane("neuve", 140.0, 140.0, 40.0, 40.0));
    assert_eq!(chez(&s, "neuve").as_deref(), Some("petite"));
    let vraie = s.project.annotation(&t, "neuve").and_then(Annotation::rect);
    assert!(
        vraie.is_some_and(|r| r.width > 100.0),
        "aveugle : {vraie:?}"
    );
}

/// **Glissée** : le curseur ou le milieu sur la petite, elle reste dehors ; la petite, elle, entre dans la grande.
#[test]
fn bug_342_glissee_sur_une_petite_elle_n_y_entre_pas() {
    let (mut s, t) = petite();
    s.add_annotation(
        &t,
        Annotation::membrane("grande", 1000.0, 0.0, 300.0, 300.0),
    );
    s.set_selected_annotation_ids(vec!["grande".into()]);
    s.update_annotation(&t, "grande", |a| a.translate(-1000.0, 0.0));
    assert!(
        !s.deposer_la_selection_sous(&t, (150.0, 150.0)),
        "sous le curseur"
    );
    s.rattacher_la_selection(&t);
    assert_eq!(chez(&s, "grande"), None, "par son milieu");
    s.set_selected_annotation_ids(vec!["petite".into()]);
    assert!(s.deposer_la_selection_sous(&t, (150.0, 150.0)));
    assert_eq!(chez(&s, "petite").as_deref(), Some("grande"));
}

/// **De même taille**, rien ne change : l'une entre dans l'autre, jamais en rond.
#[test]
fn bug_342_deux_membranes_de_meme_taille() {
    let (mut s, t) = petite();
    s.add_annotation(
        &t,
        Annotation::membrane("jumelle", 100.0, 100.0, 100.0, 100.0),
    );
    assert_eq!(chez(&s, "jumelle").as_deref(), Some("petite"));
    s.set_selected_annotation_ids(vec!["petite".into()]);
    s.rattacher_la_selection(&t);
    assert_eq!(chez(&s, "petite"), None);
}

/// **Agrandie**, elle ne change pas de membrane, même devenue plus grande que la sienne : tirer un coin
/// ne range rien. C'est au prochain dépôt que la règle la juge, et l'autre peut alors y entrer.
#[test]
fn bug_342_agrandie_elle_reste_chez_elle_jusqu_au_prochain_depot() {
    let (mut s, t) = petite();
    s.add_annotation(&t, Annotation::membrane("dedans", 130.0, 130.0, 40.0, 40.0));
    assert_eq!(chez(&s, "dedans").as_deref(), Some("petite"));
    assert!(s.set_annotation_rect(&t, "dedans", Rect::new(50.0, 50.0, 200.0, 200.0)));
    assert_eq!(
        chez(&s, "dedans").as_deref(),
        Some("petite"),
        "agrandir ne range pas"
    );
    s.set_selected_annotation_ids(vec!["dedans".into()]);
    s.rattacher_la_selection(&t);
    assert_eq!(
        chez(&s, "dedans"),
        None,
        "au dépôt, la petite ne la tient plus"
    );
    s.set_selected_annotation_ids(vec!["petite".into()]);
    s.rattacher_la_selection(&t);
    assert_eq!(chez(&s, "petite").as_deref(), Some("dedans"));
    assert_eq!(chez(&s, "dedans"), None, "jamais en rond");
}
