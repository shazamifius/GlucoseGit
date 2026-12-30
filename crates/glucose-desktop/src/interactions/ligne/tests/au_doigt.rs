//! COLLER-445 : tenir un champ au doigt propose « Coller », et le texte va dans ce champ, jamais sur le tableau.

use super::*;
use crate::ui::context_menu::layout_context_menu;
use crate::ui::onglets::MenuDesOnglets;
use winit::event::{Touch, TouchPhase};

const AU_DOIGT: [&str; 7] = [
    "onglet",
    "domaine",
    "jalon",
    "nombre",
    "couleur",
    "discussion",
    "question",
];

/// Ce champ ouvert, comme [`ouvert`], son panneau à l'écran.
fn a_l_ecran(champ: &str) -> GlucoseApp {
    let mut app = ouvert(champ);
    let dock = &mut app.dock_manager;
    match champ {
        "jalon" => dock.toggle_tab(TabId::Temps),
        "domaine" => {
            app.apply_domain_intent(crate::dock::domains::DomainIntent::Create);
            let nom = app.dock_manager.domains.rename.as_mut();
            nom.expect("le domaine neuf se nomme").entry = TextEntry::new("12");
        }
        _ => {}
    }
    app
}

fn doigt(app: &mut GlucoseApp, phase: TouchPhase, (x, y): (f64, f64)) {
    app.toucher(&Touch {
        device_id: winit::event::DeviceId::dummy(),
        phase,
        location: winit::dpi::PhysicalPosition::new(x, y),
        force: None,
        id: 1,
    });
}

fn toucher(app: &mut GlucoseApp, ici: (f64, f64)) {
    doigt(app, TouchPhase::Started, ici);
    doigt(app, TouchPhase::Ended, ici);
}

/// Le doigt se pose, l'échéance passe, il se lève.
fn tenir(app: &mut GlucoseApp, ici: (f64, f64)) {
    doigt(app, TouchPhase::Started, ici);
    let appui = app.toucher.appui.as_mut().expect("un doigt posé attend");
    appui.echeance = std::time::Instant::now();
    while app.attente_de_l_appui().is_some() {}
    doigt(app, TouchPhase::Ended, ici);
}

/// Un point du champ, et un point du même écran qui n'est dans aucun.
fn dedans_et_dehors(app: &GlucoseApp) -> ((f64, f64), (f64, f64)) {
    let (l, h) = app.taille_de_la_fenetre();
    let points = (0..h as usize / 4).flat_map(|y| {
        (0..l as usize / 4).map(move |x| (x as f64 * 4.0 + 1.0, y as f64 * 4.0 + 1.0))
    });
    let (oui, non): (Vec<_>, Vec<_>) = points.partition(|p| app.un_champ_sous(*p));
    // Un panneau a plusieurs nombres : celui qu'on tape, s'il y en a un.
    let tape = app.dock_manager.champ.as_ref().map(|c| c.champ());
    let est_tape = |p: &(f64, f64)| tape.is_none() || app.nombre_sous(*p) == tape;
    let oui: Vec<_> = oui.into_iter().filter(est_tape).collect();
    (oui[oui.len() / 2], non[non.len() / 2])
}

/// Le milieu de « Coller ».
fn sur_coller(app: &GlucoseApp) -> (f64, f64) {
    let (at, _) = app.ui.coller.as_ref().expect("« Coller » se propose");
    let (typo, ui) = (&app.renderer.typography, &app.ui);
    let lequel = Some(&MenuDesOnglets::Champ);
    let ecran = app.taille_de_la_fenetre();
    let menu = layout_context_menu(
        &app.store,
        (typo, ui),
        (*at, lequel),
        ecran,
        ui.scale_factor,
        true,
    );
    let (x, y, l, h) = menu.expect("un menu").rect;
    (f64::from(x + l / 2.0), f64::from(y + h / 2.0))
}

fn ecrit(app: &GlucoseApp) -> String {
    match &app.ui.question {
        Some((q, _)) => q.champ.as_ref().expect("un champ").texte.clone(),
        None => app
            .champ_tape()
            .expect("le champ reste ouvert")
            .1
            .to_string(),
    }
}

fn noeuds(app: &GlucoseApp) -> usize {
    app.store
        .active_board()
        .expect("un tableau")
        .annotations
        .len()
}

#[test]
fn coller_445_chaque_champ_tenu_recoit_le_texte_et_le_tableau_rien() {
    for champ in AU_DOIGT {
        let mut app = a_l_ecran(champ);
        let avant = noeuds(&app);
        app.ecrire_presse_papiers("34".into());
        let (dedans, _) = dedans_et_dehors(&app);
        tenir(&mut app, dedans);
        assert_eq!(
            app.ui.context_menu_at, None,
            "{champ} : pas le menu du canevas"
        );
        let coller = sur_coller(&app);
        toucher(&mut app, coller);
        assert_eq!(ecrit(&app), "1234", "{champ}");
        assert!(app.ui.coller.is_none(), "{champ} : le menu se ferme");
        assert_eq!(noeuds(&app), avant, "{champ} : rien sur le tableau");
    }
}

#[test]
fn coller_445_un_nombre_et_une_couleur_refusent_ce_qui_n_y_entre_pas() {
    for champ in ["nombre", "couleur"] {
        let mut app = a_l_ecran(champ);
        app.ecrire_presse_papiers("x7\nz".into());
        let (dedans, _) = dedans_et_dehors(&app);
        tenir(&mut app, dedans);
        let coller = sur_coller(&app);
        toucher(&mut app, coller);
        assert_eq!(ecrit(&app), "127", "{champ}");
    }
}

/// Toucher à côté, ou Échap — le retour d'Android —, ferme le menu et lui seul : le champ garde sa frappe.
#[test]
fn coller_445_fermer_le_menu_ne_touche_rien_d_autre() {
    for champ in AU_DOIGT {
        for echap in [false, true] {
            let mut app = a_l_ecran(champ);
            app.ecrire_presse_papiers("34".into());
            let (dedans, dehors) = dedans_et_dehors(&app);
            tenir(&mut app, dedans);
            assert!(app.ui.coller.is_some(), "{champ}");
            if echap {
                assert!(app.prendre_la_touche(&Key::Named(NamedKey::Escape), true, None));
            } else {
                toucher(&mut app, dehors);
            }
            assert!(app.ui.coller.is_none(), "{champ}");
            assert_eq!(ecrit(&app), "12", "{champ}, Échap : {echap}");
        }
    }
}

/// Tenir ailleurs que dans le champ ne propose rien.
#[test]
fn coller_445_ailleurs_rien_ne_se_propose() {
    for champ in AU_DOIGT {
        let mut app = a_l_ecran(champ);
        let (dedans, dehors) = dedans_et_dehors(&app);
        app.ecrire_presse_papiers("34".into());
        tenir(&mut app, dehors);
        assert!(app.ui.coller.is_none(), "{champ}");
        // Et dedans, quand rien n'est copié.
        crate::interactions::presse_papiers::oublier_le_sien();
        let mut app = a_l_ecran(champ);
        tenir(&mut app, dedans);
        assert!(app.ui.coller.is_none(), "{champ}, rien de copié");
    }
}

/// Un champ de nombre encore fermé s'ouvre quand on le tient, choisi en entier : le collé remplace sa valeur.
#[test]
fn coller_445_un_nombre_ferme_s_ouvre_et_se_remplace() {
    let mut app = a_l_ecran("nombre");
    app.dock_manager.champ = None;
    app.ecrire_presse_papiers("34".into());
    let (dedans, _) = dedans_et_dehors(&app);
    tenir(&mut app, dedans);
    let coller = sur_coller(&app);
    toucher(&mut app, coller);
    assert_eq!(ecrit(&app), "34");
}

/// Une autre application copie ce texte, puis la fenêtre revient : Glucose n'en sait que ce que le système en dit.
fn copier_ailleurs(app: &mut GlucoseApp, texte: &str) {
    let copie =
        crate::interactions::presse_papiers::ouvrir().and_then(|mut p| p.ecrire(texte.into()));
    copie.expect("copié");
    app.evenement_de_la_main(&winit::event::WindowEvent::Focused(true));
}

/// Le milieu du bouton « Coller » de la question, s'il se montre.
fn bouton_de_la_question(app: &GlucoseApp) -> Option<(f64, f64)> {
    let (l, h) = app.taille_de_la_fenetre();
    let ecran = app.ui.ecran_visible((l, h)).cotes();
    let (question, _) = app.ui.question.as_ref()?;
    let typo = &app.renderer.typography;
    let (x, y, w, h) =
        crate::ui::question::placer(question, typo, ecran, app.ui.scale_factor).coller?;
    Some((f64::from(x + w / 2.0), f64::from(y + h / 2.0)))
}

/// **Sa scène** : « Rejoindre un canevas » est ouverte, le code se copie ensuite dans un message, et se colle d'un toucher —
/// clavier sorti ou rentré, sans que la question se ferme.
#[test]
fn coller_445_un_code_copie_apres_se_colle_d_un_toucher() {
    for clavier in [0.0, 300.0] {
        crate::interactions::presse_papiers::oublier_le_sien();
        let mut app = a_l_ecran("question");
        app.ui.marges.clavier = clavier;
        app.ui.question.as_mut().expect("la question").0.champ = Some(TextEntry::new(""));
        assert_eq!(bouton_de_la_question(&app), None, "rien n'est copié");
        copier_ailleurs(&mut app, "glucose-ecrire-abc");
        let ici = bouton_de_la_question(&app).expect("« Coller » se montre");
        assert!(
            !app.un_champ_sous(ici),
            "un bouton, pas le champ : le tenir n'ouvre aucun menu"
        );
        toucher(&mut app, ici);
        assert_eq!(ecrit(&app), "glucose-ecrire-abc", "clavier : {clavier}");
        assert_eq!(
            bouton_de_la_question(&app),
            None,
            "le champ n'est plus vide"
        );
        // Un second toucher, au même endroit, tombe dans le champ : rien ne part.
        toucher(&mut app, ici);
        assert_eq!(ecrit(&app), "glucose-ecrire-abc");
    }
}

/// Glisser hors du bouton avant de se lever ne colle rien.
#[test]
fn coller_445_partir_du_bouton_ne_colle_rien() {
    let mut app = a_l_ecran("question");
    app.ui.question.as_mut().expect("la question").0.champ = Some(TextEntry::new(""));
    copier_ailleurs(&mut app, "34");
    let ici = bouton_de_la_question(&app).expect("« Coller » se montre");
    doigt(&mut app, TouchPhase::Started, ici);
    doigt(&mut app, TouchPhase::Moved, (ici.0, ici.1 - 200.0));
    doigt(&mut app, TouchPhase::Ended, (ici.0, ici.1 - 200.0));
    assert_eq!(ecrit(&app), "");
}

/// La palette cherche : son champ vide ne propose rien, même quand un texte est copié.
#[test]
fn coller_445_la_palette_n_en_porte_pas() {
    let mut app = GlucoseApp::new();
    copier_ailleurs(&mut app, "34");
    app.ouvrir_la_palette(crate::commandes::palette::But::Lancer);
    assert!(app
        .ui
        .question
        .as_ref()
        .is_some_and(|(q, _)| q.champ.is_some()));
    assert_eq!(bouton_de_la_question(&app), None);
}

/// Le champ vide de la discussion le montre aussi, et rien ne s'envoie.
#[test]
fn coller_445_la_discussion_le_montre_et_n_envoie_rien() {
    let mut app = a_l_ecran("discussion");
    app.dock_manager.discussion.entree = TextEntry::new("");
    app.dock_manager.discussion.tape = false;
    let bouton = |app: &GlucoseApp| {
        let (l, h) = app.taille_de_la_fenetre();
        let points = (0..h as usize / 4).flat_map(|y| (0..l as usize / 4).map(move |x| (x, y)));
        let points = points.map(|(x, y)| (x as f32 * 4.0 + 1.0, y as f32 * 4.0 + 1.0));
        let sur: Vec<_> = points
            .filter(|(x, y)| app.sur_le_coller_de_la_discussion(*x, *y))
            .collect();
        sur.get(sur.len() / 2)
            .map(|(x, y)| (f64::from(*x), f64::from(*y)))
    };
    assert_eq!(bouton(&app), None, "rien n'est copié");
    copier_ailleurs(&mut app, "34");
    let (champ, _) = dedans_et_dehors(&app);
    assert_eq!(bouton(&app), None, "à la souris, « Ctrl+V » suffit");
    toucher(&mut app, champ);
    let ici = bouton(&app).expect("« Coller » se montre à un doigt");
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(3.0, 3.0));
    assert_eq!(bouton(&app), None, "la souris est revenue");
    toucher(&mut app, champ);
    app.dock_manager.discussion.tape = false;
    toucher(&mut app, ici);
    assert_eq!(app.dock_manager.discussion.entree.texte, "34");
    assert!(app.dock_manager.discussion.tape, "on y écrit la suite");
    assert_eq!(bouton(&app), None);
    toucher(&mut app, ici);
    assert_eq!(
        app.dock_manager.discussion.entree.texte, "34",
        "rien n'est parti"
    );
}

impl GlucoseApp {
    fn sur_le_coller_de_la_discussion(&self, x: f32, y: f32) -> bool {
        let (l, h) = self.taille_de_la_fenetre();
        let (dock, ecran) = (&self.dock_manager, self.screen_frame(l, h));
        let p = crate::params::Pointer { x, y };
        crate::dock::panneau_sous(dock, &self.store, ecran, p).is_some_and(|(_, cadre)| {
            let l = crate::dock::discussion::layout_discussion_panel(cadre, &dock.discussion);
            l.coller.is_some_and(|c| c.contains(x, y))
        })
    }
}
