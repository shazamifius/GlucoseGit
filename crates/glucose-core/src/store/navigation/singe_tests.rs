//! Le singe sur `navigation.rs` (fiche 230 § 4) : la pile de dossiers, les signets, la caméra,
//! le fil d'Ariane, les lentilles et le cache des bornes.

use super::*;
use crate::timeline::ESTOMPE;
use crate::types::{Annotation, BoardImage, CanvasFolder, DomainAssignment, Viewport};

fn dossier(id: &str, x: f64) -> CanvasFolder {
    let mut d = CanvasFolder::new(id, format!("nom-{id}"), "");
    (d.x, d.y, d.width, d.height) = (x, x, 10.0, 10.0);
    d
}

/// Un projet à trois étages : racine › d1 › d2.
fn trois_etages() -> (Store, String, String, String) {
    let mut s = Store::new("Projet");
    let racine = s.project.active_board_id.clone();
    s.create_folder(&racine, dossier("d1", 5000.0));
    let un = s.active_board().unwrap().folders[0].child_board_id.clone();
    s.try_enter_folder("d1").expect("d1");
    s.create_folder(&un, dossier("d2", 5000.0));
    let deux = s.active_board().unwrap().folders[0].child_board_id.clone();
    s.try_enter_folder("d2").expect("d2");
    (s, racine, un, deux)
}

#[test]
fn test_la_pile_de_dossiers_est_bornee_meme_en_boucle() {
    let (mut s, racine, un, _) = trois_etages();
    let pile = build_folder_stack(&s.project.boards, &s.project.active_board_id);
    assert_eq!(pile.len(), 2, "{pile:?}");
    assert_eq!(pile[0].0, racine);
    assert_eq!(pile[1].0, un);
    // Un document abîmé : le dossier d2 mène à la racine, qui porte d1 qui mène à un…
    let deux = s.project.active_board_id.clone();
    let mut boucle = CanvasFolder::new("retour", "retour", racine.clone());
    boucle.child_board_id = racine.clone();
    s.project
        .boards
        .iter_mut()
        .find(|b| b.id == deux)
        .unwrap()
        .folders
        .push(boucle);
    let pile = build_folder_stack(&s.project.boards, &racine);
    assert!(pile.is_empty(), "aucun onglet n'y mène : {pile:?}");
}

#[test]
fn test_les_tableaux_se_lisent_par_leur_identifiant() {
    let (s, racine, un, _) = trois_etages();
    assert_eq!(
        s.board(&racine).map(|b| b.id.as_str()),
        Some(racine.as_str())
    );
    assert_eq!(s.board(&un).map(|b| b.id.as_str()), Some(un.as_str()));
    assert!(s.board("rien").is_none());
    assert_eq!(s.active_board_id(), s.project.active_board_id);
    assert!(!s.active_board_id().is_empty());
}

#[test]
fn test_un_signet_se_retient_par_tableau_et_par_cle() {
    let (mut s, racine, un, _) = trois_etages();
    let version = s.version;
    let vp = Viewport {
        x: 12.0,
        y: -7.0,
        scale: 2.0,
    };
    s.set_bookmark(&racine, "a", vp);
    assert_eq!(s.version, version, "un signet n'est pas un geste");
    assert_eq!(s.bookmark(&racine, "a"), Some(vp));
    assert_eq!(s.bookmark(&racine, "b"), None);
    assert_eq!(s.bookmark(&un, "a"), None, "chaque tableau a les siens");
    assert_eq!(s.bookmark("rien", "a"), None);
    s.set_bookmark("rien", "a", vp);
    let fou = Viewport {
        x: f64::NAN,
        y: 1.0,
        scale: 1.0,
    };
    s.set_bookmark(&un, "a", fou);
    assert_eq!(s.bookmark(&un, "a").map(|v| v.x), Some(0.0), "normalisé");
}

#[test]
fn test_la_camera_se_deplace_du_geste() {
    let mut s = Store::new("Projet");
    s.pan(5.0, 7.0);
    s.pan(5.0, 7.0);
    let v = s.viewport();
    assert_eq!((v.x, v.y), (10.0, 14.0));
    s.pan(-3.0, -4.0);
    let v = s.viewport();
    assert_eq!((v.x, v.y), (7.0, 10.0));
}

#[test]
fn test_entrer_dans_un_dossier_et_en_sortir() {
    let mut s = Store::new("Projet");
    let racine = s.project.active_board_id.clone();
    s.create_folder(&racine, dossier("d1", 5000.0));
    let enfant = s.active_board().unwrap().folders[0].child_board_id.clone();
    assert!(s.try_enter_folder("inconnu").is_err());
    #[allow(deprecated)]
    s.enter_folder("d1");
    assert_eq!(s.project.active_board_id, enfant);
    assert_eq!(s.folder_stack.len(), 1);
    s.exit_folder();
    assert_eq!(s.project.active_board_id, racine);
    assert!(s.folder_stack.is_empty());
}

#[test]
fn test_le_fil_d_ariane_nomme_chaque_etage() {
    let (mut s, racine, un, _) = trois_etages();
    assert_eq!(s.folder_path(), ["Projet", "nom-d1", "nom-d2"]);
    // Un dossier dont le nom a disparu devient « ? » ; l'étage se lit dans le bon tableau.
    s.folder_stack[1] = (un.clone(), "disparu".to_string());
    assert_eq!(s.folder_path(), ["Projet", "nom-d1", "?"]);
    s.folder_stack[0] = (racine, "d2".to_string());
    assert_eq!(s.folder_path()[1], "?", "d2 n'est pas dans la racine");
}

#[test]
fn test_remonter_a_une_profondeur() {
    let (mut s, racine, un, _) = trois_etages();
    assert!(!s.exit_to_depth(2), "déjà là : rien");
    assert!(!s.exit_to_depth(5), "plus profond que soi : rien");
    assert_eq!(s.folder_stack.len(), 2);
    assert!(s.exit_to_depth(1));
    assert_eq!(s.project.active_board_id, un);
    assert_eq!(s.folder_stack.len(), 1);
    assert!(s.exit_to_depth(0));
    assert_eq!(s.project.active_board_id, racine);
    assert!(!s.exit_to_depth(0));
    let (mut s, racine, _, _) = trois_etages();
    s.exit_to_root();
    assert_eq!(s.project.active_board_id, racine);
    assert!(s.folder_stack.is_empty());
}

fn dans_le_domaine(id: &str) -> Vec<DomainAssignment> {
    vec![DomainAssignment {
        domain_id: id.into(),
        weight: 1.0,
    }]
}

#[test]
fn test_les_lentilles_et_la_presence() {
    let mut s = Store::new("Projet");
    let b = s.project.active_board_id.clone();
    s.try_add_domain(crate::types::Domain {
        id: "eau".into(),
        name: "Eau".into(),
        color: "#60a5fa".into(),
        icon: "EAU".into(),
        defini_a: 0,
    })
    .expect("domaine");
    s.add_annotation(&b, Annotation::text("dedans", 0.0, 0.0, "a"));
    s.add_annotation(&b, Annotation::text("dehors", 0.0, 0.0, "b"));
    s.add_image(&b, BoardImage::new("img", 0.0, 0.0, 10.0, 10.0));
    s.project.boards[0].annotations[0]
        .domains_mut()
        .extend(dans_le_domaine("eau"));
    s.set_domaine_regarde(Some("eau".to_string()));
    assert_eq!(s.lentilles().domaine.map(|d| d.id), Some("eau"));
    let board = s.project.boards[0].clone();
    let (dedans, dehors) = (&board.annotations[0], &board.annotations[1]);
    assert_eq!(s.presence(dedans.regard()), 1.0);
    assert_eq!(s.presence(dehors.regard()), ESTOMPE);
    let img = &board.images[0];
    assert_eq!(
        s.presence_d_une_image(img),
        ESTOMPE,
        "une image hors du domaine pâlit"
    );
    // Une relation hors du domaine, dont les bouts sont dedans : elle suit ses bouts.
    let b1 = Some(dedans.regard());
    assert_eq!(s.presence_d_une_relation(dehors.regard(), [b1, b1]), 1.0);
    assert_eq!(
        s.presence_d_une_relation(dehors.regard(), [None, None]),
        1.0
    );
    let b2 = Some(dehors.regard());
    assert_eq!(
        s.presence_d_une_relation(dehors.regard(), [b2, b2]),
        ESTOMPE
    );
    s.set_domaine_regarde(None);
    assert_eq!(s.presence(dehors.regard()), 1.0);
    assert_eq!(s.presence_d_une_image(img), 1.0);
}

#[test]
fn test_les_bornes_ne_se_recalculent_que_si_le_document_bouge() {
    let mut s = Store::new("Projet");
    let b = s.project.active_board_id.clone();
    s.add_image(&b, BoardImage::new("i", 0.0, 0.0, 10.0, 10.0));
    assert_eq!(s.parcours_des_bornes(), 0);
    let premier = s.content_bounds(&b);
    assert!(premier.is_some());
    assert_eq!(s.parcours_des_bornes(), 1);
    assert_eq!(s.content_bounds(&b), premier);
    assert_eq!(
        s.parcours_des_bornes(),
        1,
        "rien n'a bougé : pas de second parcours"
    );
    s.add_image(&b, BoardImage::new("j", 500.0, 0.0, 10.0, 10.0));
    assert_ne!(s.content_bounds(&b), premier);
    assert_eq!(s.parcours_des_bornes(), 2);
}

/// **Deux tableaux interrogés tour à tour** (la scène et la bande des rideaux, à chaque image) ne
/// se chassent pas : chacun garde sa réponse tant que le document ne bouge pas.
#[test]
fn test_les_bornes_de_deux_tableaux_ne_s_ecrasent_pas() {
    let mut s = Store::new("Projet");
    let a = s.project.active_board_id.clone();
    s.add_image(&a, BoardImage::new("i", 0.0, 0.0, 10.0, 10.0));
    let b = s.add_board("Autre");
    s.add_image(&b, BoardImage::new("j", 5.0, 5.0, 10.0, 10.0));
    let (ra, rb) = (s.content_bounds(&a), s.content_bounds(&b));
    let parcours = s.parcours_des_bornes();
    for _ in 0..3 {
        assert_eq!((s.content_bounds(&a), s.content_bounds(&b)), (ra, rb));
    }
    assert_eq!(s.parcours_des_bornes(), parcours, "chacun garde sa réponse");
}
