//! Le singe sur `images.rs` (fiche 230 § 4) : les comptes, les miroirs en cascade, ce qui part
//! avec une image, la sélection supprimée d'un geste.

use super::*;
use crate::store::journal::Edit;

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
    let s = Store::new("singe");
    let b = s.project.active_board_id.clone();
    (s, b)
}

#[test]
fn test_les_comptes_du_tableau_actif() {
    let (mut s, b) = depart();
    assert_eq!((s.nombre_de_noeuds(), s.nombre_d_images()), (0, 0));
    for i in 0..2 {
        s.add_image(&b, BoardImage::new(format!("i{i}"), 0.0, 0.0, 1.0, 1.0));
    }
    for i in 0..3 {
        s.add_annotation(&b, Annotation::text(format!("t{i}"), 0.0, 0.0, "t"));
    }
    for (id, x) in [("d", 5000.0), ("e", 7000.0)] {
        let mut d = crate::types::CanvasFolder::new(id, id, "");
        (d.x, d.y, d.width, d.height) = (x, x, 10.0, 10.0);
        s.create_folder(&b, d);
    }
    assert_eq!(s.nombre_d_images(), 2);
    assert_eq!(s.nombre_de_noeuds(), 2 + 3 + 2);
    assert_eq!(s.ids_des_images(&b).len(), 2);
    assert!(s.ids_des_images("inconnu").is_empty());
}

#[test]
fn test_les_ids_des_images_dans_l_ordre_et_par_tableau() {
    let (mut s, b) = depart();
    let autre = s.add_board("Autre");
    s.add_image(&b, BoardImage::new("a", 0.0, 0.0, 1.0, 1.0));
    s.add_image(&b, BoardImage::new("b", 0.0, 0.0, 1.0, 1.0));
    s.add_image(&autre, BoardImage::new("z", 0.0, 0.0, 1.0, 1.0));
    assert_eq!(s.ids_des_images(&b), ["a", "b"]);
    assert_eq!(s.ids_des_images(&autre), ["z"]);
}

#[test]
fn test_retirer_une_image_emporte_ses_miroirs_et_ses_fleches_seulement() {
    let (mut s, b) = depart();
    let autre = s.add_board("Autre");
    s.add_image(&b, BoardImage::new("o", 0.0, 0.0, 1.0, 1.0));
    s.add_image(&b, BoardImage::new("libre", 500.0, 0.0, 1.0, 1.0));
    let mut m = BoardImage::new("m", 0.0, 0.0, 1.0, 1.0);
    m.mirror_of = Some("o".into());
    s.add_image(&autre, m);
    let mut mm = BoardImage::new("mm", 0.0, 0.0, 1.0, 1.0);
    mm.mirror_of = Some("m".into());
    s.add_image(&b, mm);
    let mut etranger = BoardImage::new("etranger", 0.0, 0.0, 1.0, 1.0);
    etranger.mirror_of = Some("libre".into());
    s.add_image(&autre, etranger);
    relier(&mut s, &b, "sur_o", "o", "libre");
    relier(&mut s, &b, "ailleurs", "libre", "etranger");
    s.remove_images(&b, &["o"]);
    let ids = |s: &Store, t: &str| -> Vec<String> {
        s.project
            .boards
            .iter()
            .find(|x| x.id == t)
            .unwrap()
            .images
            .iter()
            .map(|i| i.id.clone())
            .collect()
    };
    assert_eq!(ids(&s, &b), ["libre"]);
    assert_eq!(ids(&s, &autre), ["etranger"]);
    let fl: Vec<_> = s
        .active_board()
        .unwrap()
        .annotations
        .iter()
        .map(|a| a.id().to_string())
        .collect();
    assert_eq!(fl, ["ailleurs"]);
    assert!(s.undo());
    assert_eq!(
        ids(&s, &b).len() + ids(&s, &autre).len(),
        5,
        "un seul geste"
    );
}

#[test]
fn test_la_translation_des_images_laisse_les_verrouillees_et_les_autres() {
    let (mut s, b) = depart();
    s.add_image(&b, BoardImage::new("a", 0.0, 0.0, 1.0, 1.0));
    s.add_image(&b, BoardImage::new("b", 0.0, 0.0, 1.0, 1.0));
    let mut c = BoardImage::new("c", 0.0, 0.0, 1.0, 1.0);
    c.locked = true;
    s.add_image(&b, c);
    let Some(Edit::Translation { images, .. }) =
        s.translation_des_images(&b, &["a".to_string(), "c".to_string()])
    else {
        panic!("une translation");
    };
    assert_eq!(images, [0]);
}

#[test]
fn test_supprimer_la_selection_d_un_geste() {
    let (mut s, b) = depart();
    s.add_image(&b, BoardImage::new("i", 9000.0, 9000.0, 1.0, 1.0));
    s.add_annotation(&b, Annotation::text("t", 9500.0, 9000.0, "t"));
    s.create_folder(&b, {
        let mut d = crate::types::CanvasFolder::new("d", "D", "");
        (d.x, d.y, d.width, d.height) = (-5000.0, -5000.0, 10.0, 10.0);
        d
    });
    s.selected_image_ids = vec!["i".to_string()].into();
    s.selected_annotation_ids = vec!["t".to_string()].into();
    s.selected_folder_ids = vec!["d".to_string()].into();
    s.delete_selected(&b);
    let bd = s.active_board().unwrap();
    assert!(bd.images.is_empty() && bd.annotations.is_empty() && bd.folders.is_empty());
    assert!(s.undo());
    let bd = s.active_board().unwrap();
    assert_eq!(
        (bd.images.len(), bd.annotations.len(), bd.folders.len()),
        (1, 1, 1)
    );
}

#[test]
fn test_les_images_a_organiser_sont_la_selection_ou_tout() {
    let (mut s, b) = depart();
    s.add_image(&b, BoardImage::new("a", 0.0, 0.0, 1.0, 1.0));
    s.add_image(&b, BoardImage::new("b", 0.0, 0.0, 1.0, 1.0));
    s.selected_image_ids.clear();
    assert_eq!(s.images_a_organiser().len(), 2);
    s.selected_image_ids = vec!["b".to_string()].into();
    let ids: Vec<_> = s.images_a_organiser().into_iter().map(|i| i.id).collect();
    assert_eq!(ids, ["b"]);
}
