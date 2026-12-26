//! 🐞 373 : le geste dit d'où vient la hauteur d'un texte, en direct comme dans l'histoire relue.

use super::passe::Fichier;
use super::*;

/// Une saisie telle que le fichier la garde : le texte et sa hauteur, en un geste.
fn recrire(s: &mut Store, mots: &str, hauteur: f64) {
    let b = s.project.active_board_id.clone();
    let la = boite(s, "t");
    s.begin_live_edit();
    s.ecrire_le_texte(&b, "t", mots);
    s.set_annotation_rect(
        &b,
        "t",
        Rect {
            height: hauteur,
            ..la
        },
    );
    s.end_live_edit();
}

fn tirer(s: &mut Store, hauteur: f64) {
    let b = s.project.active_board_id.clone();
    let la = boite(s, "t");
    s.begin_live_edit();
    s.set_annotation_rect(
        &b,
        "t",
        Rect {
            height: hauteur,
            ..la
        },
    );
    s.end_live_edit();
}

fn plancher(s: &Store) -> Option<f64> {
    s.plancher_du_texte(&s.project.active_board_id, "t")
}

fn seul() -> Store {
    let (mut s, _) = tableau(&[("t", r(0.0, 0.0, 200.0, 50.0))]);
    s.journal.prendre_les_ecrits();
    s
}

#[test]
fn hauteurs_373_ecrire_suit_le_texte_tirer_pose_un_plancher() {
    let mut s = seul();
    assert_eq!(plancher(&s), None, "aucun geste ne le dit");
    recrire(&mut s, "long", 200.0);
    recrire(&mut s, "plus long", 300.0);
    assert_eq!(plancher(&s), Some(50.0));
    tirer(&mut s, 400.0);
    recrire(&mut s, "bien plus long", 500.0);
    assert_eq!(plancher(&s), Some(400.0));
}

/// Défaire et refaire, c'est revenir à ce qu'on savait : ni la main ni la frappe d'après n'en restent.
#[test]
fn hauteurs_373_defaire_rend_le_plancher_d_avant() {
    let mut s = seul();
    recrire(&mut s, "long", 200.0);
    tirer(&mut s, 120.0);
    assert_eq!(plancher(&s), Some(120.0));
    s.undo();
    assert_eq!(plancher(&s), Some(50.0));
    s.redo();
    assert_eq!(plancher(&s), Some(120.0));
    s.undo();
    s.undo();
    assert_eq!(plancher(&s), None);
}

/// Rouvert, il sait la même chose, que le passé se lise tout de suite ou après d'autres gestes du jour.
#[test]
fn hauteurs_373_le_fichier_rouvert_sait_la_meme_chose() {
    let mut s = seul();
    let mut f = Fichier::de(&s);
    recrire(&mut s, "long", 200.0);
    f.ecrire(&mut s);
    let mut rouvert = f.rouvrir(f.gestes);
    let mut tard = f.rouvrir(0);
    for store in [&mut s, &mut rouvert, &mut tard] {
        recrire(store, "plus long", 300.0);
    }
    assert_eq!(plancher(&tard), Some(200.0), "le passé n'est pas encore lu");
    tard.reprendre_les_poussees(f.rouvrir(f.gestes).poussees);
    for store in [&s, &rouvert, &tard] {
        assert_eq!(plancher(store), Some(50.0));
    }
}

/// Écrire toute une journée au même endroit ne fait pas grossir la table.
#[test]
fn hauteurs_373_la_table_ne_grossit_pas_sans_fin() {
    let mut s = seul();
    for tour in 0..UNDO_DEPTH * 3 {
        let hauteur = [120.0, 200.0, 160.0][tour % 3];
        recrire(&mut s, &format!("tour {tour}"), hauteur);
    }
    let table = &s.poussees.tableaux[&s.project.active_board_id];
    assert!(table.hauteurs["t"].len() <= UNDO_DEPTH + 4);
    assert_eq!(plancher(&s), Some(50.0));
}
