use super::*;
use crate::dock::{Cote, DragSession, TabId};

/// Un dossier d'application à soi, vide, pour une épreuve.
fn dossier(nom: &str) -> std::path::PathBuf {
    let ici =
        std::env::temp_dir().join(format!("glucose-disposition-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ici);
    std::fs::create_dir_all(&ici).expect("le dossier d'essai");
    ici
}

/// Tient ce tiroir ouvert par sa poignée, le glisse jusqu'à sa place en miroir, et le lâche.
fn glisser_de_l_autre_cote(app: &mut GlucoseApp, tab: TabId) {
    let (largeur, hauteur) = app.taille_de_la_fenetre();
    let ecran = app.screen_frame(largeur, hauteur);
    let b = crate::dock::places(&app.dock_manager, &app.store, ecran)
        .into_iter()
        .find(|b| b.tab == tab)
        .expect("ouvert");
    let (x, y) = (b.x + b.width / 2.0, b.grip_y + b.grip_height / 2.0);
    app.dock_manager.drag = Some(DragSession {
        tab,
        start_x: x,
        start_y: y,
        current_x: x,
        current_y: y,
    });
    assert!(app.glisser_le_tiroir((largeur - x, y)));
    assert_eq!(app.lacher_le_tiroir(), None);
}

/// **Sa disposition se pose sur celle de Glucose** au lancement, sans rien dire ; un tiroir s'ouvre
/// du côté qu'elle lui donne.
#[test]
fn disposition_1_la_sienne_se_pose_au_lancement() {
    let ici = dossier("pose");
    std::fs::write(ici.join(FICHIER), "# la mienne\ntime-machine droite\n").expect("écrite");
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    assert_eq!(app.dock_manager.cote(TabId::Temps), Cote::Droite);
    assert_eq!(app.dock_manager.cote(TabId::Organize), Cote::Gauche);
    app.dock_manager.toggle_tab(TabId::Temps);
    assert_eq!(app.dock_manager.droite, [TabId::Temps]);
    assert!(!app
        .ui
        .toast_message()
        .unwrap_or_default()
        .contains("disposition"));
    let _ = std::fs::remove_dir_all(&ici);
}

/// **Glissé de l'autre côté, Glucose s'en souvient** : le fichier s'écrit, et un lancement suivant
/// rouvre le tiroir de ce côté.
#[test]
fn disposition_1_glisse_il_s_en_souvient() {
    let ici = dossier("souvenir");
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    app.dock_manager.toggle_tab(TabId::Domains);
    glisser_de_l_autre_cote(&mut app, TabId::Domains);
    assert_eq!(app.dock_manager.cote(TabId::Domains), Cote::Gauche);
    let ecrit = std::fs::read_to_string(ici.join(FICHIER)).expect("écrit");
    assert!(
        ecrit
            .lines()
            .any(|l| l.split_whitespace().eq(["domaines", "gauche"])),
        "{ecrit}"
    );
    let mut suivant = GlucoseApp::new();
    suivant.habiter(&ici);
    assert_eq!(suivant.dock_manager.cote(TabId::Domains), Cote::Gauche);
    let _ = std::fs::remove_dir_all(&ici);
}

/// **« Remettre les tiroirs à leur place »** : chacun du côté de son bouton, l'ouvert compris,
/// et le fichier ne dit plus rien.
#[test]
fn disposition_1_remettre_les_tiroirs() {
    let ici = dossier("remettre");
    std::fs::write(ici.join(FICHIER), "time-machine droite\n").expect("écrite");
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    app.dock_manager.toggle_tab(TabId::Temps);
    app.executer(crate::commandes::Commande::RemettreLesTiroirs);
    assert_eq!(app.dock_manager.cote(TabId::Temps), Cote::Gauche);
    assert_eq!(app.dock_manager.gauche, [TabId::Temps], "l'ouvert y passe");
    let ecrit = std::fs::read_to_string(ici.join(FICHIER)).expect("écrit");
    assert!(
        ecrit.lines().all(|l| l.is_empty() || l.starts_with('#')),
        "{ecrit}"
    );
    assert!(app
        .ui
        .toast_message()
        .unwrap_or_default()
        .contains("à leur place"));
    let _ = std::fs::remove_dir_all(&ici);
}

/// **Une ligne fausse se dit, et protège son fichier** : le geste vaut pour la session, le
/// message le dit, et ce qu'il a écrit à la main reste.
#[test]
fn disposition_1_une_ligne_fausse_protege_le_fichier() {
    let ici = dossier("fausse");
    let a_la_main = "domaines gauche\nchronos droite\n";
    std::fs::write(ici.join(FICHIER), a_la_main).expect("écrite");
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(
        dit.contains("Ta disposition (disposition.txt) : ligne 2") && dit.contains("chronos"),
        "{dit}"
    );
    assert_eq!(
        app.dock_manager.cote(TabId::Domains),
        Cote::Gauche,
        "la juste s'applique"
    );
    app.dock_manager.toggle_tab(TabId::Plugins);
    glisser_de_l_autre_cote(&mut app, TabId::Plugins);
    assert_eq!(app.dock_manager.cote(TabId::Plugins), Cote::Gauche);
    assert!(app
        .ui
        .toast_message()
        .unwrap_or_default()
        .contains("pour cette session"));
    assert_eq!(
        std::fs::read_to_string(ici.join(FICHIER)).expect("lue"),
        a_la_main
    );
    let _ = std::fs::remove_dir_all(&ici);
}
