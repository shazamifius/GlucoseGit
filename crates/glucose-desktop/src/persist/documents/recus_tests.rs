//! Un `.glucose` partagé vers Glucose, du descripteur d'Android au document ouvert.

use super::*;
use crate::plateforme::moisson::Depot;
use crate::plateforme::partage::{router, Partage, Route};
use glucose_core::types::Annotation;

struct Bac(PathBuf);

impl Drop for Bac {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Glucose dans son dossier, au téléphone ou au bureau, avec un travail sans nom.
fn glucose(nom: &str, au_telephone: bool) -> (Bac, GlucoseApp) {
    let d = std::env::temp_dir().join(format!("glucose-recus-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("un dossier d'épreuve");
    let mut app = GlucoseApp::new();
    app.habiter(&d);
    app.ui.documents_ranges = au_telephone;
    ecrire(&mut app, "ici", "mon travail d'ici");
    (Bac(d), app)
}

fn ecrire(app: &mut GlucoseApp, id: &str, texte: &str) {
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::text(id, 0.0, 0.0, texte));
    app.consigner();
}

/// Les octets d'un vrai document, écrit par Glucose.
fn un_document(bac: &Bac) -> Vec<u8> {
    let chemin = bac.0.join("source.glucose");
    let mut app = GlucoseApp::new();
    app.habiter(&bac.0.join("ailleurs"));
    ecrire(&mut app, "venu", "écrit sur l'ordinateur");
    app.save_to(chemin.clone());
    assert!(!app.is_dirty(), "le document d'épreuve est écrit");
    drop(app);
    std::fs::read(chemin).expect("le document d'épreuve")
}

/// Ce que l'autre application partage, par le vrai chemin : lu, copié, puis posé.
fn partager(app: &mut GlucoseApp, bac: &Bac, fichiers: &[(&str, &[u8])]) {
    let mut partage = Partage::default();
    for (nom, octets) in fichiers {
        let ouvert = Some((std::io::Cursor::new(octets.to_vec()), 0, None));
        partage.ajouter_dans(ouvert, Some(nom), Some(&bac.0.join("recus")));
    }
    let Route::Poser(moisson) = router(partage) else {
        panic!("des fichiers se posent");
    };
    app.recevoir_le_depot(Depot::Pose {
        numero: None,
        moisson: moisson.into(),
    });
}

fn textes(app: &GlucoseApp) -> usize {
    app.store.project.boards[0].annotations.len()
}

fn ranges(bac: &Bac) -> Vec<String> {
    let mut noms: Vec<String> = (super::super::les_documents(&bac.0.join("documents")).iter())
        .map(|p| nom_de(p))
        .collect();
    noms.sort();
    noms
}

#[test]
fn arrive_1_un_document_partage_se_range_puis_s_ouvre() {
    let (bac, mut app) = glucose("ouvrir", true);
    let avant = textes(&app);
    partager(&mut app, &bac, &[("Carnet.glucose", &un_document(&bac))]);
    assert_eq!(ranges(&bac), ["Carnet"], "rangé avant toute réponse");
    assert_eq!(textes(&app), avant, "rien ne se pose sur le canevas");
    assert!(matches!(app.ui.question, Some((_, Suite::OuvrirLeRecu(_)))));
    crate::interactions::question::tests::entree_n_y_fait_rien(&mut app);
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert_eq!(
        app.project_path,
        Some(bac.0.join("documents/Carnet.glucose"))
    );
    let dit = app.ui.current_toast.as_ref().map(|t| t.message.clone());
    assert!(dit.is_some_and(|d| d.contains("« Carnet » ouvert")));
    let lu = format!("{:?}", app.store.project.boards[0].annotations);
    assert!(lu.contains("écrit sur l'ordinateur"), "{lu}");
    assert_eq!(
        ranges(&bac),
        ["Carnet", "mon travail d'ici"],
        "le travail d'ici est gardé"
    );
}

#[test]
fn arrive_2_un_nom_pris_ne_s_ecrase_pas() {
    let (bac, mut app) = glucose("pris", true);
    let document = un_document(&bac);
    std::fs::create_dir_all(bac.0.join("documents")).unwrap();
    let mien = bac.0.join("documents/Carnet.glucose");
    std::fs::write(&mien, b"le mien").unwrap();
    partager(&mut app, &bac, &[("Carnet.glucose", &document)]);
    app.repondre_a_la_question(Some(Reponse::Annuler));
    assert_eq!(std::fs::read(&mien).unwrap(), b"le mien");
    assert_eq!(ranges(&bac), ["Carnet", "Carnet 2"]);
    assert!(app.project_path.is_none(), "plus tard : rien ne s'ouvre");
}

#[test]
fn arrive_3_plusieurs_se_montrent_dans_la_liste_et_le_reste_se_pose() {
    let (bac, mut app) = glucose("plusieurs", true);
    let document = un_document(&bac);
    let lot: [(&str, &[u8]); 3] = [
        ("A.glucose", &document),
        ("B.GLUCOSE", &document),
        ("note.md", b"une note"),
    ];
    partager(&mut app, &bac, &lot);
    assert_eq!(ranges(&bac), ["A", "B"]);
    assert!(matches!(app.ui.question, Some((_, Suite::Palette(_)))));
    let pose = format!("{:?}", app.store.project.boards[0]);
    assert!(pose.contains("une note"), "{pose}");
}

#[test]
fn arrive_4_une_question_deja_posee_garde_l_ecran() {
    let (bac, mut app) = glucose("question", true);
    app.demander(Question::default(), Suite::Telemetrie);
    partager(&mut app, &bac, &[("Carnet.glucose", &un_document(&bac))]);
    assert!(matches!(app.ui.question, Some((_, Suite::Telemetrie))));
    let dit = app.ui.current_toast.as_ref().map(|t| t.message.clone());
    assert!(dit.is_some_and(|d| d.contains("Carnet")));
    assert_eq!(ranges(&bac), ["Carnet"]);
}

#[test]
fn arrive_5_au_bureau_rien_ne_se_range() {
    let (bac, mut app) = glucose("bureau", false);
    partager(&mut app, &bac, &[("Carnet.glucose", &un_document(&bac))]);
    assert!(ranges(&bac).is_empty());
    assert!(app.ui.question.is_none());
}

/// Un document coupé en route, et une note qui n'a du document que le nom : Glucose le dit, ce qui est ouvert le reste.
#[test]
fn arrive_6_un_document_illisible_se_dit_et_rien_ne_se_ferme() {
    let (bac, mut app) = glucose("illisible", true);
    let entier = un_document(&bac);
    let abimes: [(&str, &[u8]); 2] = [
        ("Coupe.glucose", &entier[..entier.len() / 3]),
        ("Faux.glucose", b"une simple note"),
    ];
    for (nom, octets) in abimes {
        let avant = format!("{:?}", app.store.project);
        partager(&mut app, &bac, &[(nom, octets)]);
        app.ui.current_toast = None;
        app.repondre_a_la_question(Some(Reponse::Oui));
        assert_eq!(format!("{:?}", app.store.project), avant, "{nom}");
        let dit = app.ui.current_toast.as_ref().map(|t| t.message.clone());
        let nu = nom.trim_end_matches(".glucose");
        assert!(dit.as_ref().is_some_and(|d| d.contains(nu)), "{dit:?}");
        let la_bas = |d: &String| d.contains("pas touché à l'original");
        assert!(dit.as_ref().is_some_and(la_bas), "{dit:?}");
    }
}

/// Ce qui se lit, puis casse au milieu : le disque plein, ou l'application d'en face qui s'arrête.
struct CoupeAuMilieu(std::io::Cursor<Vec<u8>>);

impl std::io::Read for CoupeAuMilieu {
    fn read(&mut self, place: &mut [u8]) -> std::io::Result<usize> {
        match self.0.read(place)? {
            0 => Err(ErrorKind::StorageFull.into()),
            n => Ok(n),
        }
    }
}

impl std::io::Seek for CoupeAuMilieu {
    fn seek(&mut self, ou: std::io::SeekFrom) -> std::io::Result<u64> {
        self.0.seek(ou)
    }
}

#[test]
fn arrive_7_une_copie_coupee_ne_laisse_rien_a_moitie() {
    let (bac, _app) = glucose("coupee", true);
    let recus = bac.0.join("recus");
    let mut partage = Partage::default();
    let ouvert = CoupeAuMilieu(std::io::Cursor::new(un_document(&bac)));
    partage.ajouter_dans(
        Some((ouvert, 0, None)),
        Some("Carnet.glucose"),
        Some(&recus),
    );
    if let Route::Poser(moisson) = router(partage) {
        assert!(moisson.chemins.is_empty(), "rien d'entier n'est arrivé");
    }
    let restes = std::fs::read_dir(&recus).map_or(0, Iterator::count);
    assert_eq!(restes, 0, "aucun morceau ne reste");
}

/// Ouvre ce document, et rend ce que Glucose en dit.
fn dit_en_ouvrant(app: &mut GlucoseApp, chemin: &Path) -> String {
    app.ui.current_toast = None;
    app.open_from(chemin.to_path_buf());
    let dit = app.ui.current_toast.take().map(|t| t.message);
    dit.expect("une ouverture parle")
}

/// 🐞 332 : au téléphone, personne n'ouvre le dossier privé de Glucose — un chemin y enverrait pour rien.
#[test]
fn arrive_8_un_document_abime_dit_ce_qu_on_peut_faire() {
    let (bac, mut app) = glucose("abime", true);
    let entier = un_document(&bac);
    let coupe = &entier[..entier.len() - 3];
    partager(&mut app, &bac, &[("Carnet.glucose", coupe)]);
    app.ui.current_toast = None;
    app.repondre_a_la_question(Some(Reponse::Oui));
    let dit = app.ui.current_toast.take().expect("il le dit").message;
    let prive = bac.0.display().to_string();
    assert!(dit.contains("mise de côté"), "{dit}");
    assert!(!dit.contains(&prive), "{dit}");
    assert!(dit.contains("pas touché à l'original"), "{dit}");

    // Ouvert une fois, il est à lui : ce qui s'y abîme ensuite n'est plus entier ailleurs.
    let ici = bac.0.join("documents/Carnet.glucose");
    assert!(app.fermer_le_document());
    let octets = std::fs::read(&ici).unwrap();
    std::fs::write(&ici, &octets[..octets.len() - 3]).unwrap();
    let dit = dit_en_ouvrant(&mut app, &ici);
    assert!(dit.contains("mise de côté"), "{dit}");
    assert!(!dit.contains("l'original"), "{dit}");
}

/// Au bureau, le même document dit où est ce qu'il a mis de côté : là, le chemin s'ouvre.
#[test]
fn arrive_9_au_bureau_le_chemin_se_dit() {
    let (bac, mut app) = glucose("abime-bureau", false);
    let entier = un_document(&bac);
    let ici = bac.0.join("Carnet.glucose");
    std::fs::write(&ici, &entier[..entier.len() - 3]).unwrap();
    let dit = dit_en_ouvrant(&mut app, &ici);
    assert!(dit.contains(&bac.0.display().to_string()), "{dit}");
    assert!(!dit.contains("l'original"), "{dit}");
}

/// Un document reçu entier ne parle pas d'original : rien n'y manque.
#[test]
fn arrive_10_un_document_entier_ne_dit_rien_de_plus() {
    let (bac, mut app) = glucose("entier", true);
    partager(&mut app, &bac, &[("Carnet.glucose", &un_document(&bac))]);
    app.ui.current_toast = None;
    app.repondre_a_la_question(Some(Reponse::Oui));
    let dit = app.ui.current_toast.take().expect("il le dit").message;
    assert!(!dit.contains("l'original"), "{dit}");
}
