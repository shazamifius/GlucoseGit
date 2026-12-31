//! **Les vidéos en lecture automatique, dans le magasin** (VIDEO-2, fiche 170) : réclamée à
//! l'écran, elle joue seule — une fois sa première image tenue ; une qui ne se lit pas ici ne se
//! relance pas à chaque image.

use super::*;
use glucose_core::types::BoardImage;
use std::time::{Duration, Instant};

/// Une « vidéo » dont l'image fixe se décode (la photo témoin), puis dont le fichier disparaît :
/// son joueur ne trouvera rien à lire, sans dépendre de GStreamer.
fn video_partie(magasin: &mut Magasin, nom: &str) -> BoardImage {
    let dossier = crate::epreuve::le_sien();
    let chemin = dossier.join(nom);
    std::fs::copy(photo_temoin("video-temoin.png"), &chemin).expect("copie");
    let src = chemin.to_string_lossy().to_string();
    let mut img = BoardImage::new("v", 0.0, 0.0, 160.0, 90.0);
    img.src = Some(src.clone());
    img.is_video = true;
    magasin.reclamer_le_noeud(&img);
    assert!(attendre(magasin, &src), "son image fixe jamais tenue");
    std::fs::remove_file(&chemin).expect("le fichier part");
    img
}

#[test]
fn video_2_la_lecture_auto_joue_des_que_sa_premiere_image_est_tenue() {
    let mut magasin = Magasin::nouveau();
    let mut jamais_vue = BoardImage::new("w", 0.0, 0.0, 160.0, 90.0);
    jamais_vue.src = Some("/nulle/part/glucose-video-2.mp4".into());
    jamais_vue.is_video = true;
    jamais_vue.video.lecture_auto = true;
    magasin.reclamer_le_noeud(&jamais_vue);
    assert!(
        magasin
            .etat_video("/nulle/part/glucose-video-2.mp4")
            .is_none(),
        "sans première image, rien ne se lance"
    );
    let mut img = video_partie(&mut magasin, "video-2-auto.mp4");
    let src = img.src.clone().expect("src");
    magasin.reclamer_le_noeud(&img);
    assert!(
        magasin.etat_video(&src).is_none(),
        "au bouton ▶, elle attend"
    );
    img.video.lecture_auto = true;
    magasin.reclamer_le_noeud(&img);
    assert!(
        magasin.etat_video(&src).is_some(),
        "en lecture automatique, elle joue"
    );
}

#[test]
fn video_2_une_video_qui_ne_se_lit_pas_ici_ne_se_relance_pas() {
    let mut magasin = Magasin::nouveau();
    let mut img = video_partie(&mut magasin, "video-2-muette.mp4");
    img.video.lecture_auto = true;
    let src = img.src.clone().expect("src");
    magasin.reclamer_le_noeud(&img);
    assert!(magasin.etat_video(&src).is_some(), "lancée");
    // Son fil ne trouve rien à lire et finit ; chaque image d'après la réclame encore. L'attente
    // est large (🐞 48 : 10 s tombaient sur la machine Windows de GitHub, ses 2 700 épreuves en
    // parallèle) ; ce qui reste gardé est la fin, et le message dit laquelle des deux pannes c'est.
    let depart = Instant::now();
    let mut lachees = 0_u32;
    loop {
        magasin.recolter();
        lachees += u32::from(magasin.etat_video(&src).is_none());
        magasin.reclamer_le_noeud(&img);
        if magasin.etat_video(&src).is_none() {
            break;
        }
        assert!(
            depart.elapsed() < Duration::from_secs(60),
            "toujours lancée après 60 s : lâchée puis relancée {lachees} fois (0 : son fil ne finit pas)"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    for _ in 0..3 {
        magasin.recolter();
        magasin.reclamer_le_noeud(&img);
        assert!(
            magasin.etat_video(&src).is_none(),
            "muette ici, elle reste arrêtée"
        );
    }
}

/// **🐞 538 — un document plein de vidéos n'en lance pas plus que la machine n'a d'ouvriers** ; la main en lance toujours une
/// de plus, et une place libérée sert à la suivante.
#[test]
fn bug_538_mille_videos_ne_se_lancent_pas_ensemble() {
    let mut magasin = Magasin::nouveau();
    let places = crate::renderer::atelier::ouvriers();
    let videos: Vec<BoardImage> = (0..places + 3)
        .map(|k| {
            let mut img = video_partie(&mut magasin, &format!("video-538-{k}.mp4"));
            img.video.lecture_auto = true;
            img
        })
        .collect();
    let joue = |m: &Magasin, v: &BoardImage| m.etat_video(v.src.as_deref().expect("src")).is_some();
    for v in &videos {
        magasin.reclamer_le_noeud(v);
    }
    let lancees = videos.iter().filter(|v| joue(&magasin, v)).count();
    assert_eq!(lancees, places, "une par ouvrier, pas une de plus");
    let (attend, a_la_main) = (&videos[places], &videos[places + 1]);
    magasin.basculer_la_video(a_la_main.src.as_deref().expect("src"));
    assert!(joue(&magasin, a_la_main), "la main n'est jamais refusée");
    // Leurs fichiers sont partis : chaque fil finit, et rend sa place.
    let depart = Instant::now();
    while videos.iter().any(|v| joue(&magasin, v)) {
        magasin.recolter();
        assert!(
            depart.elapsed() < Duration::from_secs(60),
            "un fil ne finit pas"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    magasin.reclamer_le_noeud(attend);
    assert!(
        joue(&magasin, attend),
        "la place libérée sert à la suivante"
    );
}

/// AFFICHE-1 (fiche 195) — **Une vidéo à côté dont le fichier ne se lit pas ici montre son
/// affiche** ; lisible, elle se montre elle-même ; sans affiche, son cadre dit le fichier perdu.
#[test]
fn affiche_1_le_fichier_illisible_ici_l_affiche_se_montre() {
    let mut magasin = Magasin::nouveau();
    let mut img = BoardImage::new("v", 0.0, 0.0, 160.0, 90.0);
    img.src = Some("/sur/un/autre/pc/v.mp4".into());
    img.is_video = true;
    img.video.a_cote = true;
    img.asset = Some(glucose_core::types::AssetRef::Link {
        href: "/sur/un/autre/pc/v.mp4".into(),
        sha256: None,
        size_bytes: None,
    });
    img.affiche = Some("affiche:1:v".into());
    assert_eq!(
        magasin.cle_montree(&img),
        img.src.as_deref(),
        "tant qu'il se lit"
    );
    magasin.echoue("/sur/un/autre/pc/v.mp4".into());
    assert_eq!(magasin.cle_montree(&img), Some("affiche:1:v"));
    assert!(
        !magasin.cadre(&img).introuvable,
        "l'affiche attend, pas le fichier"
    );
    assert_eq!(
        magasin.legende_de_l_affiche(&img).as_deref(),
        Some("Vidéo introuvable ici : v.mp4")
    );
    magasin.posee_par("affiche:1:v", "a1ce", "Alice");
    assert_eq!(
        magasin.legende_de_l_affiche(&img).as_deref(),
        Some("Vidéo restée chez Alice"),
        "un geste du partage a dit chez qui"
    );
    img.affiche = None;
    assert_eq!(magasin.cle_montree(&img), img.src.as_deref());
    assert_eq!(
        magasin.legende_de_l_affiche(&img),
        None,
        "la vidéo se montre elle-même"
    );
    assert!(
        magasin.cadre(&img).introuvable,
        "sans affiche, le fichier perdu se dit"
    );
}
