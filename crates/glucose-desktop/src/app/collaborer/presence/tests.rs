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

/// Les certificats de cet ordinateur acceptés, le canevas partagé se relie sans attendre sa pause (fiche 530 § 5).
#[cfg(target_os = "linux")]
#[test]
fn mandataire_530_le_canevas_partage_se_reessaie_apres_son_accord() {
    use crate::plateforme::certificats::tests::Poste;
    use crate::ui::question::Reponse;
    let poste = Poste::qui_propose();
    let mut app = GlucoseApp::new();
    app.lancement.reglages = poste.reglages().to_path_buf();
    dedans(&mut app);
    let presse = |app: &GlucoseApp| {
        let cp = app.lancement.agents.partage.as_ref();
        cp.expect("partagé").lien.presse()
    };
    app.repondre_aux_certificats(Reponse::Annuler);
    assert!(!presse(&app), "sans accord");
    app.repondre_aux_certificats(Reponse::Oui);
    assert!(presse(&app));
}

#[test]
fn rien_ne_part_sans_curseur_connu() {
    let mut app = GlucoseApp::new();
    dedans(&mut app);
    app.curseur.vu = false;
    assert_eq!(app.curseur_a_partir(), None);
}
