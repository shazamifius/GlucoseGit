//! Les photos d'un participant à l'autre (B1) : le facteur, le bonjour, la relance, la réponse.

use super::super::{lien, CanevasPartage, Entree};
use super::*;
use crate::persist::objets::Promesse;
use glucose_core::salle::code::Code;
use glucose_core::types::BoardImage;
use std::time::Duration;

const CLE: &str = "depot:1-0-chat.png";
/// Assez pour qu'un facteur qui devait écrire l'ait fait.
const ASSEZ: Duration = Duration::from_millis(300);
/// Le plus qu'on attend une lettre qui doit venir.
const AU_PLUS: Duration = Duration::from_secs(5);

fn qui() -> Qui {
    crate::app::collaborer::signature::Qui::d_epreuve("b0b", "Bob", 0)
}

/// Une application où la photo `CLE` est posée, sans ses octets.
fn app_sans_les_octets() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    let mut img = BoardImage::new("chat", 0.0, 0.0, 10.0, 10.0);
    img.src = Some(CLE.into());
    app.store.add_image(&board, img);
    app
}

/// Le partage de ce code, relié à une salle qui ne répond pas ; le facteur écrit dans la file rendue.
fn partage(app: &mut GlucoseApp, code: Code, entree: Entree) -> mpsc::Receiver<Passe> {
    let lien = lien::lancer(
        "http://127.0.0.1:9",
        code.clone(),
        0,
        crate::agents::Boite::nouvelle(Arc::new(|| {})),
        Default::default(),
        Default::default(),
    );
    let mut cp = CanevasPartage::neuf(lien, code, qui(), entree, Arc::clone(&app.disque.objets));
    let (expediteur, ordres) = mpsc::sync_channel(8);
    cp.photos = Photos::lancer(Arc::clone(&app.disque.objets), expediteur, qui());
    app.lancement.agents.partage = Some(cp);
    ordres
}

fn ecrivain() -> Code {
    Code::neuf([7; 32])
}

/// Ce que le facteur a confié au fil : la lettre lue, et si c'est une photo.
fn lettre_partie(passes: &mpsc::Receiver<Passe>, attente: Duration) -> Option<(Corps, bool)> {
    let Passe { clair, photo, .. } = passes.recv_timeout(attente).ok()?;
    let lettre = Lettre::lire(&clair).expect("une lettre qui se lit");
    Some((lettre.corps, photo))
}

fn demande(cles: &[&str], bonjour: bool) -> Corps {
    Corps::Demande {
        cles: cles.iter().map(|c| c.to_string()).collect(),
        bonjour,
    }
}

/// **PARTAGE-6** : le nom d'une photo en route, et ce dont naît celui de mes lettres, changent à chaque lancement.
#[test]
fn partage_6_une_photo_et_une_lettre_ont_un_nom_imprevisible() {
    let nom = || {
        let (expediteur, ordres) = mpsc::sync_channel(8);
        let photos = Photos::lancer(Objets::nouveau(), expediteur, qui());
        let cles = vec![CLE.into()];
        let bonjour = false;
        let _ = photos.facteur.send(Course::Demande { cles, bonjour });
        ordres.recv_timeout(AU_PLUS).expect("elle part").id
    };
    let (un, deux) = (nom(), nom());
    assert!(un.starts_with("b0b-p0x"), "{un}");
    assert_ne!(un, deux);
    let [a, b] = [(); 2].map(|()| GlucoseApp::new().store.secret_des_lettres);
    assert!(a.is_some());
    assert_ne!(a, b);
}

/// Une lettre d'Alice.
fn d_alice(corps: Corps) -> Lettre {
    Lettre {
        marque: "a1ce".into(),
        appareil: String::new(),
        nom: "Alice".into(),
        couleur: 1,
        main: Main::Humain,
        corps,
    }
}

/// **Une photo manque** quand ni le registre ni un fichier ne dit où lire ses octets ; chaque
/// clé ne se compte qu'une fois.
#[test]
fn b1_ce_qui_manque_se_reconnait() {
    let mut app = app_sans_les_octets();
    let board = app.store.project.active_board_id.clone();
    let mut double = BoardImage::new("chat-2", 50.0, 0.0, 10.0, 10.0);
    double.src = Some(CLE.into());
    app.store.add_image(&board, double);
    assert_eq!(
        cles_qui_manquent(&app.store.project, &app.disque.objets),
        vec![CLE.to_string()]
    );
    app.disque
        .objets
        .poser(CLE, Source::Memoire(Arc::new(vec![1, 2, 3])));
    assert!(cles_qui_manquent(&app.store.project, &app.disque.objets).is_empty());
    let fichier = std::env::temp_dir().join(format!("glucose-b1-{}.png", std::process::id()));
    std::fs::write(&fichier, [0u8]).expect("un fichier");
    let cle = fichier.to_string_lossy();
    assert!(
        manque(&app.disque.objets, &cle),
        "un fichier que nul n'a posé"
    );
    let posee = app.disque.objets.poser_un_fichier(&cle);
    assert!(
        !manque(&app.disque.objets, &posee),
        "un fichier posé se lit"
    );
    assert!(
        manque(&app.disque.objets, &cle),
        "sous sa clé, pas son chemin"
    );
    let _ = std::fs::remove_file(fichier);
}

/// **Les octets arrivés entrent au registre et sortent des échecs** — sans quoi l'atelier ne
/// retenterait jamais la photo ; et ceux qui arrivent pour une photo qu'on a ne changent rien.
#[test]
fn b1_les_octets_arrives_entrent_au_registre_et_sortent_des_echecs() {
    let mut app = app_sans_les_octets();
    app.renderer.magasin.echecs.insert(CLE.to_string());
    app.une_lettre_qui_passe(d_alice(Corps::Objet {
        cle: CLE.into(),
        octets: vec![1, 2, 3],
    }));
    assert_eq!(
        app.disque.objets.source(CLE),
        Some(Source::Memoire(Arc::new(vec![1, 2, 3])))
    );
    assert!(
        !app.renderer.magasin.echecs.contains(CLE),
        "l'atelier la retentera"
    );
    app.recevoir_la_photo(CLE.into(), vec![9]);
    assert_eq!(
        app.disque.objets.source(CLE),
        Some(Source::Memoire(Arc::new(vec![1, 2, 3]))),
        "la première reste"
    );
}

/// **Le facteur attend les octets promis** : une photo collée part avec son geste avant d'être
/// encodée — ses octets suivent dès qu'ils sont là.
#[test]
fn b1_le_facteur_attend_les_octets_promis() {
    let objets = Objets::nouveau();
    let (promesse, parole) = Promesse::nouvelle();
    objets.poser(CLE, Source::Promise(promesse));
    let (expediteur, ordres) = mpsc::sync_channel(8);
    let photos = Photos::lancer(Arc::clone(&objets), expediteur, qui());
    photos.porter(CLE.into(), false);
    assert!(
        lettre_partie(&ordres, ASSEZ).is_none(),
        "rien avant les octets"
    );
    parole.tenir(vec![4, 5, 6]);
    let partie = lettre_partie(&ordres, AU_PLUS).expect("la photo part");
    assert_eq!(
        partie,
        (
            Corps::Objet {
                cle: CLE.into(),
                octets: vec![4, 5, 6],
            },
            true
        )
    );
}

/// **Le facteur ne lit que le registre** : une clé qui nomme un fichier (`~/.ssh/…`) ne lui fait
/// rien lire ; une promesse abandonnée non plus — et il continue sa tournée.
#[test]
fn b1_le_facteur_ne_lit_que_le_registre() {
    let fichier = std::env::temp_dir().join(format!("glucose-b1-secret-{}", std::process::id()));
    std::fs::write(&fichier, b"secret").expect("un fichier");
    let objets = Objets::nouveau();
    let (promesse, parole) = Promesse::nouvelle();
    objets.poser("collee:1", Source::Promise(promesse));
    drop(parole);
    let (expediteur, ordres) = mpsc::sync_channel(8);
    let photos = Photos::lancer(objets, expediteur, qui());
    photos.porter(fichier.to_string_lossy().into_owned(), false);
    photos.porter("collee:1".into(), false);
    let _ = photos.facteur.send(Course::Demande {
        cles: vec![CLE.into()],
        bonjour: false,
    });
    assert_eq!(
        lettre_partie(&ordres, AU_PLUS),
        Some((demande(&[CLE], false), false)),
        "seule la demande est partie"
    );
    let _ = std::fs::remove_file(fichier);
}

/// **Le bonjour part à l'« à jour » de la salle**, avec ce qui manque — une fois ; **un bonjour
/// reçu fait redemander** ce qui manque encore, sans bonjour : une relance n'en appelle pas
/// d'autre.
#[test]
fn b1_le_bonjour_puis_la_relance() {
    let mut app = app_sans_les_octets();
    let ordres = partage(&mut app, ecrivain(), Entree::Dedans);
    app.salle_a_jour(3);
    app.demander_ce_qui_manque();
    assert_eq!(
        lettre_partie(&ordres, AU_PLUS),
        Some((demande(&[CLE], true), false))
    );
    app.demander_ce_qui_manque();
    assert_eq!(lettre_partie(&ordres, ASSEZ), None, "une fois");

    app.une_lettre_qui_passe(d_alice(demande(&[], true)));
    app.demander_ce_qui_manque();
    assert_eq!(
        lettre_partie(&ordres, AU_PLUS),
        Some((demande(&[CLE], false), false)),
        "Alice entre : on lui redemande"
    );
    app.une_lettre_qui_passe(d_alice(demande(&[], false)));
    app.demander_ce_qui_manque();
    assert_eq!(
        lettre_partie(&ordres, ASSEZ),
        None,
        "une relance n'en appelle pas d'autre"
    );

    app.recevoir_la_photo(CLE.into(), vec![1]);
    app.une_lettre_qui_passe(d_alice(demande(&[], true)));
    app.demander_ce_qui_manque();
    assert_eq!(lettre_partie(&ordres, ASSEZ), None, "plus rien ne manque");
    app.salle_a_jour(4);
    app.demander_ce_qui_manque();
    assert_eq!(
        lettre_partie(&ordres, AU_PLUS),
        Some((demande(&[], true), false)),
        "un bonjour se dit même sans manque"
    );
}

/// **Qui attend la base garde son bonjour** : il part une fois dedans. Celui qui a ouvert le
/// partage — qui ne passe jamais « dedans » — le dit aussi : son réseau revient comme celui des
/// autres, et ce qu'on a posé pendant son absence lui manque.
#[test]
fn b1_le_bonjour_attend_d_etre_dedans() {
    let mut ouvreur = app_sans_les_octets();
    let ordres = partage(&mut ouvreur, ecrivain(), Entree::Partage);
    ouvreur.salle_a_jour(3);
    ouvreur.demander_ce_qui_manque();
    assert_eq!(
        lettre_partie(&ordres, AU_PLUS),
        Some((demande(&[CLE], true), false)),
        "celui qui partage dit bonjour"
    );

    let mut app = app_sans_les_octets();
    let ordres = partage(&mut app, ecrivain(), Entree::AttendLaBase);
    app.salle_a_jour(3);
    app.demander_ce_qui_manque();
    assert_eq!(lettre_partie(&ordres, ASSEZ), None, "rien avant la base");
    if let Some(cp) = app.lancement.agents.partage.as_mut() {
        cp.entree = Entree::Dedans;
    }
    app.demander_ce_qui_manque();
    assert_eq!(
        lettre_partie(&ordres, AU_PLUS),
        Some((demande(&[CLE], true), false))
    );
}

/// **On répond à une demande si l'on écrit** — ce qu'on a au registre ; un lecteur ne répond pas :
/// la salle refuserait ses octets.
#[test]
fn b1_on_repond_si_l_on_ecrit() {
    for (code, repond) in [
        (ecrivain(), true),
        (
            Code::lire_le_texte(&ecrivain().texte_lire()).expect("un code lecteur"),
            false,
        ),
    ] {
        let mut app = GlucoseApp::new();
        app.disque
            .objets
            .poser(CLE, Source::Memoire(Arc::new(vec![4, 5])));
        let ordres = partage(&mut app, code, Entree::Dedans);
        app.une_lettre_qui_passe(d_alice(demande(&[CLE], false)));
        let photo = Corps::Objet {
            cle: CLE.into(),
            octets: vec![4, 5],
        };
        let attente = if repond { AU_PLUS } else { ASSEZ };
        assert_eq!(
            lettre_partie(&ordres, attente),
            repond.then_some((photo, true)),
            "écrivain : {repond}"
        );
    }
}

/// **Ce que je pose part avec mon geste** : le geste d'abord, puis les octets de sa photo.
#[test]
fn b1_ma_photo_part_avec_mon_geste() {
    let mut app = GlucoseApp::new();
    app.disque
        .objets
        .poser(CLE, Source::Memoire(Arc::new(vec![7])));
    let ordres = partage(&mut app, ecrivain(), Entree::Partage);
    assert!(app.store.partager_ce_canevas("b0b"));
    let board = app.store.project.active_board_id.clone();
    let mut img = BoardImage::new("chat", 0.0, 0.0, 10.0, 10.0);
    img.src = Some(CLE.into());
    app.store.add_image(&board, img);
    app.store.partager_les_gestes();
    app.faire_partir();
    assert_eq!(
        lettre_partie(&ordres, AU_PLUS),
        Some((
            Corps::Objet {
                cle: CLE.into(),
                octets: vec![7],
            },
            true
        ))
    );
}

/// **Q18 — Collaborer dit combien de photos attendent quelqu'un qui les a**, et ne le dit plus
/// quand leurs octets sont là.
#[test]
fn q18_collaborer_compte_les_photos_qui_attendent() {
    let mut app = app_sans_les_octets();
    let _ordres = partage(&mut app, ecrivain(), Entree::Dedans);
    let texte = |app: &mut GlucoseApp| {
        app.montrer_collaborer();
        let question = app.ui.question.take().map(|(q, _)| q.texte);
        question.expect("la question de Collaborer")
    };
    assert!(
        texte(&mut app).contains("1 photo attend quelqu'un qui l'a"),
        "le cadre gris se dit"
    );
    app.disque
        .objets
        .poser(CLE, Source::Memoire(Arc::new(vec![1, 2, 3])));
    assert!(!texte(&mut app).contains("attend"), "ses octets sont là");
}

/// Le geste d'Alice, chez elle, dans le même canevas : elle pose une photo.
fn alice_pose_une_photo(projet: &glucose_core::types::Project) -> Lettre {
    alice_pose(projet, CLE)
}

fn alice_pose(projet: &glucose_core::types::Project, cle: &str) -> Lettre {
    let id = if cle == CLE { "chat" } else { cle };
    let mut alice = glucose_core::store::Store::new("alice");
    alice.load_project(projet.clone());
    assert!(alice.rejoindre("a1ce", true, 1));
    let tableau = alice.project.active_board_id.clone();
    let mut img = BoardImage::new(id, 0.0, 0.0, 10.0, 10.0);
    img.src = Some(cle.into());
    alice.add_image(&tableau, img);
    alice.partager_les_gestes();
    match alice.prendre_les_sortants().pop().map(|s| s.envoi) {
        Some(glucose_core::store::Envoi::Geste(g)) => d_alice(Corps::Geste(g)),
        _ => panic!("le geste d'Alice"),
    }
}

/// **Q18 — le cadre gris dit de qui est la photo, et si elle est là** : Alice pose une photo, son
/// geste arrive sans les octets ; elle se tait, puis on quitte le partage.
#[test]
fn q18_le_cadre_dit_qui_a_pose_la_photo() {
    let mut app = GlucoseApp::new();
    let _ordres = partage(&mut app, ecrivain(), Entree::Dedans);
    let lettre = alice_pose_une_photo(&app.store.project);
    app.une_nouvelle(crate::salle::lien::Nouvelle::Lettre {
        n: 1,
        id: "a1ce-1".into(),
        lettre: Box::new(lettre),
        vive: true,
    });
    app.renderer.magasin.echecs.insert(CLE.into());
    let cadre = |app: &mut GlucoseApp| {
        app.dire_qui_est_la();
        let mut chat = glucose_core::types::BoardImage::new("chat", 0.0, 0.0, 10.0, 10.0);
        chat.src = Some(CLE.into());
        app.renderer.magasin.cadre(&chat).texte
    };
    assert_eq!(cadre(&mut app), "La photo d'Alice arrive…");
    let cp = app.lancement.agents.partage.as_mut().expect("le partage");
    let tait = std::time::Instant::now().checked_sub(Duration::from_secs(31));
    cp.pairs.get_mut("a1ce").expect("Alice").vu = tait.expect("une heure passée");
    assert_eq!(cadre(&mut app), "La photo d'Alice, hors ligne");
    app.quitter_le_canevas_partage();
    assert_eq!(cadre(&mut app), "Image [chat]");
}

/// AFFICHE-1 (fiche 195) — **D'une vidéo gardée à côté, seule l'affiche se demande** : son
/// fichier vit sur le disque de qui l'a posée, et personne ne le servirait (le facteur ne lit que
/// le registre).
#[test]
fn affiche_1_d_une_video_a_cote_seule_l_affiche_se_demande() {
    let mut app = app_sans_les_octets();
    app.disque
        .objets
        .poser(CLE, Source::Memoire(Arc::new(vec![1, 2, 3])));
    let board = app.store.project.active_board_id.clone();
    let mut video = BoardImage::new("v", 50.0, 0.0, 16.0, 9.0);
    video.src = Some("/home/alice/Vidéos/v.mp4".into());
    video.is_video = true;
    video.video.a_cote = true;
    video.affiche = Some("affiche:1:v".into());
    app.store.add_image(&board, video);
    assert_eq!(
        cles_qui_manquent(&app.store.project, &app.disque.objets),
        vec!["affiche:1:v".to_string()]
    );
}

/// **VIDEO-4b — une vidéo posée ici se sert, par morceaux, au seul demandeur** ; une vidéo que le
/// document nomme sans que cet appareil l'ait posée ne se sert pas ; un lecteur ne répond pas.
#[test]
fn video_entiere_la_video_posee_ici_se_sert_au_seul_demandeur() {
    use crate::app::collaborer::videos_posees;
    let dossier = std::env::temp_dir().join(format!("glucose-video-4b-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dossier);
    std::fs::create_dir_all(&dossier).expect("dossier");
    let film = dossier.join("film.mp4");
    let secret = dossier.join("secret.txt");
    std::fs::write(&film, [3u8; 50]).expect("film");
    std::fs::write(&secret, b"prive").expect("secret");
    let (film, secret) = (film.to_str().expect("utf8"), secret.to_str().expect("utf8"));
    for (code, nom, voulu) in [
        (ecrivain(), film, true),
        (ecrivain(), secret, false),
        (
            Code::lire_le_texte(&ecrivain().texte_lire()).expect("un code lecteur"),
            film,
            false,
        ),
    ] {
        let mut app = GlucoseApp::new();
        app.disque.videos_posees = dossier.join(videos_posees::FICHIER);
        app.retenir_une_video_posee(film);
        let ordres = partage(&mut app, code, Entree::Dedans);
        let demande = Corps::VideoDemande {
            cle: nom.into(),
            depuis: 10,
        };
        app.une_lettre_qui_passe_de(d_alice(demande), Some("bob2".into()));
        let attente = if voulu { AU_PLUS } else { ASSEZ };
        let Ok(passe) = ordres.recv_timeout(attente) else {
            assert!(!voulu, "la vidéo posée ici devait partir");
            continue;
        };
        assert!(voulu, "rien ne devait partir pour {nom}");
        assert_eq!(passe.a.as_deref(), Some("bob2"), "au seul demandeur");
        assert!(passe.photo, "sorte « photo » : la salle refuse un lecteur");
        let lettre = Lettre::lire(&passe.clair).expect("lisible");
        assert_eq!(
            lettre.corps,
            Corps::VideoMorceau {
                cle: film.into(),
                debut: 10,
                total: 50,
                octets: vec![3; 40],
                // Elle dit aussi l'empreinte de TOUT le fichier : le demandeur la vérifie au bout.
                empreinte: Some(glucose_core::hash::sha256(
                    &std::fs::read(film).expect("le fichier")
                )),
            }
        );
    }
}

/// **VIDEO-5 — le geste « Mettre dans le document » fait venir la vidéo d'un autre appareil** : la
/// demande part, les morceaux s'ajoutent un à un (chacun redemande le suivant), et la vidéo entre
/// au document à son arrivée, avec son fichier pour source.
#[test]
fn video_entiere_le_geste_fait_venir_la_video_et_la_met_dans_le_document() {
    use crate::interactions::video::Choix;
    let dossier = std::env::temp_dir().join(format!("glucose-video-5-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dossier);
    let mut app = GlucoseApp::new();
    app.disque.videos_recues = dossier.clone();
    let cle = "/home/autre/film-introuvable-ici.mp4";
    let board = app.store.project.active_board_id.clone();
    let mut img = BoardImage::new("film", 0.0, 0.0, 10.0, 10.0);
    img.src = Some(cle.into());
    img.is_video = true;
    img.video.a_cote = true;
    app.store.add_image(&board, img);
    app.store.selected_image_ids = vec!["film".to_string()].into();
    let ordres = partage(&mut app, ecrivain(), Entree::Dedans);
    app.renderer.magasin.echecs.insert(cle.into()); // le dessin la tient pour introuvable
    app.choisir_pour_les_videos(Choix::DansLeDocument);
    let demande = |depuis| {
        let (corps, photo) = lettre_partie(&ordres, AU_PLUS).expect("une demande");
        assert!(!photo);
        assert_eq!(
            corps,
            Corps::VideoDemande {
                cle: cle.into(),
                depuis
            }
        );
    };
    demande(0);
    let morceau = |debut, octets: Vec<u8>| Corps::VideoMorceau {
        cle: cle.into(),
        debut,
        total: 6,
        octets,
        empreinte: None,
    };
    app.une_lettre_qui_passe_de(d_alice(morceau(0, vec![1, 2, 3])), None);
    demande(3);
    assert!(
        app.store.image(&board, "film").expect("là").video.a_cote,
        "pas encore entière"
    );
    app.une_lettre_qui_passe_de(d_alice(morceau(3, vec![4, 5, 6])), None);
    assert!(
        !app.store.image(&board, "film").expect("là").video.a_cote,
        "entrée au document"
    );
    assert!(
        app.disque.objets.source(cle).is_some(),
        "son fichier est sa source"
    );
    assert!(
        !app.renderer.magasin.echecs.contains(cle),
        "le dessin la relit : plus d'affiche « restée chez… »"
    );
}

/// **La même vidéo demandée depuis deux onglets entre au document dans les deux** (fiche 239).
#[test]
fn video_entiere_demandee_de_deux_onglets_elle_entre_dans_les_deux() {
    let mut app = GlucoseApp::new();
    let premier = app.store.project.active_board_id.clone();
    let second = app.store.add_board("autre");
    app.disque.videos_recues =
        std::env::temp_dir().join(format!("glucose-deux-onglets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&app.disque.videos_recues);
    for (board, id) in [(&premier, "ici"), (&second, "la")] {
        let mut film = BoardImage::new(id, 0.0, 0.0, 10.0, 10.0);
        (film.is_video, film.video.a_cote) = (true, true);
        film.src = Some("/chez/alice/film.mp4".into());
        app.store.add_image(board, film);
    }
    let _ordres = partage(&mut app, ecrivain(), Entree::Dedans);
    assert!(app.faire_venir_la_video(&premier, "ici"));
    assert!(app.faire_venir_la_video(&second, "la"));
    app.une_lettre_qui_passe_de(
        d_alice(Corps::VideoMorceau {
            cle: "/chez/alice/film.mp4".into(),
            debut: 0,
            total: 3,
            octets: vec![1, 2, 3],
            empreinte: None,
        }),
        None,
    );
    for (board, id) in [(&premier, "ici"), (&second, "la")] {
        let film = app.store.image(board, id).expect("le nœud");
        assert!(!film.video.a_cote, "{id} est dans le document");
    }
}

/// **Une photo d'un autre ne nomme jamais un fichier d'ici** : Alice pose une image dont la clé est
/// le chemin d'un fichier de cet ordinateur, puis la demande. Il n'est ni lu, ni scellé, ni envoyé ;
/// celle que la main d'ici a posée part, et un fichier resté dehors non.
#[test]
fn ici_5_la_cle_d_un_autre_n_est_pas_un_chemin_d_ici() {
    use crate::persist::disque::tests::{application, dossier, image_suivante, png};
    let d = dossier("ici-partage");
    let nom = |c: &std::path::Path| c.to_string_lossy().into_owned();
    let (temoin, posee) = (
        nom(&png(&d, "temoin.png", 7)),
        nom(&png(&d, "posee.png", 9)),
    );
    let dehors = nom(&png(&d, "dehors.png", 11));
    let mut app = application(&d);
    app.save_to(d.join("salle.glucose"));
    let ordres = partage(&mut app, ecrivain(), Entree::Dedans);
    assert!(app.store.rejoindre("b0b", true, 1));
    app.disque.objets.laisser_dehors(&dehors);
    for (n, cle) in [(2, &temoin), (3, &dehors)] {
        let lettre = alice_pose(&app.store.project, cle);
        app.une_nouvelle(crate::salle::lien::Nouvelle::Lettre {
            n,
            id: format!("a1ce-{n}"),
            lettre: Box::new(lettre),
            vive: true,
        });
    }
    app.store.appliquer_les_arrivees();
    let la = |app: &GlucoseApp, cle: &str| {
        (app.store.project.toutes_les_images()).any(|i| i.src.as_deref() == Some(cle))
    };
    assert!(la(&app, &temoin) && la(&app, &dehors), "ses nœuds sont là");
    image_suivante(&mut app);
    app.sceller_ce_qui_attend();
    image_suivante(&mut app);
    let objets = Arc::clone(&app.disque.objets);
    assert!(!objets.est_scellee(&temoin) && !objets.est_scellee(&dehors));
    let board = app.store.project.active_board_id.clone();
    (app.store).update_image(&board, &dehors, |i| i.x += 50.0);
    image_suivante(&mut app);
    assert!(
        la(&app, &dehors) && matches!(objets.source(&dehors), Some(Source::Dehors(_))),
        "déplacer son nœud ne fait pas entrer le fichier d'ici"
    );
    assert!(objets.lire(&temoin).is_none(), "ni lu");
    assert!(manque(&objets, &temoin), "ses octets s'attendent d'elle");

    let posee = objets.poser_un_fichier(&posee);
    while ordres.try_recv().is_ok() {}
    app.une_lettre_qui_passe(d_alice(demande(&[&temoin, &dehors, &posee], false)));
    let partie = std::iter::from_fn(|| lettre_partie(&ordres, AU_PLUS))
        .find(|(corps, _)| matches!(corps, Corps::Objet { .. }));
    assert!(
        matches!(partie, Some((Corps::Objet { ref cle, .. }, true)) if *cle == posee),
        "la seule qui part est celle d'ici"
    );
}

/// **Une photo d'un rideau fermé ne se demande ni ne se sert** ; la même, posée aussi à la vue de tous, si.
#[test]
fn rideau_284_une_photo_d_un_rideau_ferme_ne_se_dit_a_personne() {
    let photo = |id: &str, cle: &str| {
        let mut i = BoardImage::new(id, 0.0, 0.0, 10.0, 10.0);
        i.src = Some(cle.into());
        i.affiche = Some(format!("affiche-{cle}"));
        i
    };
    let mut p = glucose_core::store::Store::new("x").project;
    let mut ferme = glucose_core::types::Board::new("ici-r1", "Rideau");
    ferme.images = vec![photo("a", "secrete"), photo("b", "commune")];
    let mut dedans = glucose_core::types::Board::new("ici-r1/2", "Dossier");
    dedans.images = vec![photo("c", "au-fond")];
    p.boards[0].images = vec![photo("d", "commune")];
    p.boards.extend([ferme, dedans]);
    let mut tues: Vec<&str> = d_un_rideau_ferme(&p).into_iter().collect();
    tues.sort_unstable();
    let attendu = ["affiche-au-fond", "affiche-secrete", "au-fond", "secrete"];
    assert_eq!(tues, attendu);
}

/// **La même garde, de bout en bout** : quelqu'un la demande par sa clé, et rien ne part ; mon bonjour ne la nomme pas.
#[test]
fn rideau_284_qui_devine_la_cle_ne_recoit_rien() {
    let mut app = GlucoseApp::new();
    let posee = |cle: &str| {
        let mut i = BoardImage::new(cle, 0.0, 0.0, 10.0, 10.0);
        i.src = Some(cle.into());
        i
    };
    let mut ferme = glucose_core::types::Board::new("ici-r1", "Rideau");
    ferme.images = vec![posee(CLE), posee("absente")];
    app.store.project.boards.push(ferme);
    app.disque
        .objets
        .poser(CLE, Source::Memoire(Arc::new(vec![1, 2, 3])));
    let passes = partage(&mut app, ecrivain(), Entree::Dedans);
    let photos = |app: &mut GlucoseApp| {
        app.lancement
            .agents
            .partage
            .as_mut()
            .unwrap()
            .photos
            .dire_bonjour()
    };
    photos(&mut app);
    app.demander_ce_qui_manque();
    assert_eq!(
        lettre_partie(&passes, AU_PLUS),
        Some((demande(&[], true), false)),
        "le bonjour nomme une photo fermée"
    );
    app.une_lettre_qui_passe(d_alice(demande(&[CLE], false)));
    assert_eq!(lettre_partie(&passes, ASSEZ), None, "elle est partie");
    // Posée aussi à la vue de tous, elle part.
    app.store.project.boards[0].images.push(posee(CLE));
    app.une_lettre_qui_passe(d_alice(demande(&[CLE], false)));
    assert!(lettre_partie(&passes, AU_PLUS).is_some(), "aveugle");
}

mod discretes;

const NEUVE: &str = "fichier:d0/e1/image.jpg";

/// **Le nom d'une photo ne part que si elle part entière**, après ses octets, comme eux : la salle le refuse d'un lecteur.
#[test]
fn nom_329_le_nom_part_apres_une_photo_entiere_seulement() {
    let objets = Objets::nouveau();
    objets.poser(NEUVE, Source::Memoire(Arc::new(vec![7])));
    objets.nommer(NEUVE, "plan-facade-v3.jpg");
    objets.nommer("fichier:d0/e2/image.jpg", "sans ses octets.jpg");
    let (expediteur, ordres) = mpsc::sync_channel(8);
    let photos = Photos::lancer(Arc::clone(&objets), expediteur, qui());
    photos.porter(NEUVE.into(), false);
    photos.porter("fichier:d0/e2/image.jpg".into(), true);
    photos.porter(NEUVE.into(), true);
    let parties: Vec<_> = (0..3)
        .filter_map(|_| lettre_partie(&ordres, AU_PLUS))
        .collect();
    let octets = Corps::Objet {
        cle: NEUVE.into(),
        octets: vec![7],
    };
    let nom = Corps::NomDePhoto {
        cle: NEUVE.into(),
        nom: "plan-facade-v3.jpg".into(),
    };
    assert_eq!(
        parties,
        [(octets.clone(), true), (octets, true), (nom, true)]
    );
    assert!(lettre_partie(&ordres, ASSEZ).is_none(), "rien d'autre");
}

/// **Un nom reçu nomme la photo de ce document**, une fois : ni celle d'un autre, ni une déjà nommée, ni par un chemin.
#[test]
fn nom_329_un_nom_recu_nomme_une_photo_d_ici_une_seule_fois() {
    let mut app = app_sans_les_octets();
    let board = app.store.project.active_board_id.clone();
    let mut img = BoardImage::new("neuve", 0.0, 0.0, 10.0, 10.0);
    img.src = Some(NEUVE.into());
    app.store.add_image(&board, img);
    let mut dire = |cle: &str, nom: &str| {
        app.une_lettre_qui_passe(d_alice(Corps::NomDePhoto {
            cle: cle.into(),
            nom: nom.into(),
        }));
        app.disque.objets.noms().retenu(cle).map(str::to_string)
    };
    for mauvais in [
        "",
        "  ",
        "../secret.jpg",
        "C:\\x.jpg",
        "a\nb.jpg",
        &"é".repeat(128),
    ] {
        assert_eq!(dire(NEUVE, mauvais), None, "{mauvais:?}");
    }
    assert_eq!(dire("fichier:d0/e9/image.jpg", "ailleurs.jpg"), None);
    assert_eq!(
        dire(CLE, "collee.png"),
        None,
        "sa clé n'est pas celle d'un fichier"
    );
    assert_eq!(dire(NEUVE, "plan.jpg").as_deref(), Some("plan.jpg"));
    assert_eq!(dire(NEUVE, "autre.jpg").as_deref(), Some("plan.jpg"));
}
