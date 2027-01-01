//! Ce que « Garder ses photos dans le document » en dit, sur de vrais fichiers.

use super::*;

/// Une photo effacée du disque depuis la dernière lecture n'est pas dans le document : le message ne
/// le promet pas.
#[test]
fn garder_504_une_photo_partie_du_disque_ne_se_dit_pas_gardee() {
    let dossier = std::env::temp_dir().join(format!("glucose-garder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dossier);
    std::fs::create_dir_all(dossier.join("sous")).expect("dossier d'épreuve");
    let mut image = tiny_skia::Pixmap::new(3, 2).expect("image");
    for (nom, teinte) in [("la.png", 30), ("partie.png", 90)] {
        image.fill(tiny_skia::Color::from_rgba8(200, teinte, 30, 255));
        std::fs::write(dossier.join(nom), image.encode_png().expect("png")).expect("écrite");
    }
    let mut app = GlucoseApp::new();
    let board = app.store.active_board_mut().expect("ici");
    board.annotations.clear();
    app.drop_files(std::slice::from_ref(&dossier));
    let id = app.store.active_board().expect("ici").folders[0].id.clone();
    app.store.try_enter_folder(&id).expect("on entre");
    app.lire_le_miroir_ou_l_on_entre();
    app.attendre_les_miroirs();

    std::fs::remove_file(dossier.join("partie.png")).expect("effacée");
    app.garder_les_photos();
    app.attendre_les_miroirs();
    let dit = app
        .ui
        .current_toast
        .as_ref()
        .expect("un mot")
        .message
        .clone();
    let _ = std::fs::remove_dir_all(&dossier);
    assert!(dit.contains(" : 1 photo dans le document"), "{dit}");
    assert!(dit.contains("1 introuvable sur le disque"), "{dit}");
    assert!(
        dit.contains("sur le disque seulement : 1 sous-dossier"),
        "{dit}"
    );
}
