//! **DISCUSSION-3 — la conversation finit avec son document** (fiche 692) : ce que l'IA a lu d'un document ne part plus
//! chez Google une fois qu'on l'a quitté, et rien de ce qu'elle demandait pour lui ne se fait dans le suivant.

use crate::agents::json::Json;
use crate::agents::Boite;
use crate::app::agents::Agents;
use crate::app::GlucoseApp;
use crate::dock::discussion::{layout_discussion_panel, DiscussionIntent, Message, LARGEUR};
use crate::ia::bascule::Bascule;
use crate::ia::discussion::{executer, Conversation, EnRoute, Evenement};
use crate::ia::gemini::{self, AppelDuModele};
use crate::params::ScaledRect;
use crate::typography::{Face, Typography};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::Arc;

/// Une conversation où l'IA a lu un secret, et sait déjà quels modèles la clé ouvre.
fn qui_a_lu() -> Conversation {
    let mut c = Conversation::nouvelle("k".into());
    c.histoire
        .push(gemini::de_l_utilisateur(vec![gemini::texte("le secret")]));
    c.bascule = Some(Bascule::nouvelle(Vec::new()));
    c
}

/// Un Glucose où l'on vient de parler à l'IA.
fn app_qui_a_parle() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.lancement.agents.conversation = Some(qui_a_lu());
    let ui = &mut app.dock_manager.discussion;
    ui.dire(Message::Moi("que dit ce tableau ?".into()));
    ui.entree.texte = "et la suite".into();
    app
}

fn ce_qui_repartirait(app: &GlucoseApp) -> usize {
    let c = app.lancement.agents.conversation.as_ref();
    c.map_or(0, |c| c.histoire.len())
}

#[test]
fn discussion_692_un_autre_document_repart_de_zero_et_le_dit() {
    let mut app = app_qui_a_parle();
    app.adopter_un_document_vierge();
    assert_eq!(ce_qui_repartirait(&app), 0, "rien du premier ne repart");
    let garde = app.lancement.agents.conversation.as_ref();
    assert!(
        garde.is_some_and(|c| c.bascule.is_some()),
        "les modèles ne se relisent pas"
    );
    let ui = &app.dock_manager.discussion;
    assert_eq!(ui.messages.len(), 2, "ce qui s'est dit se lit encore");
    assert!(matches!(&ui.messages[1], Message::Note(n) if n.contains("Autre document")));
    assert_eq!(ui.entree.texte, "et la suite", "ce qu'il écrivait reste");
    // Rien de neuf ne s'est dit : le document d'après n'a rien à annoncer.
    app.adopter_un_document_vierge();
    assert_eq!(app.dock_manager.discussion.messages.len(), 2);
}

/// Une question en route garde l'histoire sur son fil : elle ne doit pas la rapporter.
#[test]
fn discussion_692_une_question_en_route_ne_rapporte_rien() {
    let mut app = GlucoseApp::new();
    let (tx, evenements) = channel();
    let arret = Arc::new(AtomicBool::new(false));
    app.lancement.agents.discussion = Some(EnRoute {
        evenements,
        arret: arret.clone(),
    });
    app.dock_manager.discussion.en_cours = Some("Gemini".into());
    app.adopter_un_document_vierge();
    assert!(arret.load(Ordering::SeqCst), "le fil sait qu'il doit finir");
    let _ = tx.send(Evenement::Fin {
        conversation: qui_a_lu(),
        erreur: None,
    });
    app.suivre_la_discussion();
    assert_eq!(ce_qui_repartirait(&app), 0);
    assert_eq!(app.dock_manager.discussion.en_cours, None);
}

/// **Un geste demandé pour un document ne se fait pas dans le suivant**, même déjà déposé.
#[test]
fn discussion_692_un_geste_demande_avant_ne_se_fait_pas_apres() {
    for change in [false, true] {
        let mut app = GlucoseApp::new();
        let (depose, arrive) = channel();
        let boite = Boite::nouvelle(Arc::new(move || {
            let _ = depose.send(());
        }));
        app.lancement.agents = Agents::avec_la_boite(boite.clone());
        let arret = Arc::new(AtomicBool::new(false));
        app.lancement.agents.discussion = Some(EnRoute {
            evenements: channel().1,
            arret: arret.clone(),
        });
        let fil = std::thread::spawn(move || {
            let appel = AppelDuModele {
                id: None,
                nom: "glucose_poser_texte".into(),
                arguments: Json::lire(r#"{"id":"venu-d-avant","texte":"x"}"#).expect("du JSON"),
            };
            executer(&boite, "Gemini", &appel, &arret)
        });
        arrive.recv().expect("l'appel est déposé");
        if change {
            app.adopter_un_document_vierge();
        }
        app.suivre_les_agents();
        let tableau = app.store.project.active_board_id.clone();
        let pose = app.store.project.annotation(&tableau, "venu-d-avant");
        assert_eq!(pose.is_some(), !change, "document changé : {change}");
        assert_eq!(fil.join().expect("le fil finit").is_err(), change);
    }
}

#[test]
fn discussion_692_le_bouton_oublie_tout_sauf_ce_qu_on_ecrit() {
    let mut app = app_qui_a_parle();
    app.agir_dans_la_discussion(DiscussionIntent::Recommencer);
    assert_eq!(ce_qui_repartirait(&app), 0);
    let ui = &app.dock_manager.discussion;
    assert!(ui.messages.is_empty() && ui.lignes.is_empty());
    assert_eq!(ui.entree.texte, "et la suite");
}

/// **Le bouton se montre quand il a quelque chose à oublier**, sous le pied, dans le tiroir ; ses mots et ceux du pied
/// tiennent, du plus petit au plus gros texte.
#[test]
fn discussion_692_le_bouton_et_le_pied_tiennent_dans_le_tiroir() {
    use crate::dock::discussion::{click_discussion_panel, hauteur_naturelle, paint, DiscussionUi};
    let typo = Typography::new();
    let mut ui = DiscussionUi::default();
    for scale in [0.0, 1.0, 1.5, f32::MAX].map(crate::theme::clamp_ui_scale) {
        ui.messages.clear();
        let cadre = ScaledRect {
            x: 0.0,
            y: 0.0,
            w: LARGEUR * scale,
            h: 400.0 * scale,
            scale,
        };
        assert!(layout_discussion_panel(cadre, &ui).recommencer.is_none());
        ui.dire(Message::Moi("bonjour".into()));
        let l = layout_discussion_panel(cadre, &ui);
        let bouton = l.recommencer.expect("il se montre");
        assert!(bouton.y >= l.pied.1 + 8.5 * 1.2 * scale, "sous le pied");
        assert!(bouton.y + bouton.h <= hauteur_naturelle(&ui, LARGEUR * scale, scale));
        let large = |t: &str, taille: f32| typo.measure_text(t, taille * scale, Face::Regular).0;
        assert!(large(paint::RECOMMENCER, 10.5) + 12.0 * scale <= bouton.w);
        let place = l.bouton.x + l.bouton.w - l.pied.0;
        let pied = large(paint::PIED, 8.5);
        assert!(pied <= place, "le pied : {pied} contre {place}, à {scale}");
        let au_milieu = crate::params::Pointer {
            x: bouton.x + bouton.w / 2.0,
            y: bouton.y + bouton.h / 2.0,
        };
        assert_eq!(
            click_discussion_panel(&ui, &l, au_milieu),
            Some(DiscussionIntent::Recommencer)
        );
    }
}

/// La fenêtre dit ce qui part avant qu'on discute.
#[test]
fn discussion_692_la_fenetre_dit_ce_qui_part_chez_google() {
    let mut app = GlucoseApp::new();
    app.montrer_l_api_publique(None);
    let (question, _) = app.ui.question.as_ref().expect("la fenêtre");
    assert!(question
        .texte
        .contains("toute la conversation part chez Google"));
}
