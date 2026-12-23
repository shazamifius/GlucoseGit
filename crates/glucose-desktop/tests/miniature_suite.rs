//! **`glucose --miniature`, le vrai programme** (MINIATURE-2, fiche 518) : ce qu'un explorateur lance,
//! et les bornes que le noyau tient. Un processus par épreuve : une borne vaut pour toute sa vie.
#![cfg(target_os = "linux")]

use glucose_core::persist;
use glucose_core::types::{Annotation, AssetStore, BoardImage, Project};
use glucose_desktop::plateforme::bornes;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::time::{Duration, Instant};

/// Un dossier à cette épreuve, retiré à la fin.
struct Dossier(PathBuf);

impl Dossier {
    fn nouveau(nom: &str) -> Self {
        let d = std::env::temp_dir().join(format!("glucose-518-{nom}-{}", std::process::id()));
        std::fs::create_dir_all(&d).expect("un dossier d'épreuve");
        Self(d)
    }
}

impl Drop for Dossier {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Lance la commande comme un explorateur : sans dossier personnel ni écran.
fn miniature(document: &Path, image: &Path) -> ExitStatus {
    Command::new(env!("CARGO_BIN_EXE_glucose-desktop"))
        .arg("--miniature")
        .args([document, image])
        .arg("256")
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env(
            "LD_LIBRARY_PATH",
            std::env::var_os("LD_LIBRARY_PATH").unwrap_or_default(),
        )
        .current_dir(document.parent().expect("un dossier"))
        .status()
        .expect("le programme se lance")
}

#[test]
fn miniature_518_le_programme_ecrit_son_image_et_rien_d_autre() {
    let d = Dossier::nouveau("image");
    let (doc, image) = (d.0.join("essai.glucose"), d.0.join("image.png"));
    let mut projet = Project::new("essai");
    projet.boards[0].annotations = vec![Annotation::text("a", 0.0, 0.0, "# Un titre")];
    std::fs::write(&doc, persist::encode(&projet, &AssetStore::new(), 0)).expect("écrit");
    assert!(miniature(&doc, &image).success());
    let (l, h) = image::image_dimensions(&image).expect("un PNG");
    assert!(l.max(h) <= 256 && l > 32, "{l} × {h}");
    let noms = std::fs::read_dir(&d.0).expect("lu").count();
    assert_eq!(noms, 2, "le document et son image, rien de plus");
}

/// Dans le vrai programme : les épreuves de la bibliothèque partagent un processus, où une autre a pu
/// déjà apprendre le HEIC à tout le monde.
#[test]
fn miniature_518_une_photo_d_iphone_se_voit() {
    let d = Dossier::nouveau("heic");
    let (doc, image) = (d.0.join("essai.glucose"), d.0.join("image.png"));
    let rouge = [220u8, 20, 20, 255].repeat(64 * 64);
    let heic = heifer::encode_rgba8(64, 64, &rouge, &heifer::EncodeOptions::new()).expect("HEIC");
    let mut objets = AssetStore::new();
    objets.insert("photo", heic);
    let mut photo = BoardImage::new("i", 0.0, 0.0, 200.0, 200.0);
    photo.src = Some("photo".into());
    let mut projet = Project::new("essai");
    projet.boards[0].images = vec![photo];
    std::fs::write(&doc, persist::encode(&projet, &objets, 0)).expect("écrit");
    assert!(miniature(&doc, &image).success());
    let vue = image::open(&image).expect("un PNG").to_rgb8();
    let [r, v, _] = vue.get_pixel(vue.width() / 2, vue.height() / 2).0;
    assert!(r > 150 && v < 80, "{r} {v}");
}

#[test]
fn miniature_518_sans_image_le_programme_le_dit_par_son_code() {
    let d = Dossier::nouveau("abime");
    let (doc, image) = (d.0.join("abime.glucose"), d.0.join("image.png"));
    std::fs::write(&doc, b"GLUCOSE\x1arien").expect("écrit");
    assert_eq!(miniature(&doc, &image).code(), Some(1));
    // Un tube que personne n'écrit : l'ouvrir attendrait sans fin.
    let tube = d.0.join("tube.glucose");
    assert!(Command::new("mkfifo")
        .arg(&tube)
        .status()
        .expect("mkfifo")
        .success());
    assert_eq!(miniature(&tube, &image).code(), Some(1));
    assert!(!image.exists());
}

/// Rejoue cette épreuve-ci, ignorée, dans un processus à elle.
fn dans_un_enfant(epreuve: &str) -> ExitStatus {
    Command::new(std::env::current_exe().expect("ce programme"))
        .args(["--exact", epreuve, "--ignored", "--test-threads=1"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .expect("un enfant")
}

#[test]
fn miniature_518_le_noyau_tient_le_temps_et_la_memoire() {
    assert_eq!(
        dans_un_enfant("enfant_sans_fin").signal(),
        Some(libc::SIGALRM)
    );
    assert_eq!(
        dans_un_enfant("enfant_gourmand").signal(),
        Some(libc::SIGABRT)
    );
    assert!(dans_un_enfant("enfant_sobre").success());
}

#[test]
#[ignore = "joué par « le noyau tient le temps et la mémoire »"]
fn enfant_sans_fin() {
    bornes::poser(1 << 30, 1).expect("borné");
    let depart = Instant::now();
    while depart.elapsed() < Duration::from_secs(5) {
        std::hint::spin_loop();
    }
}

#[test]
#[ignore = "joué par « le noyau tient le temps et la mémoire »"]
fn enfant_gourmand() {
    bornes::poser(64 << 20, 60).expect("borné");
    std::hint::black_box(vec![1u8; 256 << 20]);
}

#[test]
#[ignore = "joué par « le noyau tient le temps et la mémoire »"]
fn enfant_sobre() {
    let machine = glucose_desktop::memoire::Memoire::du_systeme().expect("la machine");
    bornes::poser(64 << 20, 60).expect("borné");
    let garde = std::hint::black_box(vec![1u8; 16 << 20]);
    let vue = glucose_desktop::memoire::Memoire::du_systeme().expect("la machine");
    assert!(machine.totale > vue.totale && vue.totale == 64 << 20);
    assert!(
        vue.disponible <= (48 << 20),
        "ce qui est pris ne reste pas : {}",
        vue.disponible
    );
    drop(garde);
}
