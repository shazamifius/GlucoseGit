//! 🐞 47 : relié mais immobile reste « là » — son curseur repart toutes les `BATTEMENT`.

use super::super::{lien, CanevasPartage, Entree, BATTEMENT, SILENCE};
use crate::app::GlucoseApp;
use glucose_core::salle::code::Code;
use glucose_core::salle::lettre::{Corps, Lettre};
use glucose_core::store::journal::Main;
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

/// 🐞 572 — **le curseur immobile d'un autre ne redessine rien**, ni celui qui bouge sur un autre tableau ; il bouge ici, il arrive ou il
/// se tait : une image, une seule.
#[test]
fn bug_572_un_curseur_qui_n_a_pas_bouge_ne_redessine_rien() {
    let mut app = GlucoseApp::new();
    dedans(&mut app);
    let ici = app.store.project.active_board_id.clone();
    let dit = |app: &mut GlucoseApp, tableau: &str, x: f64| {
        let corps = Corps::Curseur {
            tableau: tableau.into(),
            x,
            y: 2.0,
        };
        app.un_curseur(Lettre {
            marque: "a1ce".into(),
            appareil: String::new(),
            nom: "Aigle Émeraude".into(),
            couleur: 1,
            main: Main::Humain,
            corps,
        });
        redessine(app)
    };
    fn redessine(app: &mut GlucoseApp) -> bool {
        app.sonde_demandee.take();
        let reste = app.attente_des_autres();
        let partage = app.lancement.agents.partage.as_ref().expect("partage");
        let quelqu_un = !partage.presents().is_empty();
        assert_eq!(reste.is_some(), quelqu_un, "on attend qu'il se taise");
        assert!(reste.is_none_or(|ms| ms <= SILENCE.as_millis() as u64 + 1));
        app.sonde_demandee.take()
    }
    assert!(dit(&mut app, &ici, 1.0), "il arrive");
    assert!(!dit(&mut app, &ici, 1.0), "immobile");
    assert!(dit(&mut app, &ici, 5.0), "il bouge");
    assert!(
        dit(&mut app, "ailleurs", 5.0),
        "il s'en va sur un autre tableau"
    );
    assert!(!dit(&mut app, "ailleurs", 9.0), "il y bouge");
    assert!(dit(&mut app, &ici, 9.0), "il revient");
    let tu = |p: &mut super::Pair| p.vu = Instant::now() - SILENCE;
    let cp = app.lancement.agents.partage.as_mut().expect("partage");
    cp.pairs.values_mut().for_each(tu);
    assert!(redessine(&mut app), "il s'est tu : son curseur s'en va");
    assert!(app.curseurs_des_pairs().is_empty());
    assert!(
        !redessine(&mut app) && app.attente_des_autres().is_none(),
        "puis plus rien"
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
