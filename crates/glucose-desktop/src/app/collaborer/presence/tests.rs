//! 🐞 47 : relié mais immobile reste « là » — son curseur repart toutes les `BATTEMENT`.

use super::super::{lien, CanevasPartage, Entree, BATTEMENT};
use crate::app::GlucoseApp;
use glucose_core::salle::code::Code;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn dedans(app: &mut GlucoseApp) {
    let (fil, _salle, _confies) = lien::a_l_ecoute();
    let qui = crate::app::collaborer::signature::Qui::d_epreuve("b0b", "Bob", 0);
    let objets = Arc::clone(&app.disque.objets);
    let cp = CanevasPartage::neuf(fil, Code::neuf([7; 32]), qui, Entree::Dedans, objets);
    app.lancement.agents.partage = Some(cp);
}

fn parti_il_y_a(app: &mut GlucoseApp, age: Duration) {
    let t = app.store.project.active_board_id.clone();
    let cp = app.lancement.agents.partage.as_mut().expect("partage");
    cp.curseur_parti = Some((Instant::now() - age, t, 1.0, 2.0));
}

#[test]
fn un_curseur_immobile_repart_au_battement_et_pas_avant() {
    let mut app = GlucoseApp::new();
    dedans(&mut app);
    app.curseur.vu = false;
    parti_il_y_a(&mut app, BATTEMENT / 2);
    assert_eq!(app.curseur_a_partir(), None, "trop tôt");
    parti_il_y_a(&mut app, BATTEMENT + Duration::from_secs(1));
    let (_, x, y) = app.curseur_a_partir().expect("le battement part");
    assert_eq!(
        (x, y),
        (1.0, 2.0),
        "la dernière position connue, sans fantôme"
    );
}

#[test]
fn rien_ne_part_sans_curseur_connu() {
    let mut app = GlucoseApp::new();
    dedans(&mut app);
    app.curseur.vu = false;
    assert_eq!(app.curseur_a_partir(), None);
}
