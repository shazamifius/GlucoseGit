//! **DISCUSSION-3 — la conversation reste à son document** (🐞 522 à 524, fiche 693) : on ouvre un second document, rien
//! du premier ne part chez Google, rien de ce qu'il demandait ne se fait ; on revient, tout est là.

use crate::agents::json::Json;
use crate::agents::Boite;
use crate::app::agents::Agents;
use crate::app::GlucoseApp;
use crate::dock::discussion::{layout_discussion_panel, DiscussionIntent, Message, AVANT, LARGEUR};
use crate::ia::bascule::Bascule;
use crate::ia::discussion::{demander, executer, Conversation, EnRoute, Evenement};
use crate::ia::gemini::{self, AppelDuModele};
use crate::ia::modeles::{Fournisseur, Modele};
use crate::params::{Pointer, ScaledRect};
use crate::typography::{Face, Typography};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;

/// Une bascule où un modèle est prêt à répondre.
fn un_modele() -> Bascule {
    Bascule::nouvelle(vec![Modele {
        fournisseur: Fournisseur::Google,
        id: "a".into(),
        nom: "Alpha".into(),
        rang: 0,
    }])
}

/// Une conversation où l'IA a lu un secret, et sait déjà quels modèles la clé ouvre.
fn qui_a_lu() -> Conversation {
    let mut c = Conversation::nouvelle("k".into());
    c.histoire
        .push(gemini::de_l_utilisateur(vec![gemini::texte("le secret")]));
    c.bascule = Some(un_modele());
    c
}

/// Ouvre un document de ce nom, puis laisse passer un tour de boucle — l'identité arrive après le document, comme au vrai.
fn ouvrir(app: &mut GlucoseApp, nom: &str) {
    app.adopter_un_document_vierge();
    app.store.identite = nom.into();
    app.suivre_la_discussion();
}

/// Un Glucose où l'on vient de parler à l'IA, dans le document « a ».
fn app_qui_a_parle() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    ouvrir(&mut app, "a");
    app.lancement.agents.conversation = Some(qui_a_lu());
    let ui = &mut app.dock_manager.discussion;
    ui.dire(Message::Moi("que dit ce tableau ?".into()));
    ui.entree.texte = "et la suite".into();
    app
}

/// Une question en route, que l'épreuve nourrit à la place du fil.
fn en_route(app: &mut GlucoseApp) -> (Sender<Evenement>, Arc<AtomicBool>) {
    let (tx, evenements) = channel();
    let arret = Arc::new(AtomicBool::new(false));
    app.lancement.agents.discussion = Some(EnRoute {
        evenements,
        arret: arret.clone(),
    });
    app.dock_manager.discussion.en_cours = Some("Alpha".into());
    (tx, arret)
}

fn ce_qui_repartirait(app: &GlucoseApp) -> usize {
    let c = app.lancement.agents.conversation.as_ref();
    c.map_or(0, |c| c.histoire.len())
}

/// Ce que le tiroir montre : combien de messages, et ce qui s'écrit.
fn montre(app: &GlucoseApp) -> (usize, &str) {
    let ui = &app.dock_manager.discussion;
    (ui.messages.len(), ui.entree.texte.as_str())
}

/// **La règle du 522** : on ouvre un second document, rien du premier ne part — ni l'histoire, ni le brouillon.
#[test]
fn discussion_693_rien_du_premier_ne_part_avec_le_second_et_revenir_le_retrouve() {
    let mut app = app_qui_a_parle();
    ouvrir(&mut app, "b");
    assert_eq!(ce_qui_repartirait(&app), 0, "rien du premier ne repart");
    assert_eq!(
        montre(&app),
        (0, ""),
        "ni ce qui s'est dit, ni le brouillon"
    );
    let garde = app.lancement.agents.conversation.as_ref();
    assert!(
        garde.is_some_and(|c| c.bascule.is_some()),
        "les modèles ne se relisent pas"
    );
    // Le second a la sienne ; puis chacun retrouve la sienne.
    app.dock_manager.discussion.entree.texte = "bonjour".into();
    ouvrir(&mut app, "a");
    assert_eq!(ce_qui_repartirait(&app), 1);
    assert_eq!(montre(&app), (1, "et la suite"));
    ouvrir(&mut app, "b");
    assert_eq!(ce_qui_repartirait(&app), 0);
    assert_eq!(montre(&app), (0, "bonjour"));
}

/// **Par de vrais fichiers** : le chemin que prend « Ouvrir ».
#[test]
fn discussion_693_deux_fichiers_gardent_chacun_leur_conversation() {
    use crate::persist::disque::tests::{application, dossier};
    let d = dossier("discussion-693");
    let (a, b) = (d.join("a.glucose"), d.join("b.glucose"));
    for f in [&a, &b] {
        let mut ecrivain = application(&d);
        ecrivain.disque.depart = Some(glucose_core::synth::witness().project);
        ecrivain.save_to(f.clone());
    }
    let mut app = application(&d);
    let ouvrir = |app: &mut GlucoseApp, f: &std::path::Path| {
        app.ouvrir_et_dire(f.to_path_buf());
        assert_eq!(app.project_path.as_deref(), Some(f));
        app.suivre_la_discussion();
    };
    ouvrir(&mut app, &a);
    app.lancement.agents.conversation = Some(qui_a_lu());
    app.dock_manager.discussion.dire(Message::Moi("?".into()));
    ouvrir(&mut app, &b);
    assert_eq!((ce_qui_repartirait(&app), montre(&app)), (0, (0, "")));
    ouvrir(&mut app, &a);
    assert_eq!((ce_qui_repartirait(&app), montre(&app)), (1, (1, "")));
}

/// **« Arrêter » arrête à l'instant** (🐞 524) : ce que le fil dit après n'est plus lu, une autre question peut partir, et la
/// conversation repart du dernier tour fini, où l'IA lit que la demande est retirée.
#[test]
fn discussion_693_arreter_arrete_a_l_instant() {
    let mut app = app_qui_a_parle();
    app.lancement.agents.conversation = None;
    let (tx, arret) = en_route(&mut app);
    tx.send(Evenement::Tour(qui_a_lu())).expect("il écoute");
    app.agir_dans_la_discussion(DiscussionIntent::Arreter);
    assert!(arret.load(Ordering::SeqCst), "le fil sait qu'il doit finir");
    assert!(tx.send(Evenement::Demande("Alpha".into())).is_err());
    let agents = &app.lancement.agents;
    assert!(agents.discussion.is_none(), "la suivante peut partir");
    let histoire = &agents.conversation.as_ref().expect("gardée").histoire;
    assert_eq!(
        histoire.len(),
        1,
        "deux messages de lui de suite n'en font qu'un"
    );
    let lu = format!("{histoire:?}");
    assert!(lu.contains("le secret") && lu.contains("ne la reprends pas"));
    assert_eq!(app.dock_manager.discussion.en_cours, None);
    let dit = app.dock_manager.discussion.messages.last();
    assert!(matches!(dit, Some(Message::Note(n)) if n.starts_with("Arrêté")));
}

/// **Quitter le document arrête sa question** ; ce qui s'en est dit reste avec lui, pas dans le suivant.
#[test]
fn discussion_693_une_question_en_route_s_arrete_avec_son_document() {
    let mut app = app_qui_a_parle();
    app.lancement.agents.conversation = None;
    let (tx, arret) = en_route(&mut app);
    tx.send(Evenement::Tour(qui_a_lu())).expect("il écoute");
    ouvrir(&mut app, "b");
    assert!(arret.load(Ordering::SeqCst), "le fil sait qu'il doit finir");
    assert!(app.lancement.agents.discussion.is_none());
    assert_eq!((ce_qui_repartirait(&app), montre(&app)), (0, (0, "")));
    assert_eq!(app.dock_manager.discussion.en_cours, None);
    ouvrir(&mut app, "a");
    let attendu = (1, (2, "et la suite"));
    assert_eq!((ce_qui_repartirait(&app), montre(&app)), attendu);
}

/// **Une question arrêtée ne part plus**, pas même au modèle suivant quand le premier a refusé.
#[test]
fn discussion_693_une_question_arretee_ne_demande_plus_rien_a_google() {
    // Parti, l'appel tombe ici, avant le réseau.
    let dire: &dyn Fn(Evenement) = &|e| panic!("rien ne devait partir : {e:?}");
    let arret = AtomicBool::new(true);
    let issue = demander("k", &mut un_modele(), "{}", dire, &arret);
    assert_eq!(
        issue.map(|_| ()),
        Err("la question est arrêtée".to_string())
    );
}

/// **Un geste demandé ne se fait plus** une fois « Arrêter » touché, ni dans le document suivant, même déjà déposé.
#[test]
fn discussion_693_un_geste_demande_avant_ne_se_fait_pas_apres() {
    #[derive(Debug, PartialEq)]
    enum Fin {
        Rien,
        Arreter,
        Ouvrir,
    }
    for comment in [Fin::Rien, Fin::Arreter, Fin::Ouvrir] {
        let mut app = GlucoseApp::new();
        let (depose, arrive) = channel();
        let boite = Boite::nouvelle(Arc::new(move || {
            let _ = depose.send(());
        }));
        app.lancement.agents = Agents::avec_la_boite(boite.clone());
        let (_tx, arret) = en_route(&mut app);
        let fil = std::thread::spawn(move || {
            let appel = AppelDuModele {
                id: None,
                nom: "glucose_poser_texte".into(),
                arguments: Json::lire(r#"{"id":"venu-d-avant","texte":"x"}"#).expect("du JSON"),
            };
            executer(&boite, "Gemini", &appel, &arret)
        });
        arrive.recv().expect("l'appel est déposé");
        match comment {
            Fin::Rien => {}
            Fin::Arreter => app.agir_dans_la_discussion(DiscussionIntent::Arreter),
            Fin::Ouvrir => app.adopter_un_document_vierge(),
        }
        app.suivre_les_agents();
        let tableau = app.store.project.active_board_id.clone();
        let pose = app.store.project.annotation(&tableau, "venu-d-avant");
        let seul = comment == Fin::Rien;
        assert_eq!(pose.is_some(), seul, "{comment:?}");
        assert_eq!(fil.join().expect("le fil finit").is_ok(), seul);
    }
}

#[test]
fn discussion_693_nouvelle_conversation_oublie_tout_sauf_ce_qu_on_ecrit() {
    let mut app = app_qui_a_parle();
    app.agir_dans_la_discussion(DiscussionIntent::Recommencer);
    assert_eq!(ce_qui_repartirait(&app), 0);
    assert_eq!(montre(&app), (0, "et la suite"));
    // Oubliée pour de bon : aller et revenir ne la rend pas.
    ouvrir(&mut app, "b");
    ouvrir(&mut app, "a");
    assert_eq!(ce_qui_repartirait(&app), 0);
    assert_eq!(montre(&app), (0, "et la suite"));
}

/// **Ce qui part se lit avant la première question**, dans le tiroir et dans la fenêtre qui l'ouvre, avec le chemin des
/// conditions de Google ; une fois qu'on a parlé, le tiroir ne le redit plus.
#[test]
fn discussion_693_ce_qui_part_se_lit_avant_la_premiere_question() {
    for dit in ["chez Google", "adultes", "compte payant", "relire"] {
        assert!(AVANT.contains(dit), "{dit}");
    }
    let mut app = GlucoseApp::new();
    let lu = |app: &GlucoseApp| {
        let lignes = app.dock_manager.discussion.lignes.iter();
        lignes
            .map(|l| l.texte.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    };
    app.suivre_la_discussion();
    assert_eq!(lu(&app), AVANT);
    app.dock_manager.discussion.dire(Message::Note("n".into()));
    app.suivre_la_discussion();
    assert!(
        lu(&app).starts_with(AVANT),
        "une note n'est pas une question"
    );
    app.dock_manager.discussion.dire(Message::Moi("m".into()));
    app.suivre_la_discussion();
    assert!(!lu(&app).contains("adultes"));

    app.montrer_l_api_publique(None);
    let (question, _) = app.ui.question.as_ref().expect("la fenêtre");
    assert!(question.texte.contains(AVANT));
    assert!(!question.texte.contains("IA gratuites"), "rien n'est vanté");
    let conditions = |(nom, _): &(String, _)| nom == "Les conditions de Google";
    assert!(question.choix.iter().any(conditions));
}

/// **Le bouton du dessous change avec ce qu'il y a à faire** : les conditions, puis oublier. Il est sous le pied et dans
/// le tiroir ; ses mots et ceux du pied tiennent, du plus petit au plus gros texte.
#[test]
fn discussion_693_le_bouton_et_le_pied_tiennent_dans_le_tiroir() {
    use crate::dock::discussion::{click_discussion_panel, hauteur_naturelle, paint, DiscussionUi};
    let typo = Typography::new();
    for scale in [0.0, 1.0, 1.5, f32::MAX].map(crate::theme::clamp_ui_scale) {
        let cadre = ScaledRect {
            x: 0.0,
            y: 0.0,
            w: LARGEUR * scale,
            h: 400.0 * scale,
            scale,
        };
        let large = |t: &str, taille: f32| typo.measure_text(t, taille * scale, Face::Regular).0;
        let mut ui = DiscussionUi::default();
        for (mots, demande) in [
            (paint::CONDITIONS, DiscussionIntent::Conditions),
            (paint::RECOMMENCER, DiscussionIntent::Recommencer),
        ] {
            let l = layout_discussion_panel(cadre, &ui);
            let bouton = l.dessous;
            assert!(bouton.y >= l.pied.1 + 8.5 * 1.2 * scale, "sous le pied");
            assert!(bouton.y + bouton.h <= hauteur_naturelle(&ui, LARGEUR * scale, scale));
            assert!(large(mots, 10.5) + 12.0 * scale <= bouton.w, "{mots}");
            let place = l.bouton.x + l.bouton.w - l.pied.0;
            assert!(large(paint::PIED, 8.5) <= place, "le pied, à {scale}");
            let au_milieu = Pointer {
                x: bouton.x + bouton.w / 2.0,
                y: bouton.y + bouton.h / 2.0,
            };
            assert_eq!(click_discussion_panel(&ui, &l, au_milieu), Some(demande));
            ui.dire(Message::Moi("bonjour".into()));
        }
    }
}
