//! La main sur l'interface neuve (fiche 708) : chaque mot fait ce qu'il dit, le menu du nom porte tout le reste.

use crate::app::GlucoseApp;
use crate::commandes::Commande;
use crate::ui::context_menu::{layout_context_menu, MenuAction, MenuRow};
use crate::ui::neuve::{panneau, rangee};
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
    let r =
        rangee::placer(&app.store, &app.ui, &app.renderer.typography, ECRAN).expect("la rangée");
    let c = r.cases.iter().find(|c| c.mot == mot).expect(mot).boite;
    (c.0 + c.2 / 2.0, c.1 + c.3 / 2.0)
}

/// Les entrées du menu ouvert, panneau ou liste, et où elles sont.
fn menu(app: &GlucoseApp) -> Vec<(MenuAction, String, (f32, f32))> {
    let at = app.ui.context_menu_at.expect("un menu");
    let lequel = app.ui.onglets.menu.as_ref();
    let milieu = |(x, y, w, h): (f32, f32, f32, f32)| (x + w / 2.0, y + h / 2.0);
    if let Some(p) = panneau::placer(&app.store, &app.ui, lequel, ECRAN) {
        let lignes = p.groupes.into_iter().flat_map(|g| g.lignes);
        let lignes = lignes.map(|l| (l.action, format!("{} {}", l.mot, l.phrase), milieu(l.boite)));
        let pied = p
            .pied
            .into_iter()
            .map(|(a, mot, b)| (a, mot.to_string(), milieu(b)));
        return lignes.chain(pied).collect();
    }
    let kit = (&app.renderer.typography, &app.ui);
    let menu = layout_context_menu(&app.store, kit, (at, lequel), ECRAN, 1.0, false);
    let rangees = menu.expect("des entrées").rows.into_iter();
    let entree = |r| match r {
        MenuRow::Item {
            action,
            label,
            rect: (x, y, w, h),
            ..
        } => Some((action, label.into_owned(), milieu((x, y, w, h)))),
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
    let r =
        rangee::placer(&app.store, &app.ui, &app.renderer.typography, ECRAN).expect("la rangée");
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
        Commande::OuvrirUnDocument,
    ] {
        assert!(
            lignes.iter().any(|(a, ..)| a.commande() == Some(c)),
            "{c:?}"
        );
    }
    // Et « Chercher » nomme chacun, par son mot à l'écran.
    use crate::commandes::barre::{du_bouton, Chemin};
    use crate::commandes::palette::{trouvees_pour, But};
    for b in barre.iter().filter(|b| b.nom != "Trans-domaines") {
        let Chemin::Commande(c) = du_bouton(&b.action) else {
            panic!("« {} » n'a pas de commande", b.nom);
        };
        let trouvees = trouvees_pour(b.nom, But::Lancer, &|_| true);
        assert!(trouvees.contains(&c), "« {} » ne se retrouve pas", b.nom);
    }
}

#[test]
fn neuve_708_le_menu_porte_les_tableaux() {
    let mut app = allumee();
    let ses_tableaux = |app: &mut GlucoseApp, action| {
        app.ui.onglets.renomme = None;
        toucher(app, NOM);
        choisir(app, MenuAction::Tableaux);
        choisir(app, action);
    };
    ses_tableaux(&mut app, MenuAction::NouvelOnglet);
    assert_eq!(app.store.onglets().count(), 2);
    ses_tableaux(&mut app, MenuAction::AllerALOnglet(0));
    assert_eq!(app.store.onglets().position(|o| o.2), Some(0));
    ses_tableaux(&mut app, MenuAction::RenommerOnglet);
    let renomme = app.ui.onglets.renomme.as_ref().map(|(id, _)| id.clone());
    assert_eq!(renomme, Some(app.store.project.active_board_id.clone()));
    ses_tableaux(&mut app, MenuAction::SupprimerOnglet);
    assert_eq!(app.store.onglets().count(), 1);
}

/// **Un panneau se lit** : sept lignes au plus (la septième, « Ranger », fiche 753), à la taille du doigt, dans l'écran, au PC, au téléphone debout et couché.
#[test]
fn neuve_708_le_panneau_tient_et_se_touche() {
    use crate::ui::onglets::MenuDesOnglets as M;
    for (l, h) in [
        (1_440.0, 900.0),
        (684.0, 560.0),
        (360.0, 740.0),
        (850.0, 393.0),
    ] {
        let mut app = allumee();
        let typo = &app.renderer.typography;
        crate::ui::neuve::decider(&mut app.ui, typo, &app.store, (l, h));
        app.ui.marges.haut = if l < 684.0 { 30.0 } else { 0.0 };
        let id = app.store.project.active_board_id.clone();
        let p = panneau::placer(&app.store, &app.ui, Some(&M::Document(id)), (l, h));
        let p = p.expect("le panneau");
        let (x, y, w, haut) = p.boite;
        assert!(x >= 0.0 && x + w <= l && y >= app.ui.marges.haut && y + haut <= h + 0.01);
        assert!(y >= app.ui.header_height(), "sous la bande, à {l} sur {h}");
        let lignes: Vec<_> = p.groupes.iter().flat_map(|g| &g.lignes).collect();
        assert!((6..=7).contains(&lignes.len()));
        let mut bas = y;
        for ligne in lignes {
            let b = ligne.boite;
            // Couché, deux lignes peuvent être côte à côte.
            let apres = b.1 >= bas || (b.0 > x && b.1 + b.3 >= bas);
            assert!(
                b.3 >= 48.0 && b.2 >= 200.0 && apres && b.1 + b.3 <= y + haut,
                "{} à {l}",
                ligne.mot
            );
            assert_eq!(
                panneau::sous(&p, (b.0 + 60.0, b.1 + 20.0)),
                Some(Some(ligne.action))
            );
            bas = b.1 + b.3;
        }
        assert!(p
            .pied
            .iter()
            .all(|b| b.2 .3 >= 48.0 && b.2 .1 >= bas - 0.01));
        assert_eq!(
            panneau::sous(&p, (x + w / 2.0, y + 10.0)),
            Some(None),
            "sa tête"
        );
    }
}

/// Quarante tableaux : le panneau reste dans l'écran, montre celui qu'on regarde, et ouvre la liste entière.
#[test]
fn neuve_708_quarante_tableaux_tiennent_dans_l_ecran() {
    let mut app = allumee();
    for n in 2..=40 {
        app.store.add_board(format!("Tableau {n}"));
    }
    // Le dernier : le plus loin de ce que la liste abrégée montre.
    let dernier = app.store.onglets().last().expect("quarante").0.to_string();
    app.store
        .try_set_active_board_id(dernier)
        .expect("il y est");
    toucher(&mut app, NOM);
    choisir(&mut app, MenuAction::Tableaux);
    let p = panneau::placer(&app.store, &app.ui, app.ui.onglets.menu.as_ref(), ECRAN);
    let p = p.expect("le panneau");
    assert!(p.boite.1 + p.boite.3 <= ECRAN.1);
    let ici: Vec<_> = p.groupes[0].lignes.iter().filter(|l| l.ici).collect();
    let ouvert = app.store.onglets().position(|o| o.2).expect("un tableau");
    assert_eq!(ici.len(), 1);
    assert_eq!(ici[0].action, MenuAction::AllerALOnglet(ouvert));
    choisir(&mut app, MenuAction::TousLesTableaux);
    assert_eq!(menu(&app).len(), 40);
}

/// À côté, il se ferme, et le clic ne va pas plus loin ; sur sa tête, il reste.
#[test]
fn neuve_708_un_clic_a_cote_ferme_le_panneau() {
    let mut app = allumee();
    toucher(&mut app, NOM);
    toucher(&mut app, (100.0, 60.0));
    assert!(app.ui.context_menu_at.is_some(), "sa tête");
    toucher(&mut app, (1_200.0, 400.0));
    assert!(app.ui.context_menu_at.is_none());
    assert_eq!(app.store.compte_de_la_selection(), 0, "rien n'a traversé");
    toucher(&mut app, NOM);
    toucher(&mut app, NOM);
    assert!(app.ui.context_menu_at.is_none(), "le nom le referme");
}

/// Étroite, la bande n'a pas la place de la mise à jour : elle est en tête du menu.
#[test]
fn neuve_708_etroite_la_mise_a_jour_est_dans_le_menu() {
    use crate::ui::ligne_de_mise_a_jour::Ligne;
    let mut app = allumee();
    app.ui.mise_a_jour = Some(Ligne::Injoignable(crate::mise_a_jour::cycle::Cause::Reseau));
    let dans_la_bande = |app: &GlucoseApp| {
        let bout = crate::ui::onglets::bout(&app.store, &app.ui, &app.renderer.typography, ECRAN.0);
        bout.ligne.is_some()
    };
    assert!(dans_la_bande(&app));
    toucher(&mut app, NOM);
    assert!(menu(&app).iter().all(|e| e.0 != MenuAction::MiseAJour));
    app.ui.context_menu_at = None;
    app.ui.neuve.as_mut().expect("allumée").etroite = true;
    assert!(!dans_la_bande(&app));
    app.ouvrir_le_menu_du_nom();
    let mut entrees = menu(&app).into_iter();
    let maj = entrees
        .rfind(|e| e.0 == MenuAction::MiseAJour)
        .expect("sa ligne");
    assert!(maj.1.contains("pas de réseau"));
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
    let haut = rangee::placer(&app.store, &app.ui, &app.renderer.typography, ECRAN)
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

/// **Chaque geste de la ligne fait ce qu'il dit** : écrire, colorer, supprimer.
#[test]
fn neuve_708_les_gestes_d_un_choix() {
    let couleur = |app: &GlucoseApp| {
        app.store
            .couleurs_choisies()
            .first()
            .copied()
            .flatten()
            .map(str::to_string)
    };
    let mut app = allumee();
    app.store.select_annotation("fond".into(), false);
    image(&mut app);
    let ou = la_case(&app, "Teinte");
    toucher(&mut app, ou);
    assert_eq!(couleur(&app).as_deref(), crate::ui::couleurs::teinte(0));
    let ou = la_case(&app, "Par défaut");
    toucher(&mut app, ou);
    assert_eq!(couleur(&app), None);
    let ou = la_case(&app, "Écrire");
    toucher(&mut app, ou);
    let ecrit = app.editing_session.as_ref().map(|s| s.ann_id.clone());
    assert_eq!(ecrit.as_deref(), Some("fond"));

    let mut app = allumee();
    app.store.select_annotation("fond".into(), false);
    image(&mut app);
    let ou = la_case(&app, "Supprimer");
    toucher(&mut app, ou);
    assert!(app
        .store
        .active_board()
        .expect("un tableau")
        .annotation("fond")
        .is_none());
}

/// **« Couleur » ouvre les couleurs au-dessus de la rangée**, en grandes cases, étroite ou large ; le même mot les referme, et lâcher
/// le choix aussi. La roue se pose au-dessus.
#[test]
fn neuve_708_couleur_ouvre_les_couleurs() {
    for (ecran, choisi) in [((360.0, 780.0), "fond"), ((1_000.0, 780.0), "m")] {
        let mut app = allumee();
        let tableau = app.store.project.active_board_id.clone();
        let membrane = Annotation::membrane("m", 0.0, 0.0, 300.0, 200.0);
        app.store.add_annotation(&tableau, membrane);
        app.store.clear_selection();
        app.store.select_annotation(choisi.into(), false);
        let suivre = |app: &mut GlucoseApp| {
            let typo = &app.renderer.typography;
            crate::ui::neuve::decider(&mut app.ui, typo, &app.store, ecran);
        };
        let rangee = |app: &GlucoseApp| {
            let typo = &app.renderer.typography;
            rangee::placer(&app.store, &app.ui, typo, ecran).expect("la rangée")
        };
        let toucher = |app: &mut GlucoseApp, mot: &str| {
            let c = rangee(app)
                .cases
                .into_iter()
                .find(|c| c.mot == mot)
                .expect(mot)
                .boite;
            let ici = (f64::from(c.0 + c.2 / 2.0), f64::from(c.1 + c.3 / 2.0));
            app.handle_cursor_moved(PhysicalPosition::new(ici.0, ici.1));
            app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
            app.handle_mouse_up(MouseButton::Left);
            suivre(app);
        };
        let grandes = |app: &GlucoseApp| {
            let r = rangee(app);
            let teintes = r
                .cases
                .iter()
                .filter(|c| matches!(c.forme, rangee::Forme::Teinte(_)));
            teintes
                .filter(|c| c.boite.2 >= 48.0 && c.boite.3 >= 48.0)
                .count()
        };
        suivre(&mut app);
        let (ferme, six) = (rangee(&app), rangee(&app).cases.len());
        assert_eq!(grandes(&app), 0);
        toucher(&mut app, "Couleur");
        assert_eq!(grandes(&app), 9, "celle d'origine et les huit");
        let ouvert = rangee(&app);
        assert!(ouvert.plaque.1 > 0.0 && ouvert.plaque.1 < ferme.plaque.1);
        let bas = |r: &rangee::Rangee| r.cases.last().expect("Chercher").boite;
        assert_eq!(bas(&ouvert), bas(&ferme), "les six ne bougent pas");
        toucher(&mut app, "Teinte");
        assert_eq!(
            app.store.couleurs_choisies()[0],
            crate::ui::couleurs::teinte(0)
        );
        assert_eq!(grandes(&app), 9, "on en essaie une autre");
        toucher(&mut app, "Une autre couleur");
        let visible = app.ui.ecran_visible(ecran);
        let (roue, typo) = (
            app.ui.roue.as_ref().expect("la roue"),
            &app.renderer.typography,
        );
        let sous = crate::ui::roue::sous_la_roue(roue, &app.store, typo, (visible, 1.0));
        assert_eq!(sous.expect("sa place").1, ouvert.plaque.1);
        app.ui.roue = None;
        toucher(&mut app, "Couleur");
        assert_eq!(rangee(&app).cases.len(), six);
        toucher(&mut app, "Couleur");
        app.store.clear_selection();
        suivre(&mut app);
        app.store.select_annotation(choisi.into(), false);
        suivre(&mut app);
        assert_eq!(grandes(&app), 0, "un autre choix les trouve fermées");
    }
}

mod contours;
mod dessus;

/// **La minicarte ne redit pas l'écran** (fiche 725) : tout se voit, elle n'est pas là ; un texte dehors, et la voilà. L'ancienne
/// interface la montre toujours.
#[test]
fn minicarte_725_dans_la_neuve_elle_attend_que_quelque_chose_soit_dehors() {
    let mut app = allumee();
    let tableau = app.store.project.active_board_id.clone();
    let la = |app: &mut GlucoseApp| {
        app.une_image_sans_fenetre((ECRAN.0 as u32, ECRAN.1 as u32));
        let visible = app.ui.ecran_visible(ECRAN);
        (visible.minicarte_tient, visible.minicarte_opacite > 0.0)
    };
    assert_eq!(
        la(&mut app),
        (true, true),
        "un texte plus grand que l'écran"
    );
    app.store.remove_annotations(&tableau, &["fond"]);
    app.ui.minicarte.presence = Default::default();
    assert_eq!(la(&mut app), (false, false), "vide");
    let texte = Annotation::text("petit", 300.0, 300.0, "un texte");
    app.store.add_annotation(&tableau, texte);
    assert_eq!(la(&mut app), (false, false), "il se voit");
    for (x, y) in [
        (-10.0, 300.0),
        (300.0, -10.0),
        (1_430.0, 300.0),
        (300.0, 890.0),
    ] {
        app.store.set_viewport(&tableau, vue(x - 300.0, y - 300.0));
        assert_eq!(la(&mut app), (true, true), "coupé à {x}, {y}");
    }
    app.store.set_viewport(&tableau, vue(0.0, 0.0));
    app.basculer_l_interface();
    assert_eq!(la(&mut app), (true, true), "l'ancienne");
}

fn vue(x: f64, y: f64) -> glucose_core::types::Viewport {
    glucose_core::types::Viewport { x, y, scale: 1.0 }
}

/// **Au premier lancement, le titre de l'accueil se lit** (fiche 725) : au téléphone, il passait sous la bande, plus haute que
/// celle qu'on avait mesurée.
#[test]
fn accueil_725_dans_la_neuve_etroite_son_titre_n_est_pas_sous_la_bande() {
    for ecran in [(393.0, 873.0), (1_440.0, 900.0)] {
        let mut app = GlucoseApp::new();
        app.ui.neuve = Some(Default::default());
        app.montrer_l_accueil(ecran);
        let boite = app.store.content_bounds("main").expect("l'accueil");
        let vue = app.store.viewport().boite_a_l_ecran(boite);
        let typo = &app.renderer.typography;
        crate::ui::neuve::decider(&mut app.ui, typo, &app.store, ecran);
        let bande = f64::from(app.ui.header_height());
        let ecart = vue.top - bande * 1.5;
        assert!(
            ecart.abs() < 0.01,
            "{ecran:?} : la bande, sa marge, et {ecart}"
        );
        let (droite, bas) = (vue.left + vue.width, vue.top + vue.height);
        let visible = app.ui.ecran_visible(ecran);
        assert!(droite <= f64::from(visible.w) && bas <= f64::from(visible.h));
    }
}
