//! Ce qu'un lot refuse d'ouvrir.

use super::*;

/// **🐞 306 — un tube, un périphérique déposés ne s'ouvrent pas** : les lire ne finirait jamais. Ils se comptent parmi ce
/// qui n'a pas pu être lu, un raccourci comme le reste, et ce qui les accompagne se pose.
#[cfg(unix)]
#[test]
fn bug_306_un_tube_depose_ne_fige_rien() {
    let bac = std::env::temp_dir().join(format!("glucose-306-{}", std::process::id()));
    std::fs::create_dir_all(&bac).expect("un dossier");
    let tubes = [bac.join("page.url"), bac.join("photo.png")];
    let fait = std::process::Command::new("mkfifo").args(&tubes).status();
    assert!(fait.is_ok_and(|s| s.success()), "deux tubes nommés");
    let texte = bac.join("page2.url");
    std::fs::write(&texte, "[InternetShortcut]\nURL=https://exemple.fr/\n").expect("écrit");
    let gros = bac.join("gros.url");
    let mut contenu = b"[InternetShortcut]\nURL=https://trop-gros.fr/\n".to_vec();
    contenu.resize(2 << 20, b' ');
    std::fs::write(&gros, contenu).expect("écrit");
    let lache = vec![
        tubes[0].clone(),
        tubes[1].clone(),
        "/dev/zero".into(),
        texte,
        gros.clone(),
        bac.clone(),
        bac.join("parti.txt"),
    ];
    let (dire, dit) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let lot = Lot::de(&lache, Vec::new(), &[]).avec_des_illisibles(2);
        let _ = dire.send((lot.fichiers, lot.liens, lot.illisibles));
    });
    let (fichiers, liens, illisibles) =
        (dit.recv_timeout(std::time::Duration::from_secs(5))).expect("personne n'a attendu");
    assert_eq!(fichiers, [gros, bac.clone(), bac.join("parti.txt")]);
    assert_eq!(liens, ["https://exemple.fr/"]);
    assert_eq!(
        illisibles, 5,
        "les trois sans fin, et les deux déjà comptés"
    );
    let _ = std::fs::remove_dir_all(&bac);
}
