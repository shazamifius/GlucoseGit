//! Arrêter un export (fiche 208) : le fil qui s'arrête quand personne n'attend plus, et la
//! question qu'on obtient en redemandant.

use super::super::{lancer_le_travail, EnCours, Nouvelle};
use crate::app::GlucoseApp;
use crate::ui::question::{Reponse, Suite};
use std::io::ErrorKind;
use std::sync::mpsc;
use std::time::Duration;

/// **Le fil s'arrête quand l'export est lâché** : un travail qui ne finirait jamais seul rend
/// `Interrupted` dès que son récepteur tombe — à sa nouvelle suivante, sans drapeau.
#[test]
fn arreter_208_le_fil_s_arrete_quand_personne_n_attend() {
    let (sortie, fin) = mpsc::channel();
    let recu = lancer_le_travail(None, move |rangees| {
        for n in 1.. {
            if let Err(e) = rangees(n) {
                let _ = sortie.send(e.kind());
                return Err(e);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(0)
    });
    let premiere = recu.recv_timeout(Duration::from_secs(10));
    assert!(matches!(premiere, Ok(Nouvelle::Rangees(1))), "il avance");
    drop(recu);
    let arret = fin.recv_timeout(Duration::from_secs(10));
    assert_eq!(arret, Ok(ErrorKind::Interrupted), "il s'arrête seul");
}

/// **Redemander pendant un export, c'est demander s'il faut l'arrêter** : son nom et son
/// avancée dits, « Continuer » en évidence ; « Continuer » le laisse, « Arrêter l'export » le
/// lâche — son fil n'a plus personne à qui parler.
#[test]
fn arreter_208_redemander_propose_d_arreter() {
    let mut app = GlucoseApp::new();
    let (envoi, recu) = mpsc::channel();
    let chemin = std::path::PathBuf::from("tableau.png");
    let en_cours = EnCours::new(recu, chemin, (200, "200 × 200 pixels".into()));
    app.attentes.export = Some(en_cours);
    envoi.send(Nouvelle::Rangees(84)).expect("écouté");
    app.suivre_l_export();

    let demander = |app: &mut GlucoseApp, redemander: &dyn Fn(&mut GlucoseApp)| {
        redemander(app);
        let (question, suite) = app.ui.question.clone().expect("l'arrêt se demande");
        assert_eq!(suite, Suite::ArreterLExport);
        assert!(
            question.texte.contains("« tableau.png », 42 %"),
            "{}",
            question.texte
        );
        assert_eq!(
            question.choix[question.focus].0, "Continuer",
            "Entrée continue"
        );
    };
    demander(&mut app, &|app| app.export_board());
    app.repondre_a_la_question(Some(Reponse::Annuler));
    assert!(app.attentes.export.is_some(), "Continuer le laisse");
    assert!(envoi.send(Nouvelle::Rangees(90)).is_ok());
    // « Exporter en planches… » demande la même chose.
    let board = app.store.project.active_board_id.clone();
    let grille = glucose_core::store::storyboard::Grille::default();
    app.store.poser_le_storyboard(&board, grille, (0.0, 0.0));
    demander(&mut app, &|app| app.exporter_les_planches());
    app.repondre_a_la_question(Some(Reponse::Annuler));

    demander(&mut app, &|app| app.export_board());
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert!(app.attentes.export.is_none(), "arrêté");
    assert!(
        envoi.send(Nouvelle::Rangees(100)).is_err(),
        "son fil n'a plus personne"
    );
}

/// **Le dessin s'arrête à la bande où l'avancée refuse** : `rendre_en_png` ne dessine pas une
/// rangée de plus, et rend l'erreur — que l'écriture atomique change en « rien d'écrit ».
#[test]
fn arreter_208_le_dessin_s_arrete_a_la_bande_refusee() {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    let carte = glucose_core::types::Annotation::text("t", 0.0, 0.0, "Une carte à exporter");
    app.store.add_annotation(&board, carte);
    let scene = super::super::preparer(&app.store).expect("un tableau");
    let mut moteur = super::super::moteur(app.peintre_de_l_export());
    let mut demandes = 0;
    let mut refuser_la_troisieme = |_| {
        demandes += 1;
        match demandes {
            3 => Err(std::io::Error::from(ErrorKind::Interrupted)),
            _ => Ok(()),
        }
    };
    let taille = (scene.vue, scene.largeur, scene.hauteur);
    let fin = super::super::rendre_en_png(
        &mut moteur,
        &scene.store,
        taille,
        1,
        std::io::sink(),
        &mut refuser_la_troisieme,
    );
    assert_eq!(fin.map_err(|e| e.kind()), Err(ErrorKind::Interrupted));
    assert_eq!(demandes, 3, "pas une bande de plus");
}
