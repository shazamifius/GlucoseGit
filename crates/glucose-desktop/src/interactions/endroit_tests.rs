//! Ce qui arrive après son geste se pose là où le geste l'a demandé, ou ne se pose pas.

use crate::app::GlucoseApp;
use crate::persist::choix::Demande;
use crate::plateforme::moisson::{Depot, Moisson, Recu};
use crate::ui::question::{Reponse, Suite};
use glucose_core::curtain_model::CurtainOwner;
use glucose_core::types::Annotation;
use std::path::PathBuf;

const ROUGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/donnees/rouge-64x48.mp4");

fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    app
}

fn png() -> Vec<u8> {
    let mut pixmap = tiny_skia::Pixmap::new(3, 2).expect("pixmap");
    pixmap.fill(tiny_skia::Color::from_rgba8(30, 200, 30, 255));
    pixmap.encode_png().expect("png")
}

/// Un fichier image à soi, sous ce nom.
fn fichier(nom: &str) -> PathBuf {
    let dossier = std::env::temp_dir().join(format!("glucose-endroit-{}", std::process::id()));
    std::fs::create_dir_all(&dossier).expect("dossier");
    let chemin = dossier.join(nom);
    std::fs::write(&chemin, png()).expect("fichier");
    chemin
}

/// Combien de nœuds porte ce tableau, membranes exceptées.
fn poses(app: &GlucoseApp, board: &str) -> usize {
    let b = app.store.board(board).expect("le tableau");
    let membranes = |a: &&Annotation| !matches!(a, Annotation::Membrane { .. });
    b.images.len() + b.annotations.iter().filter(membranes).count()
}

fn dit(app: &GlucoseApp) -> String {
    app.ui.toast_message().unwrap_or_default().to_string()
}

fn annoncer(app: &mut GlucoseApp, numero: u64, hote: Option<&str>) {
    app.recevoir_le_depot(Depot::EnChemin {
        numero,
        ou: Some((300.0, 400.0)),
        hote: hote.map(str::to_string),
    });
}

fn livrer(app: &mut GlucoseApp, numero: u64, apercu: Option<u64>) {
    let moisson = Moisson {
        recus: vec![Recu::nouveau("photo.png", png()).expect("un reçu")],
        apercu,
        ..Moisson::default()
    };
    app.recevoir_le_depot(Depot::Pose {
        numero: Some(numero),
        moisson: moisson.into(),
    });
}

/// **Chaque chose qui arrive tard va au tableau de son geste**, et rien sur celui qu'on regarde alors.
#[test]
fn endroit_ce_qui_arrive_tard_va_au_tableau_de_son_geste() {
    type Geste = fn(&mut GlucoseApp) -> Box<dyn FnOnce(&mut GlucoseApp)>;
    let gestes: [(&str, Geste); 5] = [
        ("des fichiers choisis", |app| {
            let demande = Demande::ImporterDesImages(app.endroit((10.0, 20.0)));
            let choisis = vec![fichier("a.png"), fichier("b.png")];
            Box::new(move |app| app.suivre_le_choix(demande, Some(choisis)))
        }),
        ("une image du web", |app| {
            annoncer(app, 1, Some("exemple.fr"));
            Box::new(|app| livrer(app, 1, None))
        }),
        ("un lâcher qu'une application lente sert", |app| {
            annoncer(app, 2, None);
            Box::new(|app| livrer(app, 2, None))
        }),
        ("un lâcher lent, puis son téléchargement", |app| {
            annoncer(app, 3, None);
            Box::new(|app| {
                annoncer(app, 3, Some("exemple.fr"));
                livrer(app, 3, None);
            })
        }),
        ("une adresse partagée", |app| {
            annoncer(app, 4, None);
            Box::new(|app| {
                app.recevoir_le_depot(Depot::Adresse {
                    numero: Some(4),
                    adresse: "https://exemple.fr/page".into(),
                    mots: None,
                    ou: None,
                });
            })
        }),
    ];
    for (nom, geste) in gestes {
        let mut app = app();
        let ici = app.store.active_board_id().to_string();
        let ailleurs = app.store.add_board("ailleurs");
        app.store.set_active_board_id(&ici);
        let arrive = geste(&mut app);
        app.store.set_active_board_id(&ailleurs);
        let t = Annotation::text("t", 0.0, 0.0, "choisi");
        app.store.add_annotation(&ailleurs, t);
        app.store.select_annotation("t".to_string(), false);
        arrive(&mut app);
        let choisis: Vec<_> = app.store.selected_annotation_ids.iter().collect();
        assert_eq!(choisis, ["t"], "{nom} : ce qu'il a choisi le reste");
        assert!(app.store.selected_image_ids.is_empty(), "{nom}");
        assert!(poses(&app, &ici) > 0, "{nom} : posé là où c'était demandé");
        assert_eq!(poses(&app, &ailleurs), 1, "{nom} : rien ici");
        assert_eq!(app.store.active_board_id(), ailleurs, "{nom} : on reste");
        assert!(app.store.undo(), "{nom} : un geste");
        assert_eq!(poses(&app, &ici), 0, "{nom} : un seul Ctrl+Z");
    }
}

/// Posé sur un tableau qu'on ne regarde plus, cela se dit ; sur celui qu'on regarde, rien de plus.
#[test]
fn endroit_pose_ailleurs_se_dit() {
    let mut app = app();
    let ici = app.store.active_board_id().to_string();
    let ailleurs = app.store.add_board("ailleurs");
    app.store.set_active_board_id(&ici);
    let endroit = app.endroit((0.0, 0.0));
    app.deposer_les_fichiers(&[fichier("c.png")], &endroit);
    assert_eq!(dit(&app), "1 élément posé");
    app.store.set_active_board_id(&ailleurs);
    app.deposer_les_fichiers(&[fichier("c.png")], &endroit);
    assert_eq!(dit(&app), "1 élément posé, sur le tableau où tu étais");
}

/// Combien de lettres partent aux autres.
fn partis(app: &mut GlucoseApp) -> usize {
    app.store.partager_les_gestes();
    app.store.prendre_les_sortants().len()
}

/// **Ce qu'on demande dans un rideau à soi y va**, même si on l'a quitté : rien n'en part aux autres.
#[test]
fn endroit_ce_qui_est_demande_dans_un_rideau_y_reste() {
    let mut app = app();
    let porteur = app.store.active_board_id().to_string();
    let m = Annotation::membrane("M", 0.0, 0.0, 400.0, 300.0);
    app.store.add_annotation(&porteur, m);
    assert!(app.store.partager_ce_canevas("a1"), "partagé");
    let moi = CurtainOwner {
        id: "moi".into(),
        name: "moi".into(),
        color: "#112233".into(),
    };
    let rideau = app.store.creer_un_rideau("M", moi, 1).expect("un rideau");
    app.store.set_active_board_id(&rideau);
    let endroit = app.endroit((10.0, 10.0));
    annoncer(&mut app, 5, Some("exemple.fr"));
    app.store.set_active_board_id(&porteur);
    partis(&mut app);

    app.deposer_les_fichiers(&[fichier("d.png")], &endroit);
    livrer(&mut app, 5, None);
    assert_eq!(poses(&app, &rideau), 2);
    assert_eq!(poses(&app, &porteur), 0);
    assert_eq!(partis(&mut app), 0, "rien ne part");
    // Le témoin : la même chose, demandée sur le tableau partagé, part.
    let endroit = app.endroit((10.0, 10.0));
    app.deposer_les_fichiers(&[fichier("d.png")], &endroit);
    assert_eq!(partis(&mut app), 1, "aveugle");
}

/// **La place n'existe plus : rien ne se pose, nulle part, et cela se dit.**
#[test]
fn endroit_perdu_rien_ne_se_pose() {
    type Perte = fn(&mut GlucoseApp, &str);
    let pertes: [(&str, Perte); 4] = [
        ("Le tableau", |app, ici| {
            app.store.try_remove_board(ici).expect("retiré");
        }),
        ("La membrane", |app, ici| {
            app.store.remove_annotations(ici, &["M"]);
        }),
        ("changement de document", |app, _| {
            app.oublier_ce_qui_attendait();
        }),
        ("ne fait que regarder", |app, _| {
            assert!(app.store.partager_ce_canevas("a1"));
            app.store.partage.as_mut().expect("partagé").ecrivain = false;
        }),
    ];
    for (raison, perdre) in pertes {
        let mut app = app();
        let ailleurs = app.store.active_board_id().to_string();
        let ici = app.store.add_board("ici");
        app.store.set_active_board_id(&ici);
        let m = Annotation::membrane("M", -500.0, -500.0, 5000.0, 5000.0);
        app.store.add_annotation(&ici, m);
        let endroit = app.endroit((10.0, 10.0));
        annoncer(&mut app, 6, Some("exemple.fr"));
        app.store.set_active_board_id(&ailleurs);
        perdre(&mut app, &ici);
        let avant = app.store.project.clone();

        app.deposer_les_fichiers(&[fichier("e.png")], &endroit);
        assert!(dit(&app).contains(raison), "{raison} : {}", dit(&app));
        app.ui.current_toast = None;
        livrer(&mut app, 6, Some(6));
        assert!(dit(&app).contains("rien n'est posé"), "{raison} : l'image");
        assert_eq!(app.store.project, avant, "{raison} : rien n'a changé");
        assert!(app.marqueurs_d_arrivee().is_empty());
    }
}

/// **Une membrane déplacée entre-temps emporte l'endroit** ; un point libre, lui, ne bouge pas.
#[test]
fn endroit_suit_sa_membrane() {
    let mut app = app();
    let ici = app.store.active_board_id().to_string();
    for (id, x) in [("M", 0.0), ("N", 1000.0)] {
        let m = Annotation::membrane(id, x, 0.0, 800.0, 800.0);
        app.store.add_annotation(&ici, m);
    }
    let dedans = app.endroit((10.0, 20.0));
    let libre = app.endroit((900.0, 20.0));
    app.store
        .update_annotation(&ici, "M", |a| a.translate(-300.0, 50.0));
    let place = |e| app.rejoindre(e).map(|(_, point)| point);
    assert_eq!(place(&dedans), Ok((-290.0, 70.0)));
    assert_eq!(place(&libre), Ok((900.0, 20.0)));
}

/// **Un marqueur ne se montre que sur le tableau où l'image se posera**, et seulement si l'on télécharge.
#[test]
fn endroit_un_marqueur_reste_sur_son_tableau() {
    let mut app = app();
    let ici = app.store.active_board_id().to_string();
    let ailleurs = app.store.add_board("ailleurs");
    app.store.set_active_board_id(&ici);
    annoncer(&mut app, 7, None);
    assert!(app.marqueurs_d_arrivee().is_empty(), "une simple lecture");
    annoncer(&mut app, 7, Some("exemple.fr"));
    assert_eq!(app.marqueurs_d_arrivee().len(), 1);
    app.store.set_active_board_id(&ailleurs);
    assert!(app.marqueurs_d_arrivee().is_empty(), "pas ici");
}

/// **L'original remplace sa copie sur le tableau où elle s'est posée**, qu'on le regarde ou non.
#[test]
fn endroit_l_original_retrouve_sa_copie() {
    let mut app = app();
    let ici = app.store.active_board_id().to_string();
    let ailleurs = app.store.add_board("ailleurs");
    app.store.set_active_board_id(&ici);
    annoncer(&mut app, 8, Some("exemple.fr"));
    app.store.set_active_board_id(&ailleurs);
    livrer(&mut app, 8, Some(8));
    let source = |app: &GlucoseApp| app.store.board(&ici).expect("là").images[0].src.clone();
    let copie = source(&app);
    app.recevoir_le_depot(Depot::Ameliore {
        numero: 8,
        recu: Recu::nouveau("grande.png", png()),
    });
    assert_ne!(source(&app), copie, "l'original a pris sa place");
}

/// **Une vidéo se pose où elle a été lâchée**, même si l'on répond à sa question depuis un autre tableau.
#[test]
fn endroit_une_video_attend_sa_reponse_a_sa_place() {
    if !crate::renderer::video::epreuves::present() {
        return;
    }
    let mut app = app();
    let ici = app.store.active_board_id().to_string();
    let ailleurs = app.store.add_board("ailleurs");
    let encore = app.store.add_board("encore");
    for board in [&ici, &encore] {
        app.store.set_active_board_id(board);
        app.drop_files(&[PathBuf::from(ROUGE)]);
    }
    app.store.set_active_board_id(&ailleurs);
    let Some((_, Suite::Videos { poses: videos })) = app.ui.question.take() else {
        panic!("sa question");
    };
    app.store.try_remove_board(&encore).expect("retiré");
    app.repondre_aux_videos(&videos, Reponse::Non);
    assert_eq!(poses(&app, &ici), 1);
    assert_eq!(poses(&app, &ailleurs), 0);
    assert!(dit(&app).contains("Le tableau"), "l'autre se dit perdue");
}

/// **Des images rangées dans leur membrane, posées sur un tableau qu'on ne regarde plus**, ne touchent pas à ce qui
/// est choisi ici ; sur celui qu'on regarde, leur membrane se choisit.
#[test]
fn endroit_un_ensemble_ne_se_choisit_que_sur_son_tableau() {
    for ici_regarde in [true, false] {
        let mut app = app();
        let ailleurs = app.store.active_board_id().to_string();
        let t = Annotation::text("t", 0.0, 0.0, "choisi");
        app.store.add_annotation(&ailleurs, t);
        let ici = app.store.add_board("ici");
        app.store.set_active_board_id(&ici);
        annoncer(&mut app, 9, Some("exemple.fr"));
        if !ici_regarde {
            app.store.set_active_board_id(&ailleurs);
            app.store.select_annotation("t".to_string(), false);
        }
        let recu = || Recu::nouveau("photo.png", png()).expect("un reçu");
        let moisson = Moisson {
            recus: vec![recu(), recu()],
            ensemble: Some("Un tableau".into()),
            ..Moisson::default()
        };
        app.recevoir_le_depot(Depot::Pose {
            numero: Some(9),
            moisson: moisson.into(),
        });
        assert_eq!(app.store.board(&ici).expect("là").images.len(), 2);
        let choisis: Vec<String> = app.store.selected_annotation_ids.iter().cloned().collect();
        assert_eq!(choisis.len(), 1);
        assert_eq!(choisis[0] == "t", !ici_regarde, "{choisis:?}");
    }
}

/// **Une copie reçue dont la place est perdue se retire** : rien ne la désignera.
#[test]
fn endroit_perdu_la_copie_recue_se_retire() {
    let recue = fichier("recues-f.png");
    let mut app = app();
    app.depot.recues = recue.parent().map(|d| d.join("recues"));
    let dossier = app.depot.recues.clone().expect("le dossier");
    std::fs::create_dir_all(&dossier).expect("dossier");
    let (posee, perdue, quittee) = (dossier.join("1"), dossier.join("2"), dossier.join("3"));
    for copie in [&posee, &perdue, &quittee] {
        std::fs::copy(&recue, copie).expect("une copie");
    }
    let ici = app.store.add_board("ici");
    let endroit = app.endroit_sur(&ici, (0.0, 0.0));
    app.deposer_les_fichiers(std::slice::from_ref(&posee), &endroit);
    app.store.try_remove_board(&ici).expect("retiré");
    app.deposer_les_fichiers(std::slice::from_ref(&perdue), &endroit);
    annoncer(&mut app, 10, None);
    app.oublier_ce_qui_attendait();
    let moisson = Moisson {
        chemins: vec![quittee.clone()],
        ..Moisson::default()
    };
    app.poser_le_depot(Some(10), &moisson);
    assert!(posee.exists(), "posée, elle reste");
    assert!(!perdue.exists() && !quittee.exists(), "les autres partent");
}

/// Un lâcher qui n'apportait rien ne dit rien, même si l'on a changé de document.
#[test]
fn endroit_un_lacher_vide_se_tait() {
    let mut app = app();
    app.ui.current_toast = None;
    for quitter in [false, true] {
        annoncer(&mut app, 11, None);
        if quitter {
            app.oublier_ce_qui_attendait();
        }
        app.poser_le_depot(Some(11), &Moisson::default());
        assert_eq!(dit(&app), "");
        assert!(app.depot.en_chemin.is_empty(), "l'annonce est close");
    }
}
