use super::*;

fn dossier(nom: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("glucose-venues-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// **La vidéo vient par morceaux, dans l'ordre, et finit entière** ; un morceau répété ou qui
/// saute un trou se jette sans rien changer.
#[test]
fn video_entiere_les_morceaux_s_ajoutent_dans_l_ordre() {
    let d = dossier("ordre");
    let mut v = Venue::commencer(&d, "film.mp4");
    assert_eq!(
        v.recevoir(0, 10, &[1, 2, 3, 4]).expect("écrit"),
        Suite::Encore(40)
    );
    assert_eq!(
        v.recevoir(0, 10, &[1, 2, 3, 4]).expect("répété"),
        Suite::Jete
    );
    assert_eq!(v.recevoir(6, 10, &[9, 9, 9, 9]).expect("trou"), Suite::Jete);
    assert_eq!(
        v.recevoir(4, 10, &[5, 6, 7, 8, 9, 10]).expect("fin"),
        Suite::Entiere
    );
    assert_eq!(
        std::fs::read(d.join("film.mp4")).expect("entier"),
        (1..=10).collect::<Vec<u8>>()
    );
    assert!(
        !v.partiel.exists(),
        "le partiel a pris la place de l'entier"
    );
}

/// **Une coupure se reprend où elle s'est arrêtée** : le fichier partiel dit ce qui est arrivé.
#[test]
fn video_entiere_une_coupure_se_reprend_ou_elle_s_est_arretee() {
    let d = dossier("reprise");
    let mut v = Venue::commencer(&d, "film.mp4");
    v.recevoir(0, 6, &[1, 2, 3]).expect("écrit");
    let mut apres = Venue::commencer(&d, "film.mp4");
    assert_eq!(apres.recu, 3, "reprise à l'octet 3");
    assert_eq!(
        apres.recevoir(3, 6, &[4, 5, 6]).expect("fin"),
        Suite::Entiere
    );
    assert_eq!(
        std::fs::read(d.join("film.mp4")).expect("entier"),
        [1, 2, 3, 4, 5, 6]
    );
}

/// **Un partiel plus grand que la vidéo annoncée n'est pas son début** (un autre fichier de même
/// chemin) : on repart de zéro, et le morceau suivant se redemande depuis 0.
#[test]
fn video_entiere_un_partiel_d_un_autre_fichier_se_jette() {
    let d = dossier("autre");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("film.mp4.partiel"), [7u8; 50]).unwrap();
    let mut v = Venue::commencer(&d, "film.mp4");
    assert_eq!(v.recu, 50);
    assert_eq!(v.recevoir(50, 10, &[1]).expect("jeté"), Suite::Encore(0));
    assert_eq!(v.recu, 0, "repart de zéro");
    assert!(!v.partiel.exists());
}
