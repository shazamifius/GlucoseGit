//! Ce que la miniature montre, et ce qu'elle refuse de lire.

use super::*;
use crate::epreuve::Dossier;
use glucose_core::persist;
use glucose_core::types::{Annotation, AssetStore, Board, BoardImage};
use std::path::PathBuf;

const ROUGE: [u8; 4] = [220, 20, 20, 255];

/// Une photo unie, en PNG.
fn photo((l, h): (u32, u32)) -> Vec<u8> {
    let pixels: Vec<u8> = ROUGE.repeat((l * h) as usize);
    crate::renderer::atelier::encoder_en_png(&pixels, (l, h)).expect("un PNG")
}

fn noeud(id: &str, cle: &str) -> BoardImage {
    let mut img = BoardImage::new(id, 0.0, 0.0, 400.0, 200.0);
    img.src = Some(cle.into());
    img
}

/// Un document d'un tableau, ses photos et ce qu'il porte.
fn document(d: &Path, images: Vec<BoardImage>, porte: &[(&str, Vec<u8>)]) -> PathBuf {
    let mut projet = Project::new("essai");
    projet.boards[0].images = images;
    ecrire(d, &projet, porte)
}

fn ecrire(d: &Path, projet: &Project, porte: &[(&str, Vec<u8>)]) -> PathBuf {
    let mut objets = AssetStore::new();
    for (cle, octets) in porte {
        objets.insert(*cle, octets.clone());
    }
    let chemin = d.join("essai.glucose");
    std::fs::write(&chemin, persist::encode(projet, &objets, 0)).expect("écrit");
    chemin
}

fn a_temps() -> Instant {
    Instant::now() + Duration::from_secs(60)
}

/// La miniature décodée, et la couleur de son centre.
fn centre(png: &[u8]) -> ((u32, u32), [u8; 3]) {
    let image = image::load_from_memory(png).expect("un PNG").to_rgb8();
    let taille = image.dimensions();
    (taille, image.get_pixel(taille.0 / 2, taille.1 / 2).0)
}

fn est_rouge([r, v, b]: [u8; 3]) -> bool {
    r > 180 && v < 60 && b < 60
}

#[test]
fn miniature_518_une_photo_du_document_se_voit_dans_le_carre_demande() {
    let d = Dossier::nouveau("miniature");
    let doc = document(
        &d,
        vec![noeud("i", "a.png")],
        &[("a.png", photo((800, 400)))],
    );
    let ((l, h), couleur) = centre(&dessiner(&doc, 128, a_temps()).expect("une image"));
    assert_eq!(
        (l, h),
        (128, 64),
        "le tableau entier, ses proportions gardées"
    );
    assert!(est_rouge(couleur), "{couleur:?}");
}

#[test]
fn miniature_518_un_fichier_du_disque_ne_se_lit_jamais() {
    let d = Dossier::nouveau("miniature");
    let dehors = d.join("dehors.png");
    std::fs::write(&dehors, photo((800, 400))).expect("écrit");
    let cle = dehors.to_string_lossy();
    let doc = document(&d, vec![noeud("i", &cle)], &[]);
    let (_, couleur) = centre(&dessiner(&doc, 128, a_temps()).expect("son cadre se dessine"));
    assert!(!est_rouge(couleur), "le fichier voisin a été ouvert");
}

#[test]
fn miniature_518_une_video_montre_son_affiche() {
    let d = Dossier::nouveau("miniature");
    let video = include_bytes!("../../../tests/donnees/rouge-64x48.mp4").to_vec();
    let porte = [("v.mp4", video), ("affiche", photo((80, 40)))];
    let sans = document(&d, vec![noeud("i", "v.mp4")], &porte);
    let (_, couleur) = centre(&dessiner(&sans, 128, a_temps()).expect("son cadre"));
    assert!(!est_rouge(couleur), "la vidéo a été décodée");
    let mut avec = noeud("i", "v.mp4");
    avec.affiche = Some("affiche".into());
    let doc = document(&d, vec![avec], &porte);
    let (_, couleur) = centre(&dessiner(&doc, 128, a_temps()).expect("son affiche"));
    assert!(est_rouge(couleur), "{couleur:?}");
}

#[test]
fn miniature_518_une_photo_en_retard_laisse_son_cadre() {
    let d = Dossier::nouveau("miniature");
    let doc = document(
        &d,
        vec![noeud("i", "a.png")],
        &[("a.png", photo((800, 400)))],
    );
    let passee = Instant::now();
    let (taille, couleur) = centre(&dessiner(&doc, 128, passee).expect("une image quand même"));
    assert_eq!(taille, (128, 64));
    assert!(!est_rouge(couleur));
}

#[test]
fn miniature_518_ce_qui_ne_se_lit_pas_n_a_pas_d_image() {
    let d = Dossier::nouveau("miniature");
    let bon = document(&d, vec![noeud("i", "a.png")], &[("a.png", photo((80, 40)))]);
    let octets = std::fs::read(&bon).expect("lu");
    let abime = d.join("abime.glucose");
    for (nom, contenu) in [
        ("vide", Vec::new()),
        ("coupé", octets[..octets.len() / 4].to_vec()),
        ("autre chose", b"%PDF-1.7 rien de Glucose".to_vec()),
        // Un en-tête qu'aucune version d'ici ne connaît : un document trop récent, ou chiffré.
        (
            "trop récent",
            [&octets[..8], &[0xff; 8], &octets[16..]].concat(),
        ),
    ] {
        std::fs::write(&abime, contenu).expect("écrit");
        assert_eq!(dessiner(&abime, 128, a_temps()), None, "{nom}");
    }
    assert_eq!(dessiner(&d, 128, a_temps()), None, "un dossier");
    let rien = document(&d, Vec::new(), &[]);
    assert_eq!(dessiner(&rien, 128, a_temps()), None, "un tableau vide");
}

#[test]
fn miniature_518_le_tableau_regarde_en_dernier_sinon_le_premier_qui_montre_quelque_chose() {
    let d = Dossier::nouveau("miniature");
    let mut projet = Project::new("essai");
    let mut long = Board::new("long", "Long");
    long.annotations = vec![
        Annotation::text("a", 0.0, 0.0, "un"),
        Annotation::text("b", 4000.0, 0.0, "deux"),
    ];
    projet.boards[0].images = vec![noeud("i", "a.png")];
    projet.boards.push(long);
    projet.boards.push(Board::new("vide", "Vide"));
    let taille = |actif: &str| {
        let mut p = projet.clone();
        p.active_board_id = actif.into();
        let doc = ecrire(&d, &p, &[("a.png", photo((80, 40)))]);
        centre(&dessiner(&doc, 128, a_temps()).expect("une image")).0
    };
    assert!(taille("long").1 < 40, "le tableau tout en longueur");
    assert_eq!(taille("vide"), (128, 64), "le premier, où est la photo");
}

/// Un rideau personnel qui a perdu sa membrane est un onglet, et n'est toujours pas à montrer (🐞 387).
#[test]
fn miniature_387_un_rideau_sans_porte_ne_se_montre_pas() {
    let d = Dossier::nouveau("miniature");
    let mut projet = Project::new("essai");
    let mut rideau = Board::new("ici-a-1", "Rideau");
    rideau.images = vec![noeud("i", "a.png")];
    projet.boards.push(rideau);
    projet.active_board_id = "ici-a-1".into();
    let doc = ecrire(&d, &projet, &[("a.png", photo((80, 40)))]);
    assert_eq!(dessiner(&doc, 128, a_temps()), None);
}

#[test]
fn miniature_518_un_petit_tableau_ne_se_grossit_pas() {
    let d = Dossier::nouveau("miniature");
    let mut petite = noeud("i", "a.png");
    (petite.width, petite.height) = (60.0, 30.0);
    let doc = document(&d, vec![petite], &[("a.png", photo((60, 30)))]);
    let (taille, _) = centre(&dessiner(&doc, 512, a_temps()).expect("une image"));
    assert_eq!(taille, (60, 30));
}

#[test]
fn miniature_518_un_document_de_tauri_montre_les_photos_qu_il_porte() {
    let d = Dossier::nouveau("miniature");
    let base64 = glucose_core::encodage::base64_ecrire(&photo((80, 40)));
    let image = |id: &str, x: u32, src: &str| {
        format!(
            r#"{{"id":"{id}","x":{x},"y":100,"width":400,"height":200,"rotation":0,"locked":false,
            "tags":[],"originalWidth":80,"originalHeight":40,"src":"{src}"}}"#
        )
    };
    let json = format!(
        r#"{{"version":"1.0.0","name":"Essai","activeBoardId":"b1","createdAt":1,"updatedAt":2,
        "presets":[],"domains":[],"boards":[{{"id":"b1","name":"P","createdAt":4,"updatedAt":5,
        "viewport":{{"x":0,"y":0,"scale":1}},"bookmarks":{{}},"panels":[],"zones":[],"folders":[],
        "images":[{}],"annotations":[]}}]}}"#,
        image("i1", 200, &format!("data:image/png;base64,{base64}"))
    );
    let chemin = d.join("tauri.glucose");
    std::fs::write(&chemin, json).expect("écrit");
    let (_, couleur) = centre(&dessiner(&chemin, 128, a_temps()).expect("une image"));
    assert!(est_rouge(couleur), "{couleur:?}");
}

/// Ses lueurs débordent de ses notes : la marge se prend sur le carré, jamais sur le contenu.
#[test]
fn miniature_518_les_lueurs_tiennent_dans_le_carre() {
    let mut store = Store::new(String::new());
    let tableau = store.active_board_id().to_owned();
    store.add_annotation(&tableau, Annotation::text("a", 0.0, 0.0, "une note"));
    store.add_annotation(&tableau, Annotation::text("b", 900.0, 0.0, "une autre"));
    let scene = Scene::reduite(store, 128).expect("une scène");
    let (l, h) = scene.taille_a(scene.vue.scale);
    // Un pixel de plus, au pire : l'arrondi.
    assert!(l <= 129 && h <= 129, "{l} × {h}");
}
