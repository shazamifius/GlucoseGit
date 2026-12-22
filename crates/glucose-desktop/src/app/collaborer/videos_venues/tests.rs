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

/// **D'un bout à l'autre, un partiel qui n'attend plus rien ne bloque pas** : entier mais jamais
/// renommé (coupure au dernier instant), ou plus long que le fichier de l'autre appareil. Ce que
/// l'envoyeur répond ([`tranche`](super::super::videos_posees::tranche)) finit la vidéo.
#[test]
fn video_entiere_un_partiel_au_bout_ou_trop_long_finit_quand_meme() {
    use crate::app::collaborer::videos_posees::{tranche, Registre, FICHIER};
    for (nom, partiel) in [("au-bout", 10), ("trop-long", 50)] {
        let d = dossier(nom);
        std::fs::create_dir_all(&d).expect("dossier");
        let source = d.join("source.mp4");
        let registre = Registre {
            fichier: d.join(FICHIER),
            document: "/a.glucose".into(),
        };
        let film: Vec<u8> = (1..=10).collect();
        std::fs::write(&source, &film).expect("source");
        let cle = source.to_str().expect("utf8");
        registre.retenir(cle).expect("inscrite");
        let mut debut = film.clone();
        debut.resize(partiel, 0);
        std::fs::write(d.join("film.mp4.partiel"), debut).expect("partiel");
        let mut v = Venue::commencer(&d, "film.mp4");
        let mut suite = Suite::Jete;
        for _ in 0..3 {
            let depuis = v.recu;
            let (octets, total) = tranche(&registre, cle, depuis).expect("une réponse");
            suite = v.recevoir(depuis, total, &octets).expect("écrit");
            if suite == Suite::Entiere {
                break;
            }
        }
        assert_eq!(suite, Suite::Entiere, "{nom}");
        assert_eq!(std::fs::read(d.join("film.mp4")).expect("entier"), film);
    }
}

/// **Un partiel d'un autre fichier de même chemin ne fait jamais une vidéo** (fiche 256) : plus
/// petit que la vidéo annoncée, il passait le garde-fou de taille et se recollait. L'empreinte dite
/// par l'autre appareil le refuse : le partiel s'efface, rien n'entre au document.
#[test]
fn video_entiere_un_vieux_partiel_recolle_est_refuse_par_l_empreinte() {
    let d = dossier("vieux-partiel");
    std::fs::create_dir_all(&d).expect("dossier");
    let vraie: Vec<u8> = (1..=10).collect();
    let attendue = glucose_core::hash::sha256(&vraie);
    // Un début qui n'est pas celui de cette vidéo, resté d'un autre fichier de même chemin.
    std::fs::write(d.join("film.mp4.partiel"), [99, 98, 97, 96]).expect("vieux partiel");
    let mut v = Venue::commencer(&d, "film.mp4");
    v.attendue = Some(attendue);
    assert_eq!(v.recu, 4, "il reprend sur le partiel");
    assert_eq!(
        v.recevoir(4, 10, &[5, 6, 7, 8, 9, 10]).expect("fin"),
        Suite::Abimee
    );
    assert!(!v.partiel.exists(), "le partiel faux s'efface");
    assert!(!d.join("film.mp4").exists(), "rien n'entre");
    assert_eq!(v.recu, 0);

    // Redemandée depuis zéro, la même vidéo arrive entière et juste.
    assert_eq!(
        v.recevoir(0, 10, &vraie[..4]).expect("0"),
        Suite::Encore(40)
    );
    assert_eq!(v.recevoir(4, 10, &vraie[4..]).expect("fin"), Suite::Entiere);
    assert_eq!(std::fs::read(d.join("film.mp4")).expect("entier"), vraie);
}
