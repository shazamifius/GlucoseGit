//! Ce que garantissent les documents du téléphone (DOCUMENTS-1).

use super::*;
use glucose_core::types::Annotation;

/// Un dossier à soi, effacé à la fin.
struct Bac(PathBuf);

impl Bac {
    fn neuf(nom: &str) -> Self {
        let d =
            std::env::temp_dir().join(format!("glucose-documents-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("un dossier d'épreuve");
        Self(d)
    }
}

impl Drop for Bac {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// **Le premier nom libre** : « Courses », puis le suivant que personne ne porte.
#[test]
fn test_le_premier_nom_libre() {
    let bac = Bac::neuf("noms");
    let noms = || noms_libres(&bac.0, "Courses");
    assert_eq!(noms().next(), Some(bac.0.join("Courses.glucose")));
    std::fs::write(bac.0.join("Courses.glucose"), b"x").expect("écrire");
    std::fs::write(bac.0.join("Courses 3.glucose"), b"x").expect("écrire");
    let premiers: Vec<_> = noms().take(2).collect();
    let attendus = ["Courses 2.glucose", "Courses 4.glucose"].map(|n| bac.0.join(n));
    assert_eq!(premiers, attendus);
}

/// Glucose au téléphone, habitant ce dossier, avec un texte posé et jamais enregistré.
fn telephone(bac: &Bac) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.habiter(&bac.0);
    app.ui.documents_ranges = true;
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::text("t1", 0.0, 0.0, "à garder"));
    app.consigner();
    assert!(app.is_dirty(), "un travail sans nom, jamais enregistré");
    app
}

/// **Au téléphone, « Nouveau document » ne demande rien et ne perd rien** : le travail sans
/// nom se range sous « à garder », puis le document vierge le remplace. Avant, la question
/// répondait « annuler » et rien ne se passait.
#[test]
fn test_au_telephone_le_travail_sans_nom_se_range_sous_un_nom_libre() {
    let bac = Bac::neuf("ranger");
    let mut app = telephone(&bac);
    app.nouveau_document();
    let range = bac.0.join("documents").join("à garder.glucose");
    assert!(range.exists(), "le travail est rangé, sous un nom libre");
    assert!(app.ui.question.is_none(), "rien ne s'est demandé");
    assert!(
        app.project_path.is_none(),
        "le document courant est le vierge"
    );
    let board = app.store.active_board().expect("un tableau");
    assert!(board.annotations.is_empty(), "et il est vierge");

    // Rouvert, le document rangé porte le texte.
    app.open_from(range);
    let board = app.store.active_board().expect("un tableau");
    assert!(
        board.annotations.iter().any(|a| a.id() == "t1"),
        "le texte est dans le document rangé"
    );
}

/// **Un document propre, lui, pose la question de NOUVEAU-1** — dessinée au téléphone ; et
/// « Annuler » ne change rien.
#[test]
fn test_un_document_propre_demande_avant_d_en_creer_un() {
    let bac = Bac::neuf("question");
    let mut app = GlucoseApp::new();
    app.habiter(&bac.0);
    app.ui.documents_ranges = true;
    app.nouveau_document();
    assert!(
        matches!(
            app.ui.question,
            Some((_, crate::ui::question::Suite::NouveauDocument))
        ),
        "la question est posée"
    );
}

/// **La liste du téléphone** : les documents rangés, du plus récent au plus ancien ; un
/// toucher sur un nom range le travail en cours et ouvre celui-là — rien ne se perd en route.
#[test]
fn test_la_liste_du_telephone_rouvre_un_document_range() {
    use crate::ui::question::{placer, Reponse, Suite};
    let bac = Bac::neuf("liste");
    let mut app = telephone(&bac);
    app.nouveau_document();
    // Un second travail, sans nom lui aussi.
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::text("t2", 0.0, 0.0, "le second"));
    app.consigner();

    app.choisir_un_document();
    let Some((question, Suite::Palette(etat))) = app.ui.question.clone() else {
        panic!("la liste est posée");
    };
    let chemins: Vec<_> = etat.documents.iter().map(|d| d.chemin.clone()).collect();
    assert_eq!(
        chemins,
        vec![bac.0.join("documents").join("à garder.glucose")]
    );
    assert_eq!(question.choix[0].0, "à garder", "nommé sans son extension");

    let (w, h) = app.taille_de_la_fenetre();
    let placee = placer(
        &question,
        &app.renderer.typography,
        (w, h),
        app.ui.scale_factor,
    );
    let ((x, y, bw, bh), _, _) = placee
        .boutons
        .iter()
        .find(|(_, _, r)| *r == Reponse::Choix(0))
        .expect("à garder")
        .clone();
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(
        f64::from(x + bw / 2.0),
        f64::from(y + bh / 2.0),
    ));
    app.handle_mouse_down(winit::event::MouseButton::Left, w, h);
    app.handle_mouse_up(winit::event::MouseButton::Left);

    assert!(app.ui.question.is_none(), "répondue, la liste s'en va");
    let ouvert = app.store.active_board().expect("un tableau");
    assert!(
        ouvert.annotations.iter().any(|a| a.id() == "t1"),
        "à garder est ouvert"
    );
    assert!(
        bac.0.join("documents").join("le second.glucose").exists(),
        "et le second travail s'est rangé avant"
    );
}

/// **Du plus récemment touché au plus ancien**, et rien d'autre que des documents.
#[test]
fn test_les_documents_du_plus_recent_au_plus_ancien() {
    let bac = Bac::neuf("ordre");
    let poser = |nom: &str, il_y_a: u64| {
        let chemin = bac.0.join(nom);
        let f = std::fs::File::create(&chemin).expect("créer");
        let quand = std::time::SystemTime::now() - std::time::Duration::from_secs(il_y_a);
        f.set_modified(quand).expect("dater");
        chemin
    };
    let vieux = poser("Vieux.glucose", 3_600);
    let recent = poser("Récent.glucose", 10);
    let moyen = poser("Moyen.glucose", 600);
    poser("note.txt", 1);
    assert_eq!(les_documents(&bac.0), vec![recent, moyen, vieux]);
}

/// La suite de la question posée, s'il y en a une.
fn suite(app: &GlucoseApp) -> Option<crate::ui::question::Suite> {
    app.ui.question.as_ref().map(|(_, s)| s.clone())
}

/// **ACCES-1 — au téléphone, « Enregistrer » range le travail sans nom** sous un nom libre : il
/// n'y a pas de dossier à demander, et le sélecteur du bureau n'y ouvrait rien.
#[test]
fn test_acces_1_au_telephone_enregistrer_range_le_travail_sans_nom() {
    let bac = Bac::neuf("menu-enregistrer");
    let mut app = telephone(&bac);
    app.enregistrer_depuis_le_menu();
    let range = bac.0.join("documents").join("à garder.glucose");
    assert_eq!(app.project_path.as_deref(), Some(range.as_path()));
    assert!(!app.is_dirty(), "le travail est en sureté");
}

/// **ACCES-1 — au téléphone, « Enregistrer sous… » donne un autre nom** : sans dossiers, c'est
/// tout ce qu'il peut vouloir dire. Un travail sans nom se range d'abord.
#[test]
fn test_acces_1_au_telephone_enregistrer_sous_donne_un_autre_nom() {
    let bac = Bac::neuf("menu-sous");
    let mut app = telephone(&bac);
    app.enregistrer_sous_depuis_le_menu();
    let range = bac.0.join("documents").join("à garder.glucose");
    assert_eq!(
        suite(&app),
        Some(crate::ui::question::Suite::Renommer(range)),
        "le champ du nom, pour le document rangé"
    );
}

/// **ACCES-1 — au téléphone, « Importer un document… » montre les autres documents rangés** :
/// le sélecteur de fichiers n'y ouvrait rien. Celui qu'on regarde n'y est pas.
#[test]
fn test_acces_1_au_telephone_importer_montre_les_autres_documents() {
    let bac = Bac::neuf("menu-importer");
    let mut app = telephone(&bac);
    app.enregistrer_depuis_le_menu();
    let autre = bac.0.join("documents").join("Autre.glucose");
    std::fs::write(&autre, b"x").expect("un autre document");
    app.choisir_un_document_a_ajouter();
    assert_eq!(
        suite(&app),
        Some(crate::ui::question::Suite::Ajouter(vec![autre])),
        "l'autre, et pas celui qu'on regarde"
    );
}

/// Fermé, puis rouvert par un autre Glucose, ce fichier porte-t-il le texte de [`telephone`] ?
fn garde_le_texte(app: GlucoseApp, bac: &Bac, chemin: &Path) -> bool {
    drop(app);
    let mut relu = GlucoseApp::new();
    relu.habiter(&bac.0);
    relu.open_from(chemin.to_path_buf());
    let board = relu.store.active_board().expect("un tableau");
    board.annotations.iter().any(|a| a.id() == "t1")
}

/// **Un nom pris entre le regard et le geste passe au suivant** (DOCUMENTS-3) : le document d'un autre reste entier.
#[test]
fn ranger_693_un_nom_pris_entre_temps_n_est_pas_ecrase() {
    for ne in [true, false] {
        let bac = Bac::neuf(if ne { "pris-693" } else { "pris-693-sans" });
        let mut app = telephone(&bac);
        if !ne {
            // Son brouillon n'a pas pu naître : il n'y a rien à déplacer.
            app.disque.ecriture = None;
        }
        let [pris, libre] = ["Canevas 1.glucose", "Canevas 2.glucose"].map(|n| bac.0.join(n));
        std::fs::write(&pris, b"le travail d'un autre").expect("écrire");
        assert!(app.ranger_sous([pris.clone(), libre.clone()]), "né : {ne}");
        let reste = std::fs::read(&pris).expect("il est là");
        assert_eq!(reste, b"le travail d'un autre", "né : {ne}");
        assert_eq!(app.project_path.as_deref(), Some(libre.as_path()));
        assert!(garde_le_texte(app, &bac, &libre), "né : {ne}");
    }
}

/// **Un raccourci vers un disque débranché est un nom pris** : `exists` dit non, et le rangement le remplaçait.
#[cfg(unix)]
#[test]
fn ranger_693_un_raccourci_debranche_n_est_pas_ecrase() {
    let bac = Bac::neuf("raccourci-693");
    let mut app = telephone(&bac);
    let documents = bac.0.join("documents");
    std::fs::create_dir_all(&documents).expect("dossier");
    let raccourci = documents.join("à garder.glucose");
    std::os::unix::fs::symlink(bac.0.join("debranche/x.glucose"), &raccourci).expect("raccourci");
    assert!(app.ranger_dans_les_documents());
    let reste = std::fs::symlink_metadata(&raccourci).expect("il est là");
    assert!(reste.is_symlink(), "le raccourci n'a pas été remplacé");
    assert!(garde_le_texte(
        app,
        &bac,
        &documents.join("à garder 2.glucose")
    ));
}

/// **Un dossier qui refuse ne fait pas chercher un autre nom sans fin**, et le travail reste celui qu'on regarde.
#[test]
fn ranger_693_un_dossier_qui_refuse_garde_le_travail() {
    let bac = Bac::neuf("refus-693");
    let mut app = telephone(&bac);
    std::fs::write(bac.0.join("documents"), b"un fichier a la place du dossier").expect("écrire");
    assert!(!app.ranger_dans_les_documents());
    assert!(app.is_dirty() && app.project_path.is_none());
    let brouillon = app.disque.ecriture.as_ref().map(|e| e.chemin.clone());
    assert!(
        brouillon.is_some_and(|b| b.exists()),
        "son brouillon est là"
    );
}

/// **Sans un mot, il prend le jour** ; venu d'un autre document, il en garde le nom (fiche 743).
#[test]
fn nom_743_sans_mot_le_jour_et_le_sien_s_il_vient_d_ailleurs() {
    let mut app = GlucoseApp::new();
    let jour = nom_du_jour(crate::persist::now_millis());
    assert!(!jour.is_empty() && app.nom_a_prendre() == jour, "{jour}");
    assert_eq!(app.document_label(), crate::persist::UNTITLED);
    app.sync_window_title();
    let board = app.store.project.active_board_id.clone();
    (app.store).add_annotation(&board, Annotation::text("t", 0.0, 0.0, "# Courses"));
    assert_eq!(app.nom_a_prendre(), "Courses");
    app.sync_window_title();
    assert!(app.titre.dit.contains("Courses"), "la fenêtre le dit");
    app.store.project.name = "Venu de Tauri".into();
    assert_eq!(app.nom_a_prendre(), "Venu de Tauri");
    app.project_path = Some("carnet.glucose".into());
    assert_eq!(app.nom_a_prendre(), "carnet (ma version)");
}

/// L'ancien dossier du bureau se lit toujours : ce qui y est rangé reste dans la liste.
#[test]
fn nom_743_l_ancien_dossier_se_lit_encore() {
    let bac = Bac::neuf("ancien-743");
    let mut app = GlucoseApp::new();
    app.habiter(&bac.0);
    app.disque.documents = bac.0.join("Documents/Glucose");
    let ancien = bac.0.join("documents/d-avant.glucose");
    std::fs::create_dir_all(bac.0.join("documents")).expect("dossier");
    std::fs::write(&ancien, b"x").expect("écrire");
    app.choisir_un_document();
    let Some((_, crate::ui::question::Suite::Palette(etat))) = &app.ui.question else {
        panic!("la liste");
    };
    assert!(etat.documents.iter().any(|d| d.chemin == ancien));
}
