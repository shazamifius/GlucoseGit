//! **Les listes trop longues, au doigt** (🐞 422), jouées par les événements que `winit` livre : elles défilent, leur dernière ligne
//! se touche, et rien ne part sous un doigt qui n'a pas choisi.

use crate::app::GlucoseApp;
use crate::commandes::palette::But;
use crate::dock::domains::{layout_domains_panel, DomainsPanelLayout};
use crate::dock::organize::{layout_organize_panel, LayoutMode};
use crate::dock::temps::{layout_temps_panel, JalonVu, Rangee, TempsLayout};
use crate::dock::{PanelLayoutBox, TabId, WidgetRect};
use crate::params::ScaledRect;
use crate::ui::question::{Reponse, Suite};
use winit::event::TouchPhase::{self, Cancelled, Ended, Moved, Started};

type Point = (f64, f64);

/// De quoi atteindre le bout de n'importe laquelle, sans tourner sans fin.
const TROP: usize = 40;

fn jouer(app: &mut GlucoseApp, id: u64, gestes: &[(TouchPhase, Point)]) {
    for (phase, ici) in gestes {
        app.un_doigt(id, *phase, *ici);
    }
}

fn toucher(app: &mut GlucoseApp, ici: Point) {
    jouer(app, 1, &[(Started, ici), (Ended, ici)]);
}

/// Le doigt part de là et glisse de tant, sans se lever ; rend où il est.
fn glisser(app: &mut GlucoseApp, de: Point, dy: f64) -> Point {
    jouer(app, 1, &[(Started, de)]);
    let mut ici = de;
    for pas in 1..=10 {
        ici = (de.0, de.1 + dy * f64::from(pas) / 10.0);
        jouer(app, 1, &[(Moved, ici)]);
    }
    ici
}

fn tirer(app: &mut GlucoseApp, de: Point, dy: f64) {
    let la = glisser(app, de, dy);
    jouer(app, 1, &[(Ended, la)]);
}

/// Le doigt tient jusqu'à l'échéance de l'appui long.
fn tenir(app: &mut GlucoseApp) {
    let appui = app.toucher.appui.as_mut().expect("un appui attend");
    appui.echeance = std::time::Instant::now();
    assert_eq!(app.attente_de_l_appui(), Some(0), "elle relit les doigts");
    assert_eq!(app.attente_de_l_appui(), None);
    assert!(app.toucher.appui.is_none(), "il en attend un second");
}

fn milieu(r: &WidgetRect) -> Point {
    (f64::from(r.x + r.w / 2.0), f64::from(r.y + r.h / 2.0))
}

fn place(app: &GlucoseApp, tab: TabId) -> (PanelLayoutBox, ScaledRect) {
    let (l, h) = app.taille_de_la_fenetre();
    let ecran = app.screen_frame(l, h);
    let boite = crate::dock::places(&app.dock_manager, &app.store, ecran)
        .into_iter()
        .find(|b| b.tab == tab)
        .expect("ouvert");
    let cadre = boite.contenu(crate::theme::clamp_ui_scale(ecran.scale));
    (boite, cadre)
}

// ── La palette ──

fn palette() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.ouvrir_la_palette(But::ChangerLeRaccourci);
    app
}

fn posee(app: &GlucoseApp) -> bool {
    matches!(app.ui.question, Some((_, Suite::Palette(_))))
}

fn choix(app: &GlucoseApp) -> Vec<(String, Reponse)> {
    app.ui.question.clone().expect("la palette").0.choix
}

/// Le milieu de cette réponse à l'écran.
fn reponse(app: &GlucoseApp, r: Reponse) -> Point {
    let (question, _) = app.ui.question.as_ref().expect("une question");
    let placee = crate::ui::question::placer(
        question,
        &app.renderer.typography,
        app.ui.ecran_visible(app.taille_de_la_fenetre()).cotes(),
        app.ui.scale_factor,
    );
    let ((x, y, w, h), _, _) = (placee.boutons.iter())
        .find(|(_, _, sienne)| *sienne == r)
        .expect("elle se voit");
    (f64::from(x + w / 2.0), f64::from(y + h / 2.0))
}

/// Les commandes que la palette montre : la première, et la dernière.
fn bouts(app: &GlucoseApp) -> (Reponse, Reponse) {
    let montrees: Vec<Reponse> = (choix(app).into_iter())
        .filter_map(|(_, r)| matches!(r, Reponse::Choix(_)).then_some(r))
        .collect();
    (montrees[0], montrees[montrees.len() - 1])
}

#[test]
fn bug_422_la_palette_defile_et_sa_derniere_rangee_se_touche() {
    let mut app = palette();
    let mut gestes = 0;
    while choix(&app).iter().any(|(l, _)| l.starts_with('↓')) {
        let de = reponse(&app, bouts(&app).1);
        tirer(&mut app, de, -300.0);
        assert!(posee(&app), "défiler n'est pas répondre");
        gestes += 1;
        assert!(gestes < TROP, "elle ne descend pas");
    }
    assert!(gestes > 1, "aveugle : elle tenait presque entière");
    let derniere = reponse(&app, bouts(&app).1);
    jouer(&mut app, 1, &[(Started, derniere)]);
    assert!(posee(&app), "elle attend le lever");
    jouer(&mut app, 1, &[(Ended, derniere)]);
    assert!(!posee(&app), "pressée");
}

/// **Pincer sur la palette ne lance rien** : ni la rangée du premier doigt, ni celle du second, ni en se levant.
#[test]
fn bug_422_un_second_doigt_ne_presse_rien() {
    let mut app = palette();
    let (haut, bas) = bouts(&app);
    let (haut, bas) = (reponse(&app, haut), reponse(&app, bas));
    let avant = choix(&app);
    jouer(&mut app, 1, &[(Started, haut)]);
    jouer(&mut app, 2, &[(Started, bas), (Ended, bas)]);
    jouer(&mut app, 1, &[(Ended, haut)]);
    assert!(posee(&app), "rien n'est pressé");
    assert_eq!(choix(&app), avant);
    toucher(&mut app, haut);
    assert!(!posee(&app), "le toucher suivant compte");
}

/// **Deux doigts brefs valent un `Ctrl+Z` sur le canevas, jamais sur une liste** : un pincement commencé là n'annule rien, et ne
/// presse rien.
#[test]
fn bug_422_deux_doigts_sur_une_liste_n_annulent_rien() {
    let deux = |app: &mut GlucoseApp, a: Point, b: Point| {
        jouer(app, 1, &[(Started, a)]);
        jouer(app, 2, &[(Started, b), (Ended, b)]);
        jouer(app, 1, &[(Ended, a)]);
    };
    let mut app = domaines(40);
    let l = rangees(&app);
    let (haut, bas) = (milieu(&l.rows[1].voir), milieu(&l.rows[4].voir));
    let canevas = (200.0, 500.0);
    for (a, b) in [(haut, bas), (bas, haut), (haut, canevas)] {
        deux(&mut app, a, b);
        assert_eq!(app.store.project.domains.len(), 40, "rien d'annulé");
        assert_eq!(app.store.domaine_regarde, None, "rien de pressé");
        assert!(!app.un_doigt_est_pose() && app.toucher.attente_du_doigt.is_none());
    }
    deux(&mut app, canevas, (320.0, 500.0));
    assert!(app.store.project.domains.len() < 40, "aveugle");
}

/// **Un document tenu se gère toujours**, dans une palette qui défile : l'appui long ne s'y contente pas d'attendre.
#[test]
fn bug_422_un_document_tenu_se_gere_encore() {
    let glucose = crate::epreuve::Dossier::nouveau("doigt-422");
    let ranges = glucose.join("documents");
    std::fs::create_dir_all(&ranges).unwrap();
    let s = glucose_core::store::Store::new("Essai");
    let octets =
        glucose_core::persist::encode(&s.project, &glucose_core::types::AssetStore::default(), 0);
    for k in 0..15 {
        std::fs::write(ranges.join(format!("D{k}.glucose")), &octets).unwrap();
    }
    let mut app = GlucoseApp::new();
    app.disque.brouillons = glucose.join("brouillons");
    app.disque.documents = ranges;
    app.ui.documents_ranges = true;
    app.choisir_un_document();
    assert!(
        app.la_palette_cache_des_rangees(),
        "aveugle : {:?}",
        choix(&app)
    );
    let ici = reponse(&app, bouts(&app).0);
    // Défiler en partant de lui ne le gère pas, même si le doigt s'arrête ensuite.
    let la = glisser(&mut app, ici, -200.0);
    assert!(app.toucher.appui.is_none(), "ce n'est plus un appui long");
    jouer(&mut app, 1, &[(Ended, la)]);
    assert!(posee(&app), "la palette reste");
    assert!(choix(&app).iter().any(|(l, _)| l.starts_with('↑')));
    let ici = reponse(&app, bouts(&app).0);
    jouer(&mut app, 1, &[(Started, ici)]);
    tenir(&mut app);
    let suite = app.ui.question.as_ref().map(|(_, suite)| suite);
    assert!(matches!(suite, Some(Suite::Gerer(_))), "{suite:?}");
    jouer(&mut app, 1, &[(Ended, ici)]);
    assert!(app.ui.question.is_some(), "se lever n'y répond pas");
}

// ── Un tiroir trop long ──

#[test]
fn bug_422_un_tiroir_defile_et_son_bas_se_touche() {
    let mut app = GlucoseApp::new();
    app.ui.scale_factor = 2.0;
    app.dock_manager.toggle_tab(TabId::Organize);
    let (b, _) = place(&app, TabId::Organize);
    let cache = b.naturelle - b.height;
    assert!(cache > 0.0, "aveugle : il se montre entier");
    let de = (
        f64::from(b.x + b.width / 2.0),
        f64::from(b.y + b.height / 2.0),
    );
    let avant = format!("{:?}", app.dock_manager.organize);
    let mut gestes = 0;
    while app.dock_manager.defile(TabId::Organize) < cache {
        tirer(&mut app, de, -100.0);
        gestes += 1;
        assert!(gestes < TROP, "il ne descend pas");
    }
    assert_eq!(format!("{:?}", app.dock_manager.organize), avant);
    let (b, cadre) = place(&app, TabId::Organize);
    let l = layout_organize_panel(cadre, &app.renderer.typography);
    let bouton = (l.layout_modes.iter())
        .rfind(|m| m.mode.implemented() && m.mode != LayoutMode::Compact)
        .expect("une autre disposition");
    let ici = milieu(&bouton.rect);
    assert!(b.contains_point(ici.0 as f32, ici.1 as f32), "à l'écran");
    let voulu = bouton.mode;
    toucher(&mut app, ici);
    assert_eq!(app.dock_manager.organize.layout, voulu);
}

// ── Les domaines ──

fn domaines(n: i64) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.dock_manager.droite = vec![TabId::Domains];
    for k in 0..n {
        let habit = ("#123456".into(), "AUT".into());
        (app.store.creer_un_domaine(&format!("D{k}"), habit, k)).expect("créé");
    }
    app
}

fn rangees(app: &GlucoseApp) -> DomainsPanelLayout {
    let (_, cadre) = place(app, TabId::Domains);
    layout_domains_panel(cadre, &app.store, &app.dock_manager.domains)
}

#[test]
fn bug_422_les_domaines_defilent_et_le_dernier_se_touche() {
    let mut app = domaines(40);
    let mut gestes = 0;
    while rangees(&app).rows.last().expect("des rangées").index < 39 {
        let de = milieu(&rangees(&app).rows.last().expect("des rangées").voir);
        tirer(&mut app, de, -300.0);
        gestes += 1;
        assert!(gestes < TROP, "ils ne descendent pas");
    }
    assert_eq!(app.store.domaine_regarde, None, "aucun n'est pressé");
    let voir = milieu(&rangees(&app).rows.last().expect("le dernier").voir);
    jouer(&mut app, 1, &[(Started, voir)]);
    assert_eq!(app.store.domaine_regarde, None, "il attend le lever");
    jouer(&mut app, 1, &[(Ended, voir)]);
    assert!(app.store.domaine_regarde.is_some(), "pressé");
}

/// **Une liste qui tient tout entière n'attend pas** : ses boutons répondent dès l'appui.
#[test]
fn bug_422_une_liste_entiere_repond_des_l_appui() {
    let mut app = domaines(2);
    let voir = milieu(&rangees(&app).rows[0].voir);
    jouer(&mut app, 1, &[(Started, voir)]);
    assert!(app.store.domaine_regarde.is_some());
}

/// **Tenir une rangée ne la presse pas** : qui lit garde son doigt posé, puis fait défiler, ou se lève et choisit. Aucun menu du
/// canevas ne s'ouvre par-dessus.
#[test]
fn bug_422_une_rangee_tenue_attend() {
    let mut app = domaines(40);
    let voir = milieu(&rangees(&app).rows[4].voir);
    jouer(&mut app, 1, &[(Started, voir)]);
    tenir(&mut app);
    assert_eq!(app.store.domaine_regarde, None, "sous un doigt qui lit");
    let la = (voir.0, voir.1 - 200.0);
    jouer(&mut app, 1, &[(Moved, la), (Ended, la)]);
    assert!(rangees(&app).rows[0].index > 0, "elle défile encore");
    assert_eq!(app.store.domaine_regarde, None);

    let voir = milieu(&rangees(&app).rows[4].voir);
    jouer(&mut app, 1, &[(Started, voir)]);
    tenir(&mut app);
    jouer(&mut app, 1, &[(Ended, voir)]);
    assert!(app.store.domaine_regarde.is_some(), "levé sur place");
    assert_eq!(app.ui.context_menu_at, None);
}

/// **Un champ où l'on écrit, tenu, reste ouvert** : il s'écrit encore une fois le doigt levé, et rien ne s'ouvre par-dessus.
#[test]
fn bug_422_un_champ_tenu_reste_ouvert() {
    use crate::interactions::text_edit::miroir::champs::Frappe;
    for combien in [2, 40] {
        let mut app = domaines(combien);
        let nom = milieu(&rangees(&app).rows[1].name);
        let ecrit = |app: &GlucoseApp| matches!(app.champ_tape(), Some((Frappe::Domaine(_), ..)));
        for fois in 0..2 {
            jouer(&mut app, 1, &[(Started, nom)]);
            tenir(&mut app);
            jouer(&mut app, 1, &[(Ended, nom)]);
            assert!(ecrit(&app), "{combien} domaines, appui {fois}");
            assert_eq!(app.ui.context_menu_at, None);
        }
    }
}

/// **Annulé, un doigt qui attendait n'a rien fait ; une liste déjà menée reste où elle est**, et ne presse rien.
#[test]
fn bug_422_annule_la_liste_reste_ou_elle_est() {
    let mut app = domaines(40);
    let voir = milieu(&rangees(&app).rows[4].voir);
    jouer(&mut app, 1, &[(Started, voir), (Cancelled, voir)]);
    assert_eq!(app.store.domaine_regarde, None);
    assert_eq!(rangees(&app).rows[0].index, 0);

    let la = glisser(&mut app, voir, -300.0);
    let menee = rangees(&app).rows[0].index;
    assert!(menee > 0);
    jouer(&mut app, 1, &[(Cancelled, la)]);
    assert_eq!(rangees(&app).rows[0].index, menee);
    assert_eq!(app.store.domaine_regarde, None);
}

/// **Elle suit le doigt dans les deux sens, et garde celui qui la mène** : revenu à son départ, il ne presse rien ; un second doigt
/// n'y change rien, ni au canevas.
#[test]
fn bug_422_la_liste_garde_le_doigt_qui_la_mene() {
    let mut app = domaines(40);
    let vue = app.store.viewport();
    let voir = milieu(&rangees(&app).rows[4].voir);
    glisser(&mut app, voir, -300.0);
    let menee = rangees(&app).rows[0].index;
    jouer(&mut app, 2, &[(Started, (200.0, 500.0))]);
    jouer(&mut app, 2, &[(Moved, (300.0, 600.0))]);
    assert_eq!(rangees(&app).rows[0].index, menee);
    assert!(
        !app.un_doigt_est_pose(),
        "le canevas a pris le second doigt"
    );
    jouer(&mut app, 2, &[(Ended, (300.0, 600.0))]);
    jouer(&mut app, 1, &[(Moved, voir), (Ended, voir)]);
    assert_eq!(rangees(&app).rows[0].index, 0, "revenue");
    assert_eq!(app.store.domaine_regarde, None, "et rien de pressé");
    assert_eq!(app.store.viewport(), vue);
    assert!(!app.un_doigt_est_pose() && app.toucher.attente_du_doigt.is_none());
}

/// **De côté, le doigt reprend de son départ** : la liste ne bouge pas, et ce qu'on y pressait l'est, comme à la souris.
#[test]
fn bug_422_de_cote_le_doigt_reprend_de_son_depart() {
    let mut app = domaines(40);
    let voir = milieu(&rangees(&app).rows[4].voir);
    let cote = (voir.0 - 120.0, voir.1 + 10.0);
    jouer(&mut app, 1, &[(Started, voir), (Moved, cote)]);
    assert!(app.store.domaine_regarde.is_some(), "d'où il est parti");
    assert_eq!(app.mouse_pos, cote, "et le geste suit le doigt");
    assert_eq!(rangees(&app).rows[0].index, 0);
}

// ── La Time Machine ──

/// Soixante jalons nommés ; les plus anciens, sans nom, font une suite repliée tout en bas.
fn machine() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.dock_manager.droite = vec![TabId::Temps];
    app.dock_manager.temps.jalons = (0..60)
        .map(|k| JalonVu {
            apres: k,
            libelle: format!("jalon {k}"),
            nomme: k > 5,
            instant: k as i64,
            date: None,
        })
        .collect();
    app
}

fn lignes(app: &GlucoseApp) -> TempsLayout {
    let (_, cadre) = place(app, TabId::Temps);
    layout_temps_panel(cadre, &app.dock_manager.temps)
}

#[test]
fn bug_422_la_time_machine_defile_et_son_plus_ancien_se_touche() {
    let mut app = machine();
    let en_tout = app.dock_manager.temps.longueur_de_la_liste();
    let au_bout = |app: &GlucoseApp| {
        matches!(
            lignes(app).lignes.last().expect("des lignes").2,
            Rangee::Suite { .. }
        )
    };
    let mut gestes = 0;
    while !au_bout(&app) {
        let de = milieu(&lignes(&app).lignes.last().expect("des lignes").0);
        tirer(&mut app, de, -200.0);
        gestes += 1;
        assert!(gestes < TROP, "elle ne descend pas");
    }
    assert!(gestes > 0, "aveugle : elle tenait entière");
    assert_eq!(app.dock_manager.temps.longueur_de_la_liste(), en_tout);
    let suite = milieu(&lignes(&app).lignes.last().expect("la suite").0);
    toucher(&mut app, suite);
    assert!(
        app.dock_manager.temps.longueur_de_la_liste() > en_tout,
        "dépliée"
    );
}

/// **Un réglage qui se tire répond dès l'appui** : la réglette ne passe pas pour une rangée de la liste qu'elle surplombe.
#[test]
fn bug_422_la_reglette_n_attend_pas() {
    let app = machine();
    let l = lignes(&app);
    let sur = |r: &WidgetRect| app.une_liste_defile_sous(milieu(r));
    assert!(!sur(&l.reglette), "la réglette");
    assert!(sur(&l.lignes[2].0), "une ligne, elle, attend");
}

/// **Dans un panneau, tenir n'est pas le clic droit du canevas** : aucun menu, et le doigt mène encore ce qu'il tient.
#[test]
fn bug_422_tenir_un_panneau_n_ouvre_pas_le_menu_du_canevas() {
    let mut app = GlucoseApp::new();
    app.dock_manager.toggle_tab(TabId::Pomodoro);
    let (b, _) = place(&app, TabId::Pomodoro);
    let poignee = (
        f64::from(b.x + b.width / 2.0),
        f64::from(b.grip_y + b.grip_height / 2.0),
    );
    jouer(&mut app, 1, &[(Started, poignee)]);
    tenir(&mut app);
    assert!(app.dock_manager.drag.is_some(), "le tiroir reste en main");
    jouer(&mut app, 1, &[(Ended, poignee)]);
    assert_eq!(app.ui.context_menu_at, None);
    assert!(app.dock_manager.drag.is_none() && !app.un_doigt_est_pose());

    let vide = (600.0, 500.0);
    jouer(&mut app, 1, &[(Started, vide)]);
    tenir(&mut app);
    jouer(&mut app, 1, &[(Ended, vide)]);
    assert!(app.ui.context_menu_at.is_some(), "le canevas garde le sien");
}
