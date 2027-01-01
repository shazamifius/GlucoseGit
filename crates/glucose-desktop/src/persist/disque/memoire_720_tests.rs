//! **Un document rouvert ne se lit qu'une fois** (fiche 720) : ce que Glucose tient déjà vivant ne se relit pas dans son fichier.

use super::tests::{application, dossier, noter};
use crate::app::GlucoseApp;
use glucose_core::types::AssetStore;
use std::time::{Duration, Instant};

/// Un texte qui porte ce domaine, dans le document d'ici.
fn porter(app: &mut GlucoseApp, domaine: &str) {
    noter(app, "t", "Un texte.");
    let b = app.store.project.active_board_id.clone();
    let allure = ("#123456".to_string(), "DOM".to_string());
    let id = app
        .store
        .creer_un_domaine(domaine, allure, 1)
        .expect("créé");
    (app.store.try_assign_domain_to_node(&b, "t", &id, 1.0)).expect("porté");
}

/// Au lancement, le recensement démarre une fois le travail retrouvé : il lisait en entier le document qu'on venait de rouvrir. Son
/// voisin, lui, se lit.
#[test]
fn memoire_720_le_document_rouvert_ne_se_relit_pas() {
    let d = dossier("memoire-720");
    let mut voisin = application(&d);
    porter(&mut voisin, "Voisin");
    let mut app = application(&d);
    let documents = d.join("documents");
    std::fs::create_dir_all(&documents).expect("le dossier");
    let octets = glucose_core::persist::encode(&voisin.store.project, &AssetStore::default(), 0);
    std::fs::write(documents.join("voisin.glucose"), octets).expect("écrit");
    app.save_to(documents.join("ici.glucose"));
    porter(&mut app, "Ici");
    assert!(app.fermer_le_document());
    let mut app = super::tests::rouvrir(&d, &documents.join("ici.glucose"));
    app.disque.documents.clone_from(&documents);

    app.demarrer_le_recensement(std::sync::Arc::new(|| {}));
    let debut = Instant::now();
    while app.disque.recenseur.en_cours {
        assert!(debut.elapsed() < Duration::from_secs(20), "jamais fini");
        app.disque.recenseur.relever();
        std::thread::sleep(Duration::from_millis(2));
    }
    let lus: Vec<_> = (app.disque.recenseur.etat.vue(None).into_iter())
        .map(|c| c.definition.name)
        .collect();
    assert_eq!(lus, ["Voisin"]);
}
