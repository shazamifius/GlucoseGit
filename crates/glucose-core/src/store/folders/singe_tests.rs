//! Le singe sur `folders.rs` (fiche 230 § 4) : ce que les mutants vivants laissaient passer.

use crate::store::agents::Refus;
use crate::store::Store;
use crate::types::{Annotation, BoardImage, CanvasFolder};

fn dossier(id: &str, x: f64, y: f64, l: f64, h: f64) -> CanvasFolder {
    let mut d = CanvasFolder::new(id, "Dossier", "");
    (d.x, d.y, d.width, d.height) = (x, y, l, h);
    d
}

fn tableau(store: &Store, id: &str) -> crate::types::Board {
    store
        .project
        .boards
        .iter()
        .find(|b| b.id == id)
        .unwrap()
        .clone()
}

/// Le contenu capturé se remet à l'endroit, relatif au coin du dossier : x et y, images et notes.
#[test]
fn test_le_contenu_capture_devient_relatif_au_coin_du_dossier() {
    let mut s = Store::new("singe");
    let b = s.project.active_board_id.clone();
    s.add_image(&b, BoardImage::new("i", 150.0, 270.0, 10.0, 10.0));
    s.add_annotation(&b, Annotation::text("t", 160.0, 280.0, "t"));
    s.create_folder(&b, dossier("d", 100.0, 200.0, 300.0, 300.0));
    let enfant = s.active_board().unwrap().folders[0].child_board_id.clone();
    let e = tableau(&s, &enfant);
    assert_eq!((e.images[0].x, e.images[0].y), (50.0, 70.0));
    assert_eq!((e.annotations[0].x(), e.annotations[0].y()), (60.0, 80.0));
}

/// Le badge compte images, notes (texte et pense-bête) et sous-dossiers — pas les flèches.
#[test]
fn test_le_compte_d_un_dossier() {
    let mut s = Store::new("singe");
    let b = s.project.active_board_id.clone();
    s.create_folder(&b, dossier("d", 5000.0, 5000.0, 10.0, 10.0));
    let enfant = s.active_board().unwrap().folders[0].child_board_id.clone();
    s.create_folder(&b, dossier("autre", 9000.0, 9000.0, 10.0, 10.0));
    for i in 0..2 {
        s.add_image(
            &enfant,
            BoardImage::new(format!("i{i}"), 0.0, 0.0, 1.0, 1.0),
        );
    }
    for i in 0..2 {
        s.add_annotation(&enfant, Annotation::text(format!("t{i}"), 0.0, 0.0, "t"));
    }
    s.add_annotation(&enfant, Annotation::sticky("p", 0.0, 0.0, "p"));
    s.add_annotation(&enfant, Annotation::arrow("f", 0.0, 0.0, 5.0, 5.0));
    s.create_folder(&enfant, dossier("sous", 5000.0, 5000.0, 10.0, 10.0));
    s.create_folder(&enfant, dossier("sous2", 7000.0, 7000.0, 10.0, 10.0));
    assert_eq!(s.folder_child_count(&enfant), 2 + 3 + 2);
    assert_eq!(s.folder_child_count("inconnu"), 0);
}

/// Retirer un dossier ne retire pas les flèches qui n'ont rien à voir avec lui, et ramène
/// l'onglet actif au parent quand il visait le tableau du dossier.
#[test]
fn test_retirer_un_dossier_garde_les_autres_fleches_et_recale_l_onglet() {
    let mut s = Store::new("singe");
    let b = s.project.active_board_id.clone();
    s.add_annotation(&b, Annotation::text("A", 0.0, 0.0, "a"));
    s.add_annotation(&b, Annotation::text("B", 1000.0, 0.0, "b"));
    let mut f = Annotation::arrow("f", 400.0, 0.0, 600.0, 0.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut f
    {
        (*source_id, *target_id) = (Some("A".into()), Some("B".into()));
    }
    s.add_annotation(&b, f);
    s.create_folder(&b, dossier("d", 5000.0, 5000.0, 10.0, 10.0));
    let enfant = s.active_board().unwrap().folders[0].child_board_id.clone();
    // Sans le tableau du dossier actif : l'onglet reste où il est.
    s.remove_folders(&b, &["d"]);
    assert!(tableau(&s, &b).annotations.iter().any(|a| a.id() == "f"));
    assert_eq!(s.project.active_board_id, b);
    // Avec lui actif : retour au parent.
    s.create_folder(&b, dossier("e", 5000.0, 5000.0, 10.0, 10.0));
    let enfant2 = s.active_board().unwrap().folders[0].child_board_id.clone();
    assert_ne!(enfant, enfant2);
    s.project.active_board_id = enfant2;
    s.remove_folders(&b, &["e"]);
    assert_eq!(s.project.active_board_id, b);
}

#[test]
fn test_un_miroir_de_dossier_se_rend() {
    let mut s = Store::new("singe");
    let b = s.project.active_board_id.clone();
    s.create_folder(&b, dossier("d", 5000.0, 5000.0, 10.0, 10.0));
    #[allow(deprecated)]
    let m = s.mirror_folder(&b, "d", 1.0, 2.0);
    let m = m.expect("un miroir");
    let f = tableau(&s, &b)
        .folders
        .into_iter()
        .find(|f| f.id == m)
        .unwrap();
    assert_eq!((f.x, f.y, f.mirror_of.as_deref()), (1.0, 2.0, Some("d")));
}

#[test]
fn test_renommer_pour_un_agent_dit_ce_qu_il_a_renomme() {
    let mut s = Store::new("singe");
    let b = s.project.active_board_id.clone();
    s.create_folder(&b, dossier("d", 5000.0, 5000.0, 10.0, 10.0));
    let enfant = s.active_board().unwrap().folders[0].child_board_id.clone();
    let libre = s.add_board("Libre");
    assert_eq!(s.renommer_pour_un_agent(&b, "d", "  Neuf "), Ok("dossier"));
    assert_eq!(s.active_board().unwrap().folders[0].name, "Neuf");
    assert_eq!(tableau(&s, &enfant).name, "Neuf");
    assert_eq!(
        s.renommer_pour_un_agent(&b, &enfant, "Encore"),
        Ok("dossier")
    );
    assert_eq!(s.active_board().unwrap().folders[0].name, "Encore");
    assert_eq!(s.renommer_pour_un_agent(&b, &libre, "Autre"), Ok("tableau"));
    assert_eq!(tableau(&s, &libre).name, "Autre");
    // Le même nom : rien n'est fait, aucun geste.
    let v = s.version;
    assert_eq!(s.renommer_pour_un_agent(&b, &libre, "Autre"), Ok("tableau"));
    assert_eq!(s.version, v);
    assert_eq!(
        s.renommer_pour_un_agent(&b, "  ", "x"),
        Err(Refus::NoeudInconnu("  ".into()))
    );
    assert_eq!(
        s.renommer_pour_un_agent(&b, "rien", "x"),
        Err(Refus::NoeudInconnu("rien".into()))
    );
    assert_eq!(
        s.renommer_pour_un_agent(&b, "d", "   "),
        Err(Refus::NomVide)
    );
}
