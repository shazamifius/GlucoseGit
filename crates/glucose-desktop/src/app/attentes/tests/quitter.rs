//! 🐞 274 : ce qui attendait dans un document ne touche pas celui qu'on ouvre ensuite. Les deux numérotent leurs nœuds
//! de la même façon : le nœud d'ici porte toujours, dans ces épreuves, le numéro que l'attente visait là-bas.

use super::*;
use crate::dock::organize::{OrganizeState, SortType};
use crate::plateforme::moisson::{Depot, Moisson, Recu};
use crate::plateforme::sources::Apercu;
use glucose_core::types::{Annotation, Project};

fn vide() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    app.lancement.reglages = std::path::PathBuf::new();
    app
}

fn png() -> Recu {
    let mut pixmap = tiny_skia::Pixmap::new(400, 300).expect("pixmap");
    pixmap.fill(tiny_skia::Color::from_rgba8(30, 200, 30, 255));
    Recu::nouveau("vue.png", pixmap.encode_png().expect("png")).expect("un reçu")
}

/// Ouvre un autre document, avec une photo et un texte à lui, sous ces numéros ; rend ce qu'il contient.
fn autre_document(app: &mut GlucoseApp, photo: &str, texte: &str) -> Project {
    let avant = app.store.project.active_board_id.clone();
    app.adopter_un_document_vierge();
    let board = app.store.project.active_board_id.clone();
    assert_eq!(
        board, avant,
        "aveugle : leurs tableaux n'ont pas le même nom"
    );
    let mut img = BoardImage::new(photo, 0.0, 0.0, 400.0, 300.0);
    img.src = Some("à moi".into());
    app.store.add_image(&board, img);
    app.store
        .add_annotation(&board, Annotation::text(texte, 0.0, 400.0, "mes mots"));
    app.store.project.clone()
}

fn livrer(app: &mut GlucoseApp, numero: u64, moisson: Moisson) {
    app.recevoir_le_depot(Depot::Pose {
        numero: Some(numero),
        moisson: moisson.into(),
    });
}

/// **Une adresse collée là-bas ne remplace pas une photo d'ici** quand sa page arrive enfin.
#[test]
fn quitter_274_une_page_en_route_ne_remplace_rien_ici() {
    let mut app = vide();
    let board = app.store.project.active_board_id.clone();
    app.coller_un_texte(&board, (0.0, 0.0), "https://exemple.fr/voyage");
    let numero = app.depot.en_chemin[0].numero;
    let (photo, texte) = (app.ui.pages[0].photo.clone(), app.ui.pages[0].texte.clone());
    let ici = autre_document(&mut app, &photo, &texte);
    assert!(app.depot.en_chemin.is_empty(), "son marqueur s'en va");
    app.ui.current_toast = None;
    let page = Moisson {
        recus: vec![png()],
        page: Some(Apercu {
            adresse: "https://exemple.fr/voyage".into(),
            titre: Some("Un voyage".into()),
            description: None,
            photos: Vec::new(),
        }),
        ..Moisson::default()
    };
    livrer(&mut app, numero, page);
    assert_eq!(app.store.project, ici);
    assert_eq!(app.ui.toast_message(), None, "le lien est resté là-bas");
    assert!(app.ui.pages.is_empty(), "sa barre ne s'offre pas ici");
}

/// **Une image lâchée là-bas ne se pose pas ici**, et le message le dit : elle n'est nulle part.
#[test]
fn quitter_274_une_image_lachee_en_route_ne_se_pose_pas_ici() {
    let mut app = vide();
    app.recevoir_le_depot(Depot::EnChemin {
        numero: 900_001,
        ou: None,
        hote: Some("exemple.fr".into()),
    });
    let ici = autre_document(&mut app, "p", "t");
    let recus = vec![png()];
    livrer(
        &mut app,
        900_001,
        Moisson {
            recus,
            ..Moisson::default()
        },
    );
    assert_eq!(app.store.project, ici);
    let dit = app.ui.toast_message().expect("un message").to_string();
    assert!(dit.contains("rien n'est posé"), "{dit}");
}

/// **L'original d'une copie posée là-bas** ne prend pas la place d'une photo d'ici.
#[test]
fn quitter_274_un_original_en_route_ne_remplace_rien_ici() {
    let mut app = vide();
    let copie = Moisson {
        recus: vec![png()],
        apercu: Some(900_002),
        ..Moisson::default()
    };
    livrer(&mut app, 900_002, copie);
    let photo = app.store.active_board().expect("un tableau").images[0]
        .id
        .clone();
    let ici = autre_document(&mut app, &photo, "t");
    app.recevoir_le_depot(Depot::Ameliore {
        numero: 900_002,
        recu: Some(png()),
    });
    assert_eq!(app.store.project, ici);
}

/// **`Ctrl+X` là-bas, puis un autre document** : la copie part, rien d'ici ne se retire, et rien ne s'y colle.
#[test]
fn quitter_274_ce_qui_se_coupait_ne_retire_rien_ici() {
    let mut app = vide();
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::text("t", 0.0, 0.0, "à couper"));
    app.store.set_selected_annotation_ids(vec!["t".into()]);
    app.copy_selection(true);
    // Un `Ctrl+V` donné pendant que la copie se prépare attend son tour : il visait là-bas, lui aussi.
    assert!(app.coller_un_lot(&app.endroit_sur(&board, (0.0, 0.0))));
    let ici = autre_document(&mut app, "p", "t");
    app.suivre_les_echanges(true);
    app.suivre_les_echanges(true);
    assert_eq!(app.store.project, ici);
    let dit = app.ui.toast_message().expect("un message").to_string();
    assert!(dit.contains("copié"), "elle est au presse-papiers : {dit}");
}

/// **Un collage visait là-bas** : le lot qui se lisait encore ne se pose pas ici.
#[test]
fn quitter_274_un_collage_en_route_ne_se_pose_pas_ici() {
    let mut app = vide();
    let board = app.store.project.active_board_id.clone();
    let mut lot = Project::new("lot");
    let premier = lot.active_board_id.clone();
    let porte = lot.boards.iter_mut().find(|b| b.id == premier);
    porte
        .expect("un tableau")
        .annotations
        .push(Annotation::text("n", 0.0, 0.0, "d'ailleurs"));
    let octets = glucose_core::persist::encode(&lot, &Default::default(), 0);
    app.coller_ces_octets(app.endroit_sur(&board, (0.0, 0.0)), octets.clone());
    let ici = autre_document(&mut app, "p", "t");
    app.suivre_les_echanges(true);
    assert!(!app.echanges.en_cours(), "plus rien ne se colle");
    assert_eq!(app.store.project, ici);
    let dit = app.ui.toast_message().unwrap_or_default();
    assert!(dit.contains("changement de document"), "{dit}");
    app.coller_ces_octets(app.endroit_sur(&board, (0.0, 0.0)), octets);
    app.suivre_les_echanges(true);
    assert_ne!(
        app.store.project, ici,
        "aveugle : ce lot ne se colle jamais"
    );
}

/// **Un rangement par la couleur qui attendait des couleurs** ne range pas les photos d'ici.
#[test]
fn quitter_274_un_rangement_en_attente_s_oublie() {
    let mut app = app_et_noeud_couche();
    app.apply_dock_layout(&OrganizeState {
        sort_by: SortType::Color,
        ..OrganizeState::default()
    });
    assert!(app.attentes.rangement.is_some(), "aveugle : rien n'attend");
    autre_document(&mut app, "i", "t");
    assert!(app.attentes.rangement.is_none());
}

/// **La même adresse collée ici, puis de retour là-bas** : chaque page se pose, celle d'avant seule est perdue. Les numéros
/// retenus sont ceux des téléchargements, qui ne resservent jamais.
#[test]
fn quitter_274_la_meme_adresse_se_pose_encore_ici_et_au_retour() {
    fn page(_: &[String]) -> Result<Moisson, String> {
        Ok(Moisson {
            recus: vec![png()],
            page: Some(Apercu {
                adresse: "https://exemple.fr/voyage".into(),
                titre: Some("Un voyage".into()),
                description: None,
                photos: Vec::new(),
            }),
            ..Moisson::default()
        })
    }
    let mut app = vide();
    app.depot.relances.recherche_de_page = page;
    let board = app.store.project.active_board_id.clone();
    let coller = |app: &mut GlucoseApp| {
        app.coller_un_texte(&board, (0.0, 0.0), "https://exemple.fr/voyage");
    };
    let photos = |app: &GlucoseApp| app.store.active_board().expect("un tableau").images.len();
    let attendre = |app: &mut GlucoseApp| {
        let fin = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !app.depot.en_chemin.is_empty() {
            assert!(std::time::Instant::now() < fin, "rien n'arrive");
            std::thread::sleep(std::time::Duration::from_millis(2));
            app.relever_les_depots();
        }
    };
    coller(&mut app);
    let a = app.store.project.clone();
    app.adopter_un_document_vierge();
    coller(&mut app);
    attendre(&mut app);
    assert_eq!(photos(&app), 1, "la page collée ici s'y pose");
    app.adopter_ce_projet(a);
    app.relever_les_depots();
    assert_eq!(photos(&app), 0, "celle d'avant est perdue, son lien reste");
    coller(&mut app);
    attendre(&mut app);
    assert_eq!(photos(&app), 1, "collée de nouveau, elle se pose");
}
