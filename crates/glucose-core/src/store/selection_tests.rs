//! Les gardes de la sélection : ses comptes, ses textes, ses copies et ses pixels (singe du 06/12).

use super::*;
use crate::types::{BoardImage, Grille};

const B: &str = "main";

fn photo(id: &str, largeur: f64, hauteur: f64, original: (f64, f64)) -> BoardImage {
    let mut i = BoardImage::new(id, 0.0, 0.0, largeur, hauteur);
    i.original_width = original.0;
    i.original_height = original.1;
    i
}

#[test]
fn le_compte_additionne_images_annotations_et_dossiers() {
    let mut s = Store::new("compte");
    assert_eq!(s.compte_de_la_selection(), 0);
    s.selected_image_ids = vec!["a".to_string()].into();
    s.selected_annotation_ids = vec!["b".to_string(), "c".to_string()].into();
    s.selected_folder_ids = (vec!["d", "e", "f", "g"]
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>())
    .into();
    assert_eq!(s.compte_de_la_selection(), 7);
}

#[test]
fn le_texte_de_la_selection_joint_les_textes_choisis_seuls() {
    let mut s = Store::new("texte");
    assert_eq!(s.selection_as_text(), None);
    s.add_annotation(B, Annotation::text("a", 0.0, 0.0, "un"));
    s.add_annotation(B, Annotation::sticky("b", 500.0, 0.0, "deux"));
    s.add_annotation(B, Annotation::text("v", 900.0, 0.0, "   "));
    s.add_annotation(B, Annotation::text("autre", 0.0, 900.0, "pas choisi"));
    s.clear_selection();
    s.selected_annotation_ids = vec!["a".to_string(), "v".to_string(), "b".to_string()].into();
    assert_eq!(s.selection_as_text().as_deref(), Some("un\n\ndeux"));
    s.selected_annotation_ids = vec!["v".to_string()].into();
    assert_eq!(
        s.selection_as_text(),
        None,
        "un texte blanc n'est pas un texte"
    );
    s.clear_selection();
    assert_eq!(s.selection_as_text(), None);
}

#[test]
fn les_fleches_et_les_post_it_choisis_sont_rendus() {
    let mut s = Store::new("sortes");
    s.add_annotation(B, Annotation::arrow("f", 0.0, 0.0, 10.0, 10.0));
    s.add_annotation(B, Annotation::sticky("p", 300.0, 0.0, "note"));
    s.add_annotation(B, Annotation::text("t", 600.0, 0.0, "texte"));
    s.selected_annotation_ids = vec!["f".to_string(), "p".to_string(), "t".to_string()].into();
    let ids = |v: Vec<&Annotation>| v.iter().map(|a| a.id().to_string()).collect::<Vec<_>>();
    assert_eq!(ids(s.selected_arrows()), ["f"]);
    assert_eq!(ids(s.selected_stickies()), ["p"]);
}

#[test]
fn la_copie_de_la_selection_ne_garde_que_le_choisi() {
    let mut s = Store::new("copie");
    s.add_image(B, BoardImage::new("a", 0.0, 0.0, 10.0, 10.0));
    s.add_image(B, BoardImage::new("b", 200.0, 0.0, 10.0, 10.0));
    s.add_annotation(B, Annotation::text("t", 0.0, 300.0, "x"));
    s.add_annotation(B, Annotation::text("u", 400.0, 300.0, "y"));
    s.clear_selection();
    s.selected_image_ids = vec!["a".to_string()].into();
    s.selected_annotation_ids = vec!["u".to_string()].into();
    let c = s.copie_a_exporter(true);
    let b = c.active_board().expect("tableau");
    assert_eq!(b.images.len(), 1);
    assert_eq!(b.images[0].id, "a");
    assert_eq!(b.annotations.len(), 1);
    assert_eq!(b.annotations[0].id(), "u");
    let tout = s.copie_a_exporter(false);
    assert_eq!(tout.active_board().expect("tableau").images.len(), 2);
}

#[test]
fn la_copie_du_storyboard_garde_celui_qu_on_nomme() {
    let mut s = Store::new("planches");
    let un = s
        .poser_le_storyboard(B, Grille::default(), (0.0, 0.0))
        .expect("posé");
    let deux = s
        .poser_le_storyboard(B, Grille::default(), (0.0, 600.0))
        .expect("posé");
    for nom in [&un, &deux] {
        let c = s.copie_du_storyboard(nom);
        let b = c.active_board().expect("tableau");
        assert_eq!(b.storyboards.len(), 1);
        assert_eq!(&b.storyboards[0].id, nom);
        assert!(b.panels.iter().all(|p| &p.storyboard == nom));
    }
}

#[test]
fn les_pixels_des_photos_comptent_la_densite_et_oublient_les_videos() {
    let mut s = Store::new("pixels");
    assert_eq!(s.les_pixels_des_photos(), (0.0, 0.0));
    assert_eq!(s.la_photo_la_plus_serree(), 0.0);
    s.add_image(B, photo("a", 100.0, 50.0, (400.0, 200.0)));
    s.add_image(B, photo("b", 10.0, 10.0, (5.0, 5.0)));
    assert_eq!(s.la_photo_la_plus_serree(), 4.0);
    let mut v = photo("v", 10.0, 10.0, (1000.0, 1000.0));
    v.is_video = true;
    s.add_image(B, v);
    // a : 80 000 pixels à 4 par unité → 5 000 à 100 % ; b : 25, jamais agrandie.
    assert_eq!(s.les_pixels_des_photos(), (5025.0, 80025.0));
}

#[test]
fn a_des_annotations_suit_le_tableau() {
    let mut s = Store::new("vide");
    assert!(!s.a_des_annotations());
    s.add_annotation(B, Annotation::text("t", 0.0, 0.0, "x"));
    assert!(s.a_des_annotations());
}

/// **536 — exporter une membrane choisie emporte ce qu'elle porte** (fiche 706) : une boîte vide, avant. Ce qu'un
/// export montre est exactement ce que copier emporte, un étage plus bas compris, et rien du dehors.
#[test]
fn bug_536_la_copie_d_une_membrane_emporte_son_contenu() {
    let chez = |mut a: Annotation, m: &str| {
        a.set_membrane_id(Some(m.to_string()));
        a
    };
    let lien = |id: &str, de: &str, vers: &str| {
        let mut f = Annotation::arrow(id, 0.0, 0.0, 10.0, 10.0);
        if let Annotation::Arrow {
            source_id,
            target_id,
            ..
        } = &mut f
        {
            (*source_id, *target_id) = (Some(de.into()), Some(vers.into()));
        }
        f
    };
    let mut s = Store::new("membrane");
    s.add_annotation(B, Annotation::membrane("m", 0.0, 0.0, 900.0, 900.0));
    let dedans = Annotation::membrane("n", 50.0, 50.0, 400.0, 400.0);
    s.add_annotation(B, chez(dedans, "m"));
    s.add_annotation(B, chez(Annotation::text("t", 100.0, 100.0, "dedans"), "n"));
    s.add_annotation(B, Annotation::text("u", 2000.0, 0.0, "dehors"));
    let mut p = BoardImage::new("p", 600.0, 600.0, 10.0, 10.0);
    p.membrane_id = Some("m".into());
    s.add_image(B, p);
    s.add_image(B, BoardImage::new("q", 3000.0, 0.0, 10.0, 10.0));
    s.add_annotation(B, lien("entre", "t", "p"));
    s.add_annotation(B, lien("dehors", "t", "u"));
    s.clear_selection();
    s.selected_annotation_ids = vec!["m".to_string()].into();

    let noms = |b: &crate::types::Board| {
        let mut n: Vec<String> = (b.images.iter().map(|i| i.id.clone()))
            .chain(b.annotations.iter().map(|a| a.id().to_string()))
            .collect();
        n.sort();
        n
    };
    let c = s.copie_a_exporter(true);
    let exporte = noms(c.active_board().expect("tableau"));
    assert_eq!(exporte, ["entre", "m", "n", "p", "t"]);
    let lot = s.extraire_la_selection(B).expect("un lot");
    assert_eq!(exporte, noms(&lot.boards[0]), "ce que copier emporte");
}
