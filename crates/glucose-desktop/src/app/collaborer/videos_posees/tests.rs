use super::*;

fn registre(d: &std::path::Path) -> Registre {
    Registre {
        fichier: d.join(FICHIER),
        document: "/a.glucose".into(),
    }
}

fn dossier(nom: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!(
        "glucose-videos-posees-{nom}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("dossier");
    d
}

/// **Seule une vidéo inscrite se sert** : un chemin que le document nommerait (`~/.ssh/…`) ne
/// sort jamais, même si le fichier existe.
#[test]
fn video_entiere_seule_une_video_posee_ici_se_sert() {
    let d = dossier("sert");
    let registre = registre(&d);
    let film = d.join("film.mp4");
    let secret = d.join("secret.txt");
    std::fs::write(&film, [7u8; 100]).expect("film");
    std::fs::write(&secret, b"cle privee").expect("secret");
    registre
        .retenir(film.to_str().expect("utf8"))
        .expect("inscrit");
    let (octets, total) = tranche(&registre, film.to_str().expect("utf8"), 0).expect("servie");
    assert_eq!((octets.len(), total), (100, 100));
    assert!(tranche(&registre, secret.to_str().expect("utf8"), 0).is_none());
    assert!(tranche(&registre, "/etc/passwd", 0).is_none());
}

/// Le morceau suivant part d'où le demandeur en est ; au bout, il n'y a plus rien.
#[test]
fn video_entiere_la_reprise_part_d_ou_le_demandeur_en_est() {
    let d = dossier("reprise");
    let registre = registre(&d);
    let film = d.join("long.mp4");
    let taille = MORCEAU_VIDEO + 10;
    std::fs::write(&film, vec![1u8; taille as usize]).expect("film");
    let nom = film.to_str().expect("utf8");
    registre.retenir(nom).expect("inscrit");
    registre.retenir(nom).expect("deux fois : une seule ligne");
    assert_eq!(
        std::fs::read_to_string(&registre.fichier)
            .expect("lu")
            .lines()
            .count(),
        1
    );
    let (premier, total) = tranche(&registre, nom, 0).expect("premier");
    assert_eq!((premier.len() as u64, total), (MORCEAU_VIDEO, taille));
    let (reste, _) = tranche(&registre, nom, MORCEAU_VIDEO).expect("reste");
    assert_eq!(reste.len(), 10);
    let (rien, total) = tranche(&registre, nom, taille).expect("la taille se dit");
    assert_eq!((rien.len(), total), (0, taille));
}

/// Un chemin sur deux lignes ne s'inscrit pas : il ferait passer une autre ligne pour la sienne.
#[test]
fn video_entiere_un_chemin_sur_deux_lignes_ne_s_inscrit_pas() {
    let d = dossier("lignes");
    let registre = registre(&d);
    registre
        .retenir("/a/b.mp4\n/home/x/.ssh/id_rsa")
        .expect("sans erreur");
    assert!(!registre.est_posee("/home/x/.ssh/id_rsa"));
}

/// **L'empreinte d'une vidéo posée ici** est celle de tout son contenu, et se dit une fois par état
/// du fichier ; hors du registre, elle ne se dit pas (comme les morceaux).
#[test]
fn l_empreinte_d_une_video_posee_est_celle_de_son_contenu() {
    let d = std::env::temp_dir().join(format!("glucose-empreinte-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("dossier");
    let film = d.join("film.mp4");
    let contenu: Vec<u8> = (0..3_000_000u32).map(|i| (i % 251) as u8).collect();
    std::fs::write(&film, &contenu).expect("film");
    let registre = registre(&d);
    let nom = film.to_str().expect("utf8");
    assert_eq!(empreinte(&registre, nom), None, "pas posée : pas dite");
    registre.retenir(nom).expect("inscrit");
    assert_eq!(
        empreinte(&registre, nom),
        Some(glucose_core::hash::sha256(&contenu))
    );
}

/// **Posée dans un document, elle ne se sert pas dans un autre** ; le document qui change de
/// nom l'emporte.
#[test]
fn ici_8_une_video_ne_vaut_que_dans_son_document() {
    let d = dossier("document");
    let film = d.join("film.mp4");
    std::fs::write(&film, [7u8; 10]).expect("film");
    let (nom, ici) = (film.to_str().expect("utf8"), registre(&d));
    ici.retenir(nom).expect("inscrit");
    let autre = Registre {
        document: "/b.glucose".into(),
        ..ici.clone()
    };
    assert!(tranche(&ici, nom, 0).is_some());
    assert!(tranche(&autre, nom, 0).is_none(), "un autre document");
    assert_eq!(empreinte(&autre, nom), None);
    ici.suivre("/b.glucose").expect("suivi");
    assert!(tranche(&autre, nom, 0).is_some(), "le même, renommé");
}

/// **🐞 55 : deux inscriptions en même temps ne se perdent pas.** Huit fils inscrivent chacun
/// quarante vidéos dans le même registre : toutes y sont. (Lire puis réécrire laissait la dernière
/// écriture effacer les autres — l'épreuve des vidéos posées à côté tombait au hasard.)
#[test]
fn test_55_des_inscriptions_simultanees_ne_se_perdent_pas() {
    let registre = std::env::temp_dir()
        .join("glucose-tests-registre-55")
        .join(super::FICHIER);
    let _ = std::fs::remove_dir_all(registre.parent().unwrap());
    std::thread::scope(|s| {
        for fil in 0..8 {
            let registre = &registre;
            s.spawn(move || {
                for i in 0..40 {
                    super::retenir(registre, &format!("/films/{fil}-{i}.mp4")).expect("inscrite");
                }
            });
        }
    });
    for fil in 0..8 {
        for i in 0..40 {
            let v = format!("/films/{fil}-{i}.mp4");
            assert!(super::est_posee(&registre, &v), "perdue : {v}");
        }
    }
}
