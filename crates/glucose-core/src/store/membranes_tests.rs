//! Les gardes des membranes : ce qu'un déplacement emporte, qui est une membrane, l'héritage d'une
//! membrane qui part (singe du 06/12).

use super::*;
use crate::types::BoardImage;

const B: &str = "main";

fn sur_un_tableau() -> Store {
    let mut s = Store::new("membranes");
    s.add_annotation(B, Annotation::membrane("m", 0.0, 0.0, 600.0, 400.0));
    let mut t = Annotation::text("t", 20.0, 20.0, "dedans");
    t.set_membrane_id(Some("m".into()));
    s.add_annotation(B, t);
    let mut i = BoardImage::new("i", 300.0, 200.0, 40.0, 40.0);
    i.membrane_id = Some("m".into());
    s.add_image(B, i);
    s.add_annotation(B, Annotation::text("x", 2000.0, 2000.0, "dehors"));
    s
}

fn tableau(s: &Store) -> &Board {
    s.project
        .boards
        .iter()
        .find(|b| b.id == B)
        .expect("tableau")
}

#[test]
fn une_membrane_se_reconnait() {
    assert!(est_une_membrane(&Annotation::membrane(
        "m", 0.0, 0.0, 1.0, 1.0
    )));
    assert!(!est_une_membrane(&Annotation::text("t", 0.0, 0.0, "x")));
}

/// **Une membrane emporte ses membres** : leurs identifiants, et leurs boîtes pour l'aimant.
#[test]
fn l_emport_d_une_membrane_dit_ses_ids_et_ses_boites() {
    let s = sur_un_tableau();
    let b = tableau(&s);
    let e = Emport::de(b, &[], &["m".to_string()]);
    let mut ids: Vec<&str> = e.ids().map(String::as_str).collect();
    ids.sort_unstable();
    assert_eq!(ids, ["i", "m", "t"]);
    assert_eq!(e.boites(b).len(), 3, "la membrane, le texte, l'image");
    assert!(e.contient("t") && !e.contient("x"));
}

/// **Une membrane qui part rend ses membres à la première ascendante qui reste**, à travers
/// toute la chaîne des membranes qui partent avec elle.
#[test]
fn les_membres_d_une_chaine_de_membranes_qui_partent_vont_a_celle_qui_reste() {
    let mut s = Store::new("chaine");
    for (id, parent) in [("m1", Some("m2")), ("m2", Some("m3")), ("m3", None)] {
        let mut m = Annotation::membrane(id, 0.0, 0.0, 100.0, 100.0);
        m.set_membrane_id(parent.map(Into::into));
        s.add_annotation(B, m);
    }
    let mut i = BoardImage::new("i", 10.0, 10.0, 10.0, 10.0);
    i.membrane_id = Some("m1".into());
    s.add_image(B, i);
    let b = s
        .project
        .boards
        .iter_mut()
        .find(|b| b.id == B)
        .expect("tableau");
    let partantes: HashSet<&str> = HashSet::from(["m1", "m2"]);
    let edits = liberer_les_membres(b, &partantes);
    assert!(!edits.is_empty());
    let img = b.images.iter().find(|i| i.id == "i").expect("image");
    assert_eq!(img.membrane_id.as_deref(), Some("m3"));
}
