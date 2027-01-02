//! DIAL-2 — le sélecteur ne tient plus la boucle, et ce qui suit son choix (fiche 58) : surtout
//! les chemins qui écrivent ses données — fermer ou quitter un travail sans nom en
//! l'enregistrant. Des dossiers d'épreuve, jamais les siens.

use crate::app::GlucoseApp;
use crate::dialogue::epreuve::choisir;
use crate::epreuve::Dossier;
use crate::interactions::question::tests::repondre;
use crate::persist::close::{Apres, Ensuite, AILLEURS};
use crate::ui::question::Reponse;
use std::path::PathBuf;

/// Une application avec du travail sans nom.
fn travail_sans_nom() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    crate::persist::disque::tests::noter(&mut app, "n", "du travail sans nom");
    assert!(app.is_dirty() && app.project_path.is_none());
    app
}

/// Le même, et le disque de son brouillon n'en prend plus rien : la seule fois où fermer demande où (fiche 743).
fn travail_que_le_disque_refuse() -> GlucoseApp {
    let mut app = travail_sans_nom();
    app.consigner();
    let e = app.disque.ecriture.as_ref().expect("un brouillon");
    e.synchroniser().expect("écrit");
    e.laisser_la_place(Some(0));
    crate::persist::disque::tests::noter(&mut app, "deux", "refusé");
    app
}

/// Le disque qu'on choisit accepte : l'épreuve règle la place de tous ceux qu'écrit ce fil.
fn la_bas_il_y_a_de_la_place(app: &GlucoseApp) {
    let e = app.disque.ecriture.as_ref().expect("un brouillon");
    e.laisser_la_place(None);
}

/// **Fermer un travail sans nom en l'enregistrant** : le sélecteur demande où ; le choix revenu,
/// le document s'écrit là — extension comprise —, puis la fenêtre part.
#[test]
fn test_dial_2_fermer_en_enregistrant_ecrit_puis_ferme() {
    let d = Dossier::nouveau("fermer");
    let mut app = travail_que_le_disque_refuse();
    app.fermer_puis(Apres::Quitter);
    choisir(Some(vec![d.join("carnet")]));
    la_bas_il_y_a_de_la_place(&app);
    repondre(&mut app, AILLEURS);
    assert!(!app.ui.fermer_la_fenetre, "rien ne part avant le choix");
    app.suivre_les_fichiers_choisis();
    let ecrit = d.join("carnet.glucose");
    assert!(ecrit.exists(), "le document s'est écrit");
    assert_eq!(app.project_path.as_ref(), Some(&ecrit));
    assert!(app.ui.fermer_la_fenetre, "puis la fenêtre part");
}

/// **Renoncer au sélecteur ne ferme rien et ne perd rien** : la fenêtre reste, le travail aussi.
#[test]
fn test_dial_2_renoncer_au_selecteur_garde_tout() {
    let mut app = travail_que_le_disque_refuse();
    app.fermer_puis(Apres::Quitter);
    choisir(None);
    repondre(&mut app, AILLEURS);
    app.suivre_les_fichiers_choisis();
    assert!(!app.ui.fermer_la_fenetre, "la fenêtre reste");
    assert!(app.is_dirty(), "le travail reste");
    assert!(app.project_path.is_none());
}

/// **Quitter un travail sans nom pour un nouveau, en l'enregistrant** : il s'écrit, puis le
/// vierge le remplace (BROUILLON-1).
#[test]
fn test_dial_2_laisser_en_enregistrant_ecrit_puis_continue() {
    let d = Dossier::nouveau("laisser");
    let mut app = travail_que_le_disque_refuse();
    app.laisser_puis(Ensuite::Vierge);
    choisir(Some(vec![d.join("garde.glucose")]));
    la_bas_il_y_a_de_la_place(&app);
    repondre(&mut app, AILLEURS);
    app.suivre_les_fichiers_choisis();
    assert!(d.join("garde.glucose").exists(), "il s'est écrit");
    assert!(app.project_path.is_none(), "le vierge l'a remplacé");
    assert!(
        app.store.active_board().unwrap().annotations.is_empty(),
        "vierge"
    );
}

/// **Une mise à jour qui attendait l'enregistrement est reportée** si l'on renonce — et le dit.
#[test]
fn test_dial_2_la_mise_a_jour_se_reporte_si_l_on_renonce() {
    let mut app = travail_que_le_disque_refuse();
    app.ui.current_toast = None;
    app.fermer_puis(Apres::Installer(PathBuf::from("glucose.exe")));
    choisir(None);
    repondre(&mut app, AILLEURS);
    app.suivre_les_fichiers_choisis();
    let toast = app.ui.current_toast.as_ref().expect("elle le dit");
    assert!(toast.message.contains("reportée"), "{}", toast.message);
    assert!(!app.ui.fermer_la_fenetre);
}

/// **Exporter** : le choix revenu, le tableau s'écrit là.
#[test]
fn test_dial_2_exporter_ecrit_au_choix() {
    let d = Dossier::nouveau("exporter");
    let mut app = travail_sans_nom();
    let sortie = d.join("tableau.md");
    choisir(Some(vec![sortie.clone()]));
    app.export_board();
    app.suivre_les_fichiers_choisis();
    assert!(sortie.exists(), "l'export s'est écrit");
}

/// **Ouvrir** : le choix revenu, le document qu'on regarde est laissé (il est propre), et
/// l'autre s'ouvre.
#[test]
fn test_dial_2_ouvrir_au_choix() {
    let d = Dossier::nouveau("ouvrir");
    let autre = d.join("autre.glucose");
    let mut source = GlucoseApp::new();
    crate::persist::disque::tests::noter(&mut source, "x", "l'autre document");
    source.save_to(autre.clone());
    drop(source);
    let mut app = GlucoseApp::new();
    choisir(Some(vec![autre.clone()]));
    app.open_project();
    app.suivre_les_fichiers_choisis();
    assert_eq!(app.project_path.as_ref(), Some(&autre));
}

/// **Un enregistrement raté ne ferme rien, et ne laisse rien partir** : le sélecteur rend un
/// dossier qui n'existe pas — l'écriture échoue, le dit, et la fenêtre reste ; quitter pour un
/// nouveau document ne remplace pas le travail non écrit.
#[test]
fn test_dial_2_un_enregistrement_rate_ne_ferme_rien() {
    let nulle_part = PathBuf::from("C:/nulle-part/dossier-absent/carnet.glucose");
    let mut app = travail_que_le_disque_refuse();
    app.fermer_puis(Apres::Quitter);
    choisir(Some(vec![nulle_part.clone()]));
    repondre(&mut app, AILLEURS);
    app.suivre_les_fichiers_choisis();
    assert!(!app.ui.fermer_la_fenetre, "la fenêtre reste");
    assert!(app.is_dirty(), "le travail reste");

    let mut app = travail_que_le_disque_refuse();
    app.laisser_puis(Ensuite::Vierge);
    choisir(Some(vec![nulle_part]));
    repondre(&mut app, AILLEURS);
    app.suivre_les_fichiers_choisis();
    assert!(
        !app.store.active_board().unwrap().annotations.is_empty(),
        "le travail n'a pas été remplacé"
    );
}

/// **🐞 163 — le nom écrit, pas le nom choisi** : chaque demande dit le fichier qu'elle écrira
/// vraiment ; « essai » s'écrit « essai.glucose ». Une demande qui n'écrit rien n'en dit aucun.
#[test]
fn test_163_chaque_demande_dit_le_fichier_qu_elle_ecrit() {
    use super::Demande;
    use crate::persist::close::Puis;
    let d = PathBuf::from("/tmp/x/essai");
    let ecrit = |demande: Demande| demande.fichier_ecrit(&d);
    let ext = |e: &str| Some(d.with_extension(e));
    assert_eq!(ecrit(Demande::Enregistrer(Puis::Rien)), ext("glucose"));
    assert_eq!(ecrit(Demande::EnregistrerLImage(vec![], "png")), ext("png"));
    assert_eq!(ecrit(Demande::Planches), ext("pdf"));
    let repli = crate::persist::export::Format::TOUS[0].extension();
    assert_eq!(ecrit(Demande::Exporter), ext(repli));
    assert_eq!(ecrit(Demande::Ouvrir), None);
    // Le nom qui dit déjà son extension reste tel quel.
    let png = PathBuf::from("/tmp/x/essai.png");
    assert_eq!(Demande::Planches.fichier_ecrit(&png), Some(png.clone()));
}

/// Un document « essai.glucose » qui existe déjà, et son contenu.
fn essai_qui_existe(d: &Dossier) -> PathBuf {
    let essai = d.join("essai.glucose");
    std::fs::write(&essai, b"l'ancien").expect("l'ancien document");
    essai
}

/// **🐞 163, par le sélecteur** : « essai » choisi quand « essai.glucose » existe — le portail
/// n'a rien demandé, il ne voyait pas ce nom. Glucose le demande : rien n'est écrasé sans un oui.
/// « Annuler » laisse l'ancien ; « Remplacer » l'écrase.
#[test]
fn test_163_le_selecteur_ne_laisse_rien_ecraser_sans_un_oui() {
    use super::Demande;
    use crate::persist::close::Puis;
    let d = Dossier::nouveau("163-selecteur");
    let essai = essai_qui_existe(&d);
    let mut app = travail_sans_nom();
    app.suivre_le_choix(
        Demande::Enregistrer(Puis::Rien),
        Some(vec![d.join("essai")]),
    );
    assert!(app.ui.question.is_some(), "la question vient");
    assert_eq!(std::fs::read(&essai).ok(), Some(b"l'ancien".to_vec()));
    repondre(&mut app, Reponse::Annuler);
    assert_eq!(std::fs::read(&essai).ok(), Some(b"l'ancien".to_vec()));
    app.suivre_le_choix(
        Demande::Enregistrer(Puis::Rien),
        Some(vec![d.join("essai")]),
    );
    repondre(&mut app, Reponse::Oui);
    assert!(app.ui.question.is_none());
    assert_ne!(
        std::fs::read(&essai).ok(),
        Some(b"l'ancien".to_vec()),
        "remplacé"
    );
}

/// **🐞 163, par le chemin écrit à la main** : « essai » tapé quand « essai.glucose » existe — la
/// question « Remplacer » vient pour le nom final, et seul un second oui écrase.
#[test]
fn test_163_le_chemin_ecrit_ne_laisse_rien_ecraser_sans_un_oui() {
    use super::Demande;
    use crate::dialogue::Mode;
    use crate::persist::close::Puis;
    let d = Dossier::nouveau("163-clavier");
    let essai = essai_qui_existe(&d);
    let mut app = travail_sans_nom();
    let tape = d.join("essai").display().to_string();
    let attente = (Demande::Enregistrer(Puis::Rien), Mode::Enregistrer);
    app.demander_un_chemin(attente, tape, (None, None));
    repondre(&mut app, Reponse::Oui);
    let Some((q, _)) = &app.ui.question else {
        panic!("la question « Remplacer » vient");
    };
    assert!(q.texte.contains("essai.glucose"), "{}", q.texte);
    assert_eq!(std::fs::read(&essai).ok(), Some(b"l'ancien".to_vec()));
    repondre(&mut app, Reponse::Oui);
    assert!(app.ui.question.is_none());
    assert_ne!(
        std::fs::read(&essai).ok(),
        Some(b"l'ancien".to_vec()),
        "remplacé"
    );
}
