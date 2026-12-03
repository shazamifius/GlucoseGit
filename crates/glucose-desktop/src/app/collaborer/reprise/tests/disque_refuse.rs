//! **Un souvenir qui ne s'écrit pas se dit** (🐞 4) : sinon la relance ramène, sans un mot, dans la
//! salle d'avant.

use super::*;

#[test]
fn un_souvenir_que_le_disque_refuse_se_dit_a_l_ecran() {
    let d = dossier("canevas-disque-refuse");
    let (mut app, ..) = document_partage(&d);
    // Un dossier à la place du fichier : l'écriture échoue sur toute machine.
    let bouche = d.join("bouché");
    std::fs::create_dir_all(bouche.join("occupé")).unwrap();
    app.disque.canevas = bouche;

    app.retenir_le_canevas_en_cours();

    let dit = app.ui.toast_message().expect("rien à l'écran");
    assert!(dit.contains("ancienne salle"), "{dit}");
}
