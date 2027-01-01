//! 🐞 578 — **La place revenue, ce qu'on écrit passe entre deux photos refusées** (fiche 733). Un tube nommé tient la première
//! aussi longtemps qu'on veut : le scribe y reste, comme sur une grosse photo.

use super::neuves_562_tests::{e, nomme, png, relu};
use super::tests::noter;
use crate::app::GlucoseApp;
use crate::persist::scribe::abri::chemin_d_une_image;
use crate::persist::scribe::{chemin_de_saisie, essais_au_bout};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn percer(t: &Path) {
    let fait = std::process::Command::new("mkfifo").arg(t).status();
    assert!(fait.unwrap().success());
}

/// Ce qui retient la photo, lâché même quand l'épreuve tombe : le scribe qui la lit ne finirait jamais, et l'épreuve non plus.
struct Retenue(Arc<AtomicBool>);

impl Retenue {
    fn tenir(&self, oui: bool) {
        self.0.store(oui, Ordering::Release);
    }
}

impl Drop for Retenue {
    fn drop(&mut self) {
        self.tenir(false);
    }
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
    let retenue = Retenue(Arc::new(AtomicBool::new(false)));
    let lectures = servir(tube.clone(), Arc::clone(&retenue.0));
    // L'abri ne peut pas la prendre : elle se relira du tube.
    let frappe = chemin_de_saisie(&d.join("brouillons"), &chemin);
    std::fs::create_dir_all(chemin_d_une_image(&frappe, "collee:tube").join("pris")).unwrap();
    e(&app).laisser_la_place(Some(0));
    e(&app).confier_un_fichier("collee:tube", &tube);
    e(&app).confier_un_fichier("collee:photo", &photo);
    assert!(e(&app).synchroniser().is_err(), "le disque refuse");
    // Refusée encore, elle attend plus longtemps : une machine lente a le temps de ce qui suit.
    assert!(e(&app).synchroniser().is_err());
    assert_eq!(e(&app).en_attente(), 2);

    retenue.tenir(true);
    while lectures.try_recv().is_ok() {}
    e(&app).laisser_la_place(None);
    let commence = lectures.recv_timeout(Duration::from_secs(20));
    commence.expect("la place revenue, elle se réessaie seule");
    noter(&mut app, "entre", "écrit pendant qu'elle se réessaie");
    app.consigner();
    retenue.tenir(false);
    assert!(e(&app).synchroniser().is_ok(), "tout y est");
    assert_eq!(e(&app).en_attente(), 0);
    let encore = lectures.try_iter().count();
    assert_eq!(encore, 0, "l'abri ne la relit pas avant le document");

    let o = relu(&chemin);
    let ou = |c: &str| o.objets[&o.liens[c]].offset;
    let entre = o.gestes.last().unwrap().tranche.offset;
    assert!(ou("collee:tube") < entre, "elle était commencée");
    assert!(
        entre < ou("collee:photo"),
        "les mots n'attendent pas l'autre"
    );
}

/// Une photo refusée que l'abri n'a pas pu prendre non plus, tant que ce dossier est là. Rend sa place à l'abri.
fn refusee_partout(app: &GlucoseApp, d: &Path, chemin: &Path) -> PathBuf {
    let photo = d.join("photo.png");
    std::fs::write(&photo, png(40)).unwrap();
    let frappe = chemin_de_saisie(&d.join("brouillons"), chemin);
    let abri = chemin_d_une_image(&frappe, "collee:photo");
    std::fs::create_dir_all(abri.join("pris")).unwrap();
    e(app).laisser_la_place(Some(0));
    e(app).confier_un_fichier("collee:photo", &photo);
    assert!(e(app).synchroniser().is_err(), "le disque refuse");
    assert!(abri.is_dir(), "l'abri aussi");
    abri
}

fn attendre(quoi: &str, vrai: impl Fn() -> bool) {
    let fin = Instant::now() + Duration::from_secs(20);
    while !vrai() {
        assert!(Instant::now() < fin, "{quoi}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn refus_578_l_abri_retente_ce_qu_il_avait_refuse() {
    let (app, d, chemin) = nomme("refus-578-abri");
    let abri = refusee_partout(&app, &d, &chemin);
    std::fs::remove_dir_all(&abri).unwrap();
    attendre("le document la refuse encore : elle va à l'abri", || {
        abri.is_file()
    });
    assert_eq!(e(&app).en_attente(), 1, "et elle attend toujours");
}

#[test]
fn refus_578_ce_que_le_disque_refuse_encore_attend_son_heure() {
    let (app, d, chemin) = nomme("refus-578-heure");
    refusee_partout(&app, &d, &chemin);
    let avant = essais_au_bout(&e(&app).chemin);
    let essais = || essais_au_bout(&e(&app).chemin) - avant;
    attendre("l'heure venue, elle se réessaie seule", || essais() > 0);
    std::thread::sleep(Duration::from_millis(500));
    // Deux secondes au moins séparent cet essai du suivant.
    assert!(essais() <= 3, "{} écritures pour un essai", essais());
}
