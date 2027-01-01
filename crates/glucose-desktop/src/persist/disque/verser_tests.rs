//! 🐞 407 — **Ce qu'un retour verse entre dans le document tout entier** : ses photos, qui a écrit quoi, et ce que la réglette compte.

use crate::app::GlucoseApp;
use crate::interactions::text_edit::keys::Command;
use crate::persist::disque::coller_tests::poser_l_image;
use crate::persist::disque::tests::{application, dossier, ids, noter, rouvrir};
use crate::persist::now_millis;
use glucose_core::store::journal::Main;

/// Les gestes que Bob a faits pendant l'absence, joués sur une copie, versés, puis pris par l'écran d'un bloc.
fn revenir_avec(app: &mut GlucoseApp, gestes: fn(&mut GlucoseApp)) {
    let plume = app.disque.ecriture.as_mut().expect("un fichier").plume();
    let copie = app.store.copie_pour_un_retour();
    let d_ici = std::mem::replace(&mut app.store, copie);
    gestes(app);
    let mut copie = std::mem::replace(&mut app.store, d_ici);
    let mut ecrits = copie.ecrits_a_consigner();
    for e in &mut ecrits {
        e.main = de_bob();
    }
    let v = plume.verser(ecrits, &mut copie, now_millis());
    drop(app.store.prendre_le_retour(copie));
    app.ecrire_ce_qui_est_verse(v);
}

fn de_bob() -> Main {
    Main::Participant {
        marque: "b0b".into(),
        nom: "Bob".into(),
    }
}

#[test]
fn retour_407_ce_qui_se_verse_entre_tout_entier() {
    let d = dossier("retour-407-verse");
    let mut app = application(&d);
    noter(&mut app, "tape", "une ligne");
    app.save_to(d.join("partage.glucose"));
    app.consigner();
    let photo = d.join("photo.png");
    image::RgbImage::from_pixel(8, 6, image::Rgb([4, 1, 2]))
        .save(&photo)
        .unwrap();
    let cle = app.disque.objets.poser_un_fichier(&photo.to_string_lossy());
    let ecart = |app: &GlucoseApp| {
        let ecrits = app.disque.ecriture.as_ref().unwrap().gestes_ecrits();
        app.dock_manager.temps.gestes.len() as isize - ecrits as isize
    };
    let attendu = ecart(&app);
    // Une saisie encore retenue : c'est le départ du retour qui l'écrit, et personne ne l'a comptée.
    app.start_text_edit("tape".into(), "une ligne".into());
    app.apply_text_command(Command::Insert(" et la suite".into()), false);
    app.consigner();
    CLE.set(cle.clone());
    revenir_avec(&mut app, |app| {
        noter(app, "de-bob", "les mots de Bob");
        poser_l_image(app, &CLE.take());
    });
    assert_eq!(app.saved_version, app.store.version, "il est enregistré");
    let ecriture = app.disque.ecriture.as_ref().unwrap();
    assert!(ecriture.synchroniser().is_ok());
    assert!(
        app.disque.objets.est_scellee(&cle),
        "sa photo est au document"
    );
    let tableau = app.store.project.active_board_id.clone();
    let provenances = app.store.journal.provenances.get(&tableau);
    let qui = provenances.and_then(|p| p.get("de-bob"));
    let qui = qui.map(|p| p.par.clone()).unwrap_or_default();
    assert!(
        qui.iter().any(|q| q.contains("Bob")),
        "qui a écrit quoi : {qui:?}"
    );
    app.consigner();
    assert_eq!(
        ecart(&app),
        attendu,
        "la réglette compte chaque geste une fois"
    );
    drop(app);
    let relu = ids(&rouvrir(&d, &d.join("partage.glucose")));
    assert!(relu.iter().any(|i| i == "de-bob"), "au disque : {relu:?}");
}

thread_local! {
    static CLE: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}
