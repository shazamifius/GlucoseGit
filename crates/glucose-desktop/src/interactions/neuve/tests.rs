//! La main sur l'interface neuve (fiche 708) : chaque mot fait ce qu'il dit, le menu du nom porte tout le reste.

use crate::app::GlucoseApp;
use crate::commandes::Commande;
use crate::ui::context_menu::{layout_context_menu, MenuAction, MenuRow};
use crate::ui::neuve::rangee;
use crate::ui::question::Suite;
use crate::ui::{boutons, ActiveTool};
use glucose_core::types::Annotation;
use winit::dpi::PhysicalPosition;
use winit::event::MouseButton;

const ECRAN: (f32, f32) = (1_440.0, 900.0);

/// L'interface neuve, sur un tableau où un texte remplit tout l'écran : un clic qui la traverserait le choisirait.
fn allumee() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let tableau = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
        b.folders.clear();
    }
    let mut fond = Annotation::text("fond", -2000.0, -2000.0, "dessous");
    if let Annotation::Text { width, height, .. } = &mut fond {
        (*width, *height) = (Some(6000.0), Some(6000.0));
    }
    app.store.add_annotation(&tableau, fond);
    app.store.clear_selection();
    app.basculer_l_interface();
    app.ui.current_toast = None;
    image(&mut app);
    app
}

/// Ce que chaque image fait avant de peindre.
fn image(app: &mut GlucoseApp) {
    let typo = &app.renderer.typography;
    crate::ui::neuve::decider(&mut app.ui, typo, &app.store, ECRAN);
    app.suivre_l_interface_neuve();
}

fn toucher(app: &mut GlucoseApp, (x, y): (f32, f32)) {
    app.handle_cursor_moved(PhysicalPosition::new(f64::from(x), f64::from(y)));
    app.handle_mouse_down(MouseButton::Left, ECRAN.0, ECRAN.1);
    app.handle_mouse_up(MouseButton::Left);
    image(app);
}

fn la_case(app: &GlucoseApp, mot: &str) -> (f32, f32) {
    let r = rangee::placer(&app.store, &app.ui, ECRAN).expect("la rangée");
    let c = r.cases.iter().find(|c| c.mot == mot).expect(mot).boite;
    (c.0 + c.2 / 2.0, c.1 + c.3 / 2.0)
}

/// Les entrées du menu ouvert, et où elles sont.
fn menu(app: &GlucoseApp) -> Vec<(MenuAction, String, (f32, f32))> {
    let at = app.ui.context_menu_at.expect("un menu");
    let lequel = app.ui.onglets.menu.as_ref();
    let kit = (&app.renderer.typography, &app.ui);
    let menu = layout_context_menu(&app.store, kit, (at, lequel), ECRAN, 1.0, false);
    let rangees = menu.expect("des entrées").rows.into_iter();
    let entree = |r| match r {
        MenuRow::Item {
            action,
            label,
            rect: (x, y, w, h),
            ..
        } => Some((action, label.into_owned(), (x + w / 2.0, y + h / 2.0))),
        MenuRow::Separator { .. } => None,
    };
    rangees.filter_map(entree).collect()
}

fn choisir(app: &mut GlucoseApp, action: MenuAction) {
    let ou = menu(app).into_iter().find(|e| e.0 == action);
    toucher(
        app,
        ou.unwrap_or_else(|| panic!("{action:?} dans le menu")).2,
    );
}

const NOM: (f32, f32) = (30.0, 17.0);

#[test]
fn neuve_708_chaque_outil_se_prend_et_se_repose_du_meme_mot() {
    let mut app = allumee();
    for (mot, outil) in [
        ("Texte", ActiveTool::Text),
        ("Flèche", ActiveTool::Arrow),
        ("Entourer", ActiveTool::Membrane),
    ] {
        let ou = la_case(&app, mot);
        toucher(&mut app, ou);
        assert_eq!(app.ui.active_tool, outil, "{mot}");
        toucher(&mut app, ou);
        assert_eq!(app.ui.active_tool, ActiveTool::Select, "{mot}, reposé");
    }
    assert_eq!(app.store.compte_de_la_selection(), 0, "rien n'a traversé");
}

#[test]
fn neuve_708_entourer_entoure_ce_qui_est_choisi() {
    let mut app = allumee();
    app.store.select_annotation("fond".into(), false);
    let ou = la_case(&app, "Entourer");
    let avant = app
        .store
        .active_board()
        .expect("un tableau")
        .annotations
        .len();
    toucher(&mut app, ou);
    let apres = &app.store.active_board().expect("un tableau").annotations;
    assert_eq!(apres.len(), avant + 1, "une membrane de plus");
    assert_eq!(app.ui.active_tool, ActiveTool::Select);
    // Et « Annuler » s'est allumé : il la retire.
    let ou = la_case(&app, "Annuler");
    toucher(&mut app, ou);
    let apres = &app.store.active_board().expect("un tableau").annotations;
    assert_eq!(apres.len(), avant);
}

#[test]
fn neuve_708_chercher_ouvre_la_recherche() {
    let mut app = allumee();
    let ou = la_case(&app, "Chercher");
    toucher(&mut app, ou);
    let Some((_, Suite::Palette(etat))) = &app.ui.question else {
        panic!("la recherche");
    };
    assert_eq!(etat.but, crate::commandes::palette::But::Chercher);
}

/// Aucun point de la plaque n'atteint la feuille, ni un clic droit.
#[test]
fn neuve_708_rien_ne_traverse_la_rangee() {
    let app = allumee();
    let r = rangee::placer(&app.store, &app.ui, ECRAN).expect("la rangée");
    let (x, y, w, h) = r.plaque;
    for (px, py) in [
        (x + 2.0, y + 2.0),
        (x + 9.0, y + h / 2.0),
        (x + w - 2.0, y + h - 2.0),
    ] {
        let mut app = allumee();
        toucher(&mut app, (px, py));
        assert_eq!(app.store.compte_de_la_selection(), 0, "({px}, {py})");
        app.handle_mouse_down(MouseButton::Right, ECRAN.0, ECRAN.1);
        app.handle_mouse_up(MouseButton::Right);
        assert_eq!(
            app.store.compte_de_la_selection(),
            0,
            "clic droit ({px}, {py})"
        );
    }
    let mut app = allumee();
    toucher(&mut app, (x - 40.0, y + h / 2.0));
    assert_eq!(app.store.compte_de_la_selection(), 1, "à côté, la feuille");
}

/// Une case éteinte ne fait rien ; celles qu'un lecteur ne peut pas disent pourquoi.
#[test]
fn neuve_708_une_case_eteinte_ne_fait_rien() {
    let mut app = allumee();
    app.ui.synchro = Some(crate::ui::Synchro::Regarde);
    let ou = la_case(&app, "Texte");
    toucher(&mut app, ou);
    assert_eq!(app.ui.active_tool, ActiveTool::Select);
    assert!(app
        .ui
        .toast_message()
        .is_some_and(|m| m.contains("Tu regardes seulement")));
}

/// Le menu du nom, puis « Tous les outils » : chaque bouton de l'ancienne barre y est, et y fait ce qu'il faisait.
#[test]
fn neuve_708_tout_ce_que_portait_la_barre_se_retrouve() {
    let mut app = allumee();
    let barre = boutons::les_boutons(&app.ui, &app.renderer.typography);
    toucher(&mut app, NOM);
    let lignes = menu(&app);
    for c in [
        Commande::TimeMachine,
        Commande::Reglages,
        Commande::Exporter,
        Commande::Palette,
    ] {
        assert!(
            lignes.iter().any(|(a, ..)| a.commande() == Some(c)),
            "{c:?}"
        );
    }
    choisir(&mut app, MenuAction::Outils);
    let outils: Vec<String> = menu(&app).into_iter().map(|e| e.1).collect();
    let noms = barre.iter().map(|b| match b.active {
        true => format!("✓ {}", b.nom),
        false => b.nom.to_string(),
    });
    assert_eq!(outils, noms.collect::<Vec<_>>());
    let post_it = barre
        .iter()
        .position(|b| b.icon == crate::icons::IconType::Sticky);
    choisir(&mut app, MenuAction::Bouton(post_it.expect("le post-it")));
    assert_eq!(app.ui.active_tool, ActiveTool::Sticky);
}

#[test]
fn neuve_708_le_menu_porte_les_tableaux() {
    let mut app = allumee();
    toucher(&mut app, NOM);
    choisir(&mut app, MenuAction::NouvelOnglet);
    assert_eq!(app.store.onglets().count(), 2);
    app.ui.onglets.renomme = None;
    toucher(&mut app, NOM);
    choisir(&mut app, MenuAction::AllerALOnglet(0));
    assert_eq!(app.store.onglets().position(|o| o.2), Some(0));
    toucher(&mut app, NOM);
    choisir(&mut app, MenuAction::RenommerOnglet);
    let renomme = app.ui.onglets.renomme.as_ref().map(|(id, _)| id.clone());
    assert_eq!(renomme, Some(app.store.project.active_board_id.clone()));
    app.ui.onglets.renomme = None;
    toucher(&mut app, NOM);
    choisir(&mut app, MenuAction::SupprimerOnglet);
    assert_eq!(app.store.onglets().count(), 1);
}

/// Étroite, la bande n'a pas la place de la mise à jour : elle est en tête du menu.
#[test]
fn neuve_708_etroite_la_mise_a_jour_est_dans_le_menu() {
    use crate::ui::ligne_de_mise_a_jour::{boite, Ligne};
    let mut app = allumee();
    app.ui.mise_a_jour = Some(Ligne::Injoignable(crate::mise_a_jour::cycle::Cause::Reseau));
    let dans_la_bande =
        |app: &GlucoseApp| boite(&app.ui, &app.renderer.typography, 700.0).is_some();
    assert!(dans_la_bande(&app));
    toucher(&mut app, NOM);
    assert!(menu(&app).iter().all(|e| e.0 != MenuAction::MiseAJour));
    app.ui.context_menu_at = None;
    app.ui.neuve.as_mut().expect("allumée").etroite = true;
    assert!(!dans_la_bande(&app));
    app.ouvrir_le_menu_du_nom();
    let entrees = menu(&app);
    assert_eq!(entrees[0].0, MenuAction::MiseAJour);
    assert!(entrees[0].1.contains("pas de réseau"));
}

/// D'un geste, sans relancer : le menu rend l'ancienne, dont les boutons répondent aussitôt.
#[test]
fn neuve_708_le_menu_rend_l_ancienne() {
    let mut app = allumee();
    toucher(&mut app, NOM);
    choisir(&mut app, MenuAction::InterfaceNeuve);
    assert!(app.ui.neuve.is_none());
    assert_eq!(app.ui.header_height(), crate::ui::TOTAL_HEADER_HEIGHT);
    toucher(&mut app, NOM);
    assert!(
        matches!(app.ui.question, Some((_, Suite::Reglages))),
        "« GLUCOSE »"
    );
}

/// « Tout cadrer » s'arrête au-dessus de la rangée : le bas du tableau se voit.
#[test]
fn neuve_708_tout_cadrer_s_arrete_au_dessus_d_elle() {
    let mut app = allumee();
    app.cadrer(false);
    let vue = app.vol.cible().expect("un vol");
    let bas = vue.y + 4000.0 * vue.scale;
    let haut = rangee::placer(&app.store, &app.ui, ECRAN)
        .expect("la rangée")
        .plaque
        .1;
    assert!(bas <= f64::from(haut), "{bas} sous {haut}");
}

/// La case sous la souris s'éclaire, et s'éteint quand elle part.
#[test]
fn neuve_708_la_souris_eclaire_une_case() {
    let mut app = allumee();
    let (x, y) = la_case(&app, "Flèche");
    let survol = |app: &GlucoseApp| app.ui.neuve.as_ref().and_then(|n| n.survol);
    app.handle_cursor_moved(PhysicalPosition::new(f64::from(x), f64::from(y)));
    assert_eq!(survol(&app), Some(3));
    // Un outil en main ne vise rien ici : ni son fantôme, ni sa croix.
    app.ui.active_tool = ActiveTool::Text;
    app.suivre_le_fantome();
    assert!(app.fantome_montre().is_none());
    assert_eq!(app.current_cursor(), winit::window::CursorIcon::Default);
    app.handle_cursor_moved(PhysicalPosition::new(700.0, 300.0));
    assert_eq!(survol(&app), None);
    assert!(app.fantome_montre().is_some());
    assert_eq!(app.current_cursor(), winit::window::CursorIcon::Text);
}
