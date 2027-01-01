//! 🐞 540 — **les deux promesses** : ce que cet appareil a déjà ouvert ne se refuse jamais ; ce qu'on refuse reste intact sur le
//! disque, et une phrase dit pourquoi et quoi faire.

use crate::app::GlucoseApp;
use crate::memoire::Memoire;
use crate::persist::disque::tests::{application, dossier, image_suivante, noter};
use crate::recensement::{connus, FICHIER};
use std::path::{Path, PathBuf};

/// Un appareil où il ne reste presque rien.
fn a_l_etroit() -> Option<Memoire> {
    Some(Memoire {
        totale: 1 << 30,
        disponible: 1000,
    })
}

/// Une application de ce dossier, sur cet appareil.
fn ici(d: &Path) -> GlucoseApp {
    let mut app = application(d);
    app.disque.machine = a_l_etroit;
    app
}

/// Un document écrit par une application, refermée.
fn un_document(d: &Path) -> PathBuf {
    let chemin = d.join("carnet.glucose");
    let mut app = application(d);
    for i in 0..10 {
        noter(&mut app, &format!("c{i}"), "une idée");
    }
    app.save_to(chemin.clone());
    image_suivante(&mut app);
    assert!(crate::persist::close::tests::fermer(&mut app));
    chemin
}

/// Ce document, dans la liste de ce Glucose.
fn deja_ouvert(d: &Path, chemin: &Path) {
    let liste = connus::ecrire(&[connus::Connu::numerote(chemin)]);
    std::fs::write(d.join(FICHIER), liste).expect("la liste");
}

/// Le document d'épreuve est-il ouvert, jusqu'à son dernier nœud ?
fn ouvert(app: &GlucoseApp) -> bool {
    let b = &app.store.project.active_board_id;
    app.store.project.annotation(b, "c9").is_some()
}

#[test]
fn place_540_un_inconnu_trop_grand_reste_intact_et_la_phrase_le_dit() {
    let (d, chez_lui) = (dossier("place-inconnu"), dossier("place-ailleurs"));
    let chemin = un_document(&chez_lui);
    let octets = std::fs::read(&chemin).expect("le fichier");
    let mut app = ici(&d);
    noter(&mut app, "a", "ce que je faisais");
    image_suivante(&mut app);
    let avant = app.store.project.clone();
    let (dit, _) = app.ouvrir_et_dire(chemin.clone());
    assert!(dit.contains("plus de mémoire que cet appareil"), "{dit}");
    assert!(dit.contains("intact") && dit.contains("rouvre-le"), "{dit}");
    assert_eq!(app.store.project, avant, "celui d'avant reste ouvert");
    assert_eq!(std::fs::read(&chemin).expect("le fichier"), octets);

    app.disque.machine = || None;
    app.open_from(chemin);
    assert!(ouvert(&app), "une machine qui ne dit rien ne refuse rien");
}

/// Au lancement, le document se rouvre avant que le recensement ait démarré : la liste se lit quand même.
#[test]
fn place_540_celui_qu_on_avait_ouvert_se_rouvre_au_lancement() {
    let d = dossier("place-connu");
    let chemin = un_document(&d);
    deja_ouvert(&d, &chemin);
    let mut app = ici(&d);
    app.retrouver_le_travail(None);
    assert_eq!(app.project_path.as_deref(), Some(chemin.as_path()));
    assert!(ouvert(&app));
}

/// Renommé hors de Glucose, c'est le même document : son numéro le dit.
#[cfg(unix)]
#[test]
fn place_540_renomme_il_reste_connu() {
    let d = dossier("place-renomme");
    let chemin = un_document(&d);
    deja_ouvert(&d, &chemin);
    let ailleurs = d.join("autre nom.glucose");
    std::fs::rename(&chemin, &ailleurs).expect("renommé");
    let mut app = ici(&d);
    app.open_from(ailleurs.clone());
    assert_eq!(app.project_path.as_deref(), Some(ailleurs.as_path()));
}

/// Un brouillon est né ici.
#[test]
fn place_540_un_brouillon_se_rouvre_toujours() {
    let d = dossier("place-brouillon");
    let mut app = application(&d);
    for i in 0..10 {
        noter(&mut app, &format!("c{i}"), "une idée");
    }
    image_suivante(&mut app);
    drop(app);
    let mut relance = ici(&d);
    relance.retrouver_le_travail(None);
    assert!(ouvert(&relance));
}

/// Une liste qui ne se lit pas ne permet pas de dire non.
#[test]
fn place_540_une_liste_illisible_ne_refuse_rien() {
    let d = dossier("place-liste");
    let chemin = un_document(&d);
    std::fs::create_dir_all(d.join(FICHIER)).expect("un dossier à sa place");
    let mut app = ici(&d);
    app.open_from(chemin.clone());
    assert_eq!(app.project_path.as_deref(), Some(chemin.as_path()));
}
