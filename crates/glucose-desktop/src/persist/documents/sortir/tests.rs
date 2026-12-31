//! Garder ses documents ailleurs, par la vraie application, sa feuille de partage branchée à la main.

use super::*;
use crate::persist::disque::tests::{dossier, noter};
use crate::ui::question::Suite;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Un téléphone : ses documents rangés, et ce que sa feuille de partage a reçu.
fn telephone(nom: &str) -> (GlucoseApp, PathBuf, Arc<Mutex<Vec<String>>>) {
    let d = dossier(nom);
    let mut app = crate::persist::disque::tests::application(&d);
    app.disque.documents = d.join("documents");
    app.disque.partages = d.join("partages");
    app.ui.documents_ranges = true;
    std::fs::create_dir_all(&app.disque.documents).expect("un dossier");
    let offerts = Arc::new(Mutex::new(Vec::new()));
    let recus = Arc::clone(&offerts);
    partager::installer_le_partageur(Arc::new(move |f: &Path, _: &str| {
        recus.lock().expect("libre").push(f.display().to_string());
    }));
    (app, d, offerts)
}

fn attendre(app: &mut GlucoseApp) {
    while app.disque.sortie.is_some() {
        app.suivre_la_sortie();
        std::thread::yield_now();
    }
}

/// **Tous, d'un geste, depuis les réglages** : chaque document part en copie, celui qu'on a sous les
/// yeux avec son dernier mot ; ceux d'ici ne bougent pas.
#[test]
fn sortir_503_tous_les_documents_partent_ensemble() {
    let (mut app, d, offerts) = telephone("sortir-tous");
    std::fs::write(d.join("documents/Ancien.glucose"), "ancien").expect("écrit");
    let ouvert = d.join("documents/Ouvert.glucose");
    noter(&mut app, "c1", "avant");
    app.save_to(ouvert.clone());
    noter(&mut app, "c2", "le dernier mot");
    app.montrer_les_reglages();
    let Some((q, Suite::Reglages)) = &app.ui.question else {
        panic!("les réglages")
    };
    assert!(q.texte.contains("Android les efface"), "{}", q.texte);
    let bouton = q
        .choix
        .iter()
        .find(|(l, _)| l.starts_with("Garder mes documents"));
    app.repondre_aux_reglages(bouton.expect("le bouton").1);
    attendre(&mut app);
    let offerts = offerts.lock().expect("libre");
    let mut chemins: Vec<&str> = offerts[0].lines().collect();
    chemins.sort_unstable();
    assert_eq!(offerts.len(), 1, "un seul partage");
    let copie = |nom: &str| d.join("partages").join(nom);
    assert_eq!(
        chemins,
        [copie("Ancien.glucose"), copie("Ouvert.glucose")].map(|c| c.display().to_string())
    );
    for nom in ["Ancien.glucose", "Ouvert.glucose"] {
        let ici = std::fs::read(d.join("documents").join(nom)).expect("toujours là");
        assert_eq!(std::fs::read(copie(nom)).expect("copié"), ici);
    }
    let octets = std::fs::read(copie("Ouvert.glucose")).expect("copié");
    let mot = "le dernier mot".as_bytes();
    assert!(
        octets.windows(mot.len()).any(|f| f == mot),
        "le dernier geste y est"
    );
}

/// Un seul, de son menu ; au bureau, sans feuille de partage, le menu n'en parle pas.
#[test]
fn sortir_503_un_document_part_de_son_menu() {
    let (mut app, d, offerts) = telephone("sortir-un");
    let doc = d.join("documents/Un.glucose");
    std::fs::write(&doc, "un").expect("écrit");
    app.gerer_un_document(doc.clone());
    let garder = |app: &GlucoseApp| {
        let (q, _) = app.ui.question.as_ref().expect("la question");
        q.choix
            .iter()
            .find(|(l, _)| l.starts_with("Garder une copie"))
            .map(|(_, r)| *r)
    };
    let reponse = garder(&app).expect("le bouton");
    app.suivre_la_gestion(doc, reponse);
    attendre(&mut app);
    assert_eq!(
        *offerts.lock().expect("libre"),
        [d.join("partages").join("Un.glucose").display().to_string()]
    );

    // Une autre épreuve, un autre fil : aucune feuille n'y est branchée.
    let sans = std::thread::spawn(move || {
        let mut app = GlucoseApp::new();
        app.gerer_un_document(PathBuf::from("Un.glucose"));
        let (q, _) = app.ui.question.as_ref().expect("la question");
        q.choix.iter().any(|(l, _)| l.starts_with("Garder"))
    });
    assert!(!sans.join().expect("le fil"));
}

/// **Une copie manque : rien ne s'offre**, et le document fautif se nomme — neuf sur dix sans un mot
/// ferait croire le dixième à l'abri.
#[test]
fn sortir_503_une_copie_manquante_arrete_tout() {
    let (mut app, d, offerts) = telephone("sortir-manque");
    let la = d.join("documents/La.glucose");
    std::fs::write(&la, "la").expect("écrit");
    app.sortir_les_documents(&[la, d.join("documents/Parti.glucose")]);
    attendre(&mut app);
    assert!(offerts.lock().expect("libre").is_empty());
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(dit.contains("« Parti »"), "{dit}");
}

/// **🐞 497 : deux partages de suite, et le premier part quand même.** Le second se refuse et le dit ; un export, pendant ce
/// temps, ne vide pas le dossier où les copies s'écrivent.
#[test]
fn sortir_497_un_second_partage_n_efface_pas_le_premier() {
    let (mut app, d, offerts) = telephone("sortir-deux");
    let docs = ["Un", "Deux"].map(|n| d.join(format!("documents/{n}.glucose")));
    for doc in &docs {
        std::fs::write(doc, "mots").expect("écrit");
    }
    app.sortir_les_documents(&docs[..1]);
    app.sortir_les_documents(&docs[1..]);
    let dit = format!("{:?}", app.ui.question) + app.ui.toast_message().unwrap_or_default();
    assert!(dit.contains("Des copies se préparent déjà"), "{dit}");
    let copie = d.join("partages").join("Un.glucose");
    while !copie.exists() {
        std::thread::yield_now();
    }
    let export = app.a_partager("export.png");
    assert_eq!(export, d.join("partages/export.png"));
    attendre(&mut app);
    assert_eq!(
        *offerts.lock().expect("libre"),
        [copie.display().to_string()]
    );
    assert_eq!(std::fs::read(&copie).expect("toujours là"), b"mots");
    // Parti, le suivant part à son tour.
    app.sortir_les_documents(&docs[1..]);
    attendre(&mut app);
    assert_eq!(offerts.lock().expect("libre").len(), 2);
}
