//! BORNES-3 (fiche 278) : ce qu'une minimisée porte compte par sa boîte, pas par sa place vraie.

use crate::store::Store;
use crate::types::{Annotation, MembraneMode};

const B: &str = "main";

/// Une minimisée de 100 × 100 en (100, 100) ; son texte vit à (1500, 1500), très loin de sa boîte.
fn avec_une_minimisee() -> Store {
    let mut s = Store::new("bornes");
    let mut m = Annotation::membrane("m", 100.0, 100.0, 100.0, 100.0);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Minimized;
    }
    s.add_annotation(B, m);
    let mut t = Annotation::text("t", 1500.0, 1500.0, "loin");
    t.set_membrane_id(Some("m".into()));
    s.add_annotation(B, t);
    s
}

#[test]
fn le_contenu_d_une_minimisee_ne_tire_pas_les_bornes_vers_sa_place_vraie() {
    let s = avec_une_minimisee();
    let bornes = s.content_bounds(B).expect("une membrane");
    assert!(
        bornes.right() < 400.0 && bornes.bottom() < 400.0,
        "les bornes suivent la boîte de la minimisée, pas son contenu à 1 600 : {bornes:?}"
    );
}

#[test]
fn une_membrane_ordinaire_garde_ses_membres_dans_les_bornes() {
    let mut s = avec_une_minimisee();
    if let Some(Annotation::Membrane { mode, .. }) = s
        .active_board_mut()
        .and_then(|b| b.annotations.iter_mut().find(|a| a.id() == "m"))
    {
        *mode = MembraneMode::default();
    }
    s.bump_version();
    let bornes = s.content_bounds(B).expect("du contenu");
    assert!(
        bornes.right() > 1500.0,
        "ouverte, son texte compte : {bornes:?}"
    );
}

/// **🐞 229 — de la membrane où l'on est entré, son contenu compte à sa place vraie**, et son cadre
/// à sa taille vue de l'intérieur ; du dehors, rien n'a changé, et les deux réponses se gardent.
#[test]
fn bug_229_de_l_interieur_une_minimisee_compte_en_grand() {
    let mut s = avec_une_minimisee();
    let dehors = s.content_bounds(B);
    assert_eq!(s.bornes_vues(B), dehors, "sans focus, les mêmes");
    s.focus = Some("m".into());
    let dedans = s.bornes_vues(B).expect("du contenu");
    assert!(dedans.right() > 1500.0, "son texte compte : {dedans:?}");
    let board = s.active_board().expect("un tableau");
    let carte = crate::membrane_reduite::carte_des_reductions(board, Some("m"));
    let boite = board.annotations[0].rect().expect("sa boîte");
    let cadre = crate::membrane_reduite::boite_dessinee(carte.as_ref(), "m", boite);
    assert_eq!(dedans.union(cadre), dedans, "son cadre agrandi y tient");
    let parcours = s.parcours_des_bornes();
    assert_eq!(
        s.content_bounds(B),
        dehors,
        "le document, lui, se borne du dehors"
    );
    assert_eq!(s.bornes_vues(B), Some(dedans));
    assert_eq!(
        s.parcours_des_bornes(),
        parcours,
        "aucune ne chasse l'autre"
    );
}
