//! Les places du dessus, au téléphone (fiche 744) : « Copier », « Rétablir », et le menu que les messages nomment.

use super::*;

/// La même, étroite : trois pixels par point.
fn etroite() -> GlucoseApp {
    let mut app = allumee();
    app.ui.scale_factor = 3.0;
    image(&mut app);
    app
}

fn se_montre(app: &GlucoseApp, mot: &str) -> bool {
    let typo = &app.renderer.typography;
    let r = rangee::placer(&app.store, &app.ui, typo, ECRAN).expect("la rangée");
    r.cases.iter().any(|c| c.mot == mot)
}

fn combien(app: &GlucoseApp) -> usize {
    app.store
        .active_board()
        .expect("un tableau")
        .annotations
        .len()
}

fn appuyer(app: &mut GlucoseApp, mot: &str) {
    let ou = la_case(app, mot);
    toucher(app, ou);
}

/// Ce qui est choisi se copie d'un toucher, et se colle.
#[test]
fn neuve_744_copier_au_doigt() {
    let mut app = etroite();
    assert!(!se_montre(&app, "Copier"), "rien de choisi");
    app.store.select_annotation("fond".into(), false);
    image(&mut app);
    appuyer(&mut app, "Copier");
    assert_eq!(
        app.store.selected_annotation_ids,
        ["fond"],
        "il reste choisi"
    );
    let avant = combien(&app);
    app.suivre_les_echanges(true);
    assert!(app.executer(Commande::Coller));
    app.suivre_les_echanges(true);
    assert_eq!(combien(&app), avant + 1, "et se colle");
    // Un dossier seul ne se copie pas encore : sa place reste vide.
    let b = app.store.project.active_board_id.clone();
    let dossier = glucose_core::types::CanvasFolder::new("d", "un dossier", "");
    app.store.create_folder(&b, dossier);
    app.store.clear_selection();
    app.store.select_folder("d".into(), false);
    image(&mut app);
    assert!(se_montre(&app, "Supprimer") && !se_montre(&app, "Copier"));
}

/// **« Rétablir » ne se montre que s'il sert** : après « Annuler », jusqu'au geste suivant. Il n'est pas là où « Annuler » était : deux
/// touchers vifs annulent deux fois.
#[test]
fn neuve_744_retablir_au_doigt() {
    let mut app = etroite();
    let b = app.store.project.active_board_id.clone();
    for id in ["un", "deux"] {
        let texte = Annotation::text(id, 9_000.0, 0.0, id);
        app.store.add_annotation(&b, texte);
    }
    app.store.clear_selection();
    image(&mut app);
    let avant = combien(&app);
    assert!(!se_montre(&app, "Rétablir"), "rien de défait");
    let annuler = la_case(&app, "Annuler");
    toucher(&mut app, annuler);
    toucher(&mut app, annuler);
    assert_eq!(combien(&app), avant - 2);
    appuyer(&mut app, "Rétablir");
    assert_eq!(combien(&app), avant - 1);
    assert!(se_montre(&app, "Rétablir"), "il en reste un");
    appuyer(&mut app, "Rétablir");
    assert_eq!(combien(&app), avant);
    assert!(!se_montre(&app, "Rétablir"), "tout est rendu");

    toucher(&mut app, annuler);
    assert!(se_montre(&app, "Rétablir"));
    app.store
        .add_annotation(&b, Annotation::text("trois", 9_000.0, 0.0, "trois"));
    image(&mut app);
    assert!(!se_montre(&app, "Rétablir"), "un geste neuf l'emporte");
}

/// Pendant qu'on écrit, il ne parle que de ce qu'on a tapé.
#[test]
fn neuve_744_retablir_pendant_qu_on_ecrit() {
    let mut app = etroite();
    app.start_text_edit("fond".into(), "dessous".into());
    image(&mut app);
    assert!(!se_montre(&app, "Rétablir"), "rien de tapé");
    let tape = crate::interactions::text_edit::keys::Command::Insert("!".into());
    app.apply_text_command(tape, false);
    image(&mut app);
    assert!(app.executer(Commande::Annuler));
    image(&mut app);
    assert!(se_montre(&app, "Rétablir"));
}

/// **Le chemin que disent les messages existe** : deux touchers dans le vide ouvrent le menu où est « Enregistrer ».
#[test]
fn neuve_744_deux_touchers_dans_le_vide_menent_a_enregistrer() {
    use winit::event::{DeviceId, Touch, TouchPhase};
    let mut app = etroite();
    let b = app.store.project.active_board_id.clone();
    app.store.select_annotation("fond".into(), false);
    app.store.delete_selected(&b);
    image(&mut app);
    for phase in [
        TouchPhase::Started,
        TouchPhase::Ended,
        TouchPhase::Started,
        TouchPhase::Ended,
    ] {
        app.toucher(&Touch {
            device_id: DeviceId::dummy(),
            phase,
            location: PhysicalPosition::new(700.0, 400.0),
            force: None,
            id: 1,
        });
    }
    let la = menu(&app).into_iter().map(|e| e.0);
    assert_eq!(la.filter(|a| *a == MenuAction::Enregistrer).count(), 1);
}
