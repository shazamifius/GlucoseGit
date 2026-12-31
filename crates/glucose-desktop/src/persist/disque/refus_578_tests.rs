//! 🐞 578 — **La place revenue, ce qu'on écrit passe entre deux photos refusées** (fiche 733). Un tube nommé tient la première
//! aussi longtemps qu'on veut : le scribe y reste, comme sur une grosse photo.

use super::neuves_562_tests::{e, nomme, png, relu};
use super::tests::noter;
use crate::persist::scribe::abri::chemin_d_une_image;
use crate::persist::scribe::chemin_de_saisie;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

fn percer(t: &Path) {
    let fait = std::process::Command::new("mkfifo").arg(t).status();
    assert!(fait.unwrap().success());
}

/// Une photo qui se relit autant de fois qu'on la demande, quand `retenue` le permet ; dit chaque lecture qui commence.
fn servir(t: PathBuf, retenue: Arc<AtomicBool>) -> Receiver<()> {
    percer(&t);
    let (dire, lectures) = channel();
    std::thread::spawn(move || loop {
        let mut tube = std::fs::OpenOptions::new().write(true).open(&t).unwrap();
        let _ = dire.send(());
        while retenue.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(2));
        }
        // Un tube neuf pour la lecture suivante : celle-ci n'en verra pas la fin sinon.
        std::fs::remove_file(&t).unwrap();
        percer(&t);
        tube.write_all(&png(4)).unwrap();
    });
    lectures
}

#[test]
fn refus_578_ce_qu_on_ecrit_passe_entre_deux_photos_refusees() {
    let (mut app, d, chemin) = nomme("refus-578");
    let (tube, photo) = (d.join("tube.png"), d.join("photo.png"));
    std::fs::write(&photo, png(5)).unwrap();
    let retenue = Arc::new(AtomicBool::new(false));
    let lectures = servir(tube.clone(), Arc::clone(&retenue));
    // L'abri ne peut pas la prendre : elle se relira du tube.
    let frappe = chemin_de_saisie(&d.join("brouillons"), &chemin);
    std::fs::create_dir_all(chemin_d_une_image(&frappe, "collee:tube").join("pris")).unwrap();
    e(&app).laisser_la_place(Some(0));
    e(&app).confier_un_fichier("collee:tube", &tube);
    e(&app).confier_un_fichier("collee:photo", &photo);
    assert!(e(&app).synchroniser().is_err(), "le disque refuse");
    assert_eq!(e(&app).en_attente(), 2);

    retenue.store(true, Ordering::Release);
    while lectures.try_recv().is_ok() {}
    e(&app).laisser_la_place(None);
    let commence = lectures.recv_timeout(Duration::from_secs(20));
    commence.expect("la place revenue, elle se réessaie seule");
    noter(&mut app, "entre", "écrit pendant qu'elle se réessaie");
    app.consigner();
    retenue.store(false, Ordering::Release);
    assert!(e(&app).synchroniser().is_ok(), "tout y est");
    assert_eq!(e(&app).en_attente(), 0);

    let o = relu(&chemin);
    let ou = |c: &str| o.objets[&o.liens[c]].offset;
    let entre = o.gestes.last().unwrap().tranche.offset;
    assert!(ou("collee:tube") < entre, "elle était commencée");
    assert!(
        entre < ou("collee:photo"),
        "les mots n'attendent pas l'autre"
    );
}
