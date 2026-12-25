//! **La largeur du rideau va avec la vue** : le fichier la garde, dès que la main lâche le bord ; `Ctrl+Z` ne la connaît pas.

use super::{en_focus_sur_m, ECRAN};
use crate::app::GlucoseApp;
use std::path::{Path, PathBuf};

fn tirer(app: &mut GlucoseApp, part: f32) {
    app.suivre_le_focus(ECRAN);
    app.ui.bande_tenue = true;
    let (largeur, _) = app.taille_de_la_fenetre();
    app.suivre_la_bande(largeur * (1.0 - part));
    assert!(app.relacher_la_bande());
}

fn dite_par(chemin: &Path) -> Option<f64> {
    let lu = std::fs::read(chemin).expect("le fichier");
    let o = glucose_core::persist::histoire::ouvrir(&mut std::io::Cursor::new(lu)).expect("lu");
    o.largeurs.get("M").copied()
}

/// Un document enregistré, un rideau dans « M ».
fn enregistre(nom: &str) -> (GlucoseApp, PathBuf, PathBuf) {
    let d = std::env::temp_dir().join(format!("{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("le dossier");
    let (mut app, _) = en_focus_sur_m();
    app.disque.brouillons = d.join("brouillons");
    app.creer_un_rideau();
    app.revenir_a_la_membrane();
    let chemin = d.join("a.glucose");
    app.save_to(chemin.clone());
    (app, d, chemin)
}

/// **Lâchée, la largeur est dans le fichier**, sans attendre qu'on le ferme ; rouvert, il la rend. `Ctrl+Z` défait le geste
/// d'avant. Lâchée au même endroit, elle n'allonge pas le fichier.
#[test]
fn rideau_largeur_suit_le_fichier() {
    let (mut app, d, chemin) = enregistre("rideau-largeur");
    tirer(&mut app, 0.3);
    app.disque
        .ecriture
        .as_mut()
        .expect("écrit")
        .synchroniser()
        .unwrap();
    let dite = dite_par(&chemin).expect("dans le fichier");
    assert!((dite - 0.3).abs() < 1e-3, "{dite}");
    let poids = std::fs::metadata(&chemin).unwrap().len();
    tirer(&mut app, 0.3);
    // L'application passe derrière une autre, sur un téléphone : la vue se garde, rien n'a changé.
    app.garder_la_vue();
    app.disque
        .ecriture
        .as_mut()
        .expect("écrit")
        .synchroniser()
        .unwrap();
    assert_eq!(std::fs::metadata(&chemin).unwrap().len(), poids);
    app.annuler();
    assert!(app.store.rideaux_de("M").is_empty(), "le rideau se défait");
    app.retablir();
    assert_eq!(app.store.part_des_rideaux("M"), dite);
    assert!(app.fermer_le_document());
    let mut autre = GlucoseApp::new();
    autre.disque.brouillons = d.join("brouillons");
    autre.open_from(chemin.clone());
    assert_eq!(autre.store.part_des_rideaux("M"), dite, "rouvert");
    // Rouvert et refermé sans y toucher : le fichier la dit toujours.
    assert!(autre.fermer_le_document());
    assert_eq!(dite_par(&chemin), Some(dite));
    let _ = std::fs::remove_dir_all(&d);
}

/// **Un fichier qui naît la reçoit** : ouvert d'un document qu'on ne peut pas écrire, le brouillon garde la largeur que ce
/// document disait.
#[test]
fn rideau_largeur_suit_dans_un_fichier_neuf() {
    let (mut app, d, _) = enregistre("rideau-largeur-neuf");
    tirer(&mut app, 0.3);
    assert!(app.fermer_le_document());
    let neuf = d.join("neuf.glucose");
    app.naitre(neuf.clone(), false, 1).expect("il naît");
    app.disque
        .ecriture
        .as_mut()
        .expect("écrit")
        .synchroniser()
        .unwrap();
    assert_eq!(dite_par(&neuf), Some(app.store.part_des_rideaux("M")));
    let _ = std::fs::remove_dir_all(&d);
}

/// **La Time Machine montre le passé à la largeur d'aujourd'hui**, comme elle le montre à la caméra d'aujourd'hui.
#[test]
fn rideau_largeur_vaut_dans_le_passe() {
    let (mut app, d, _) = enregistre("rideau-largeur-passe");
    tirer(&mut app, 0.3);
    let b = app.store.project.active_board_id.clone();
    let note = glucose_core::types::Annotation::text("t", 2000.0, 0.0, "après");
    app.store.add_annotation(&b, note);
    app.consigner();
    app.basculer_la_machine();
    app.agir_dans_le_temps(crate::dock::temps::TempsIntent::Voir(0));
    assert!(app.disque.voyage.is_some(), "on regarde le passé");
    app.suivre_la_camera_du_passe();
    let ici = app.store.part_des_rideaux("M");
    assert_eq!(app.vu().part_des_rideaux("M"), ici);
    app.revenir_au_present();
    let _ = std::fs::remove_dir_all(&d);
}
