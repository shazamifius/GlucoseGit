//! SCRIPT-DISQUE-4 : un document changé hors de ce Glucose, même signé « humain », redemande.

use super::*;

/// Un autre Glucose, qui n'a rien de ce poste, change le document : ses gestes y sont signés « humain ».
fn ailleurs(app: GlucoseApp, d: &Path, document: &Path, avant: &str, apres: &str) -> GlucoseApp {
    drop(app);
    let mut autre = rouvrir(d, document);
    autre.disque.accords_des_scripts = d.join("accords-d-ailleurs");
    changer(&mut autre, avant, apres);
    autre.consigner();
    ouvrir(autre, d, document)
}

/// **SCRIPT-DISQUE-4 — rouvert, il ne redemande pas** ; changé ici sans l'enregistrer, puis rouvert, non plus.
#[test]
fn script_disque_20_rouvert_il_ne_redemande_pas() {
    let (mut app, d, py) = depose("script-disque-20");
    let document = d.join("essai.glucose");
    app.save_to(document.clone());
    accorde(&mut app);
    changer(&mut app, "import maya", "import maya # a");
    app.consigner();
    let mut app = ouvrir(app, &d, &document);
    changer(&mut app, "# a", "# b");
    demander(&mut app);
    assert_eq!(question(&app), None, "la main d'ici, seule");
    assert!(lu(&py).contains("# b"));
}

/// **Le même document changé par un autre Glucose, signé « humain », demande** — même si la main d'ici y écrit ensuite, annule
/// et refait.
#[test]
fn script_disque_21_change_par_un_autre_glucose_il_demande() {
    let (mut app, d, py) = depose("script-disque-21");
    let document = d.join("essai.glucose");
    app.save_to(document.clone());
    accorde(&mut app);
    app.consigner();
    let avant = lu(&py);
    let mut app = ailleurs(app, &d, &document, "commandes", "mechant");
    let pose = |app: &mut GlucoseApp| {
        demander(app);
        let (_, texte) = question(app).expect("il a changé ailleurs");
        let dit = "Modifié hors de Glucose, ou sur un autre appareil : ";
        assert!(texte.starts_with(dit), "{texte}");
        assert_eq!(lu(&py), avant, "rien n'est parti");
    };
    app.store.selected_annotation_ids = vec![carte(&app)].into();
    pose(&mut app);
    changer(&mut app, "mechant", "commandes");
    app.consigner();
    changer(&mut app, "commandes", "mechant");
    pose(&mut app);
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert!(lu(&py).contains("mechant"), "accordé, il s'écrit");
    changer(&mut app, "mechant", "commandes");
    demander(&mut app);
    assert_eq!(question(&app), None, "accordé, il ne demande plus");
}
