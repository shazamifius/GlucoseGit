//! **RECTIF-1 — le journal des rectifications** (fiche 110) : ce que l'humain fait autrement que
//! l'IA s'écrit dans l'histoire, signé de l'IA de Glucose, attaché au bon geste, nommant le bon
//! nœud — et rien d'autre ne s'écrit. L'avis de l'IA est posé à la main
//! ([`SensDesTextes::avec_l_avis`]) : ces épreuves regardent ce qu'on fait de lui, pas l'IA.

use crate::agents::json::Json;
use crate::app::GlucoseApp;
use crate::epreuve::Dossier;
use crate::parente::{Avis, AvisDUnNoeud};
use crate::renderer::sens::SensDesTextes;
use glucose_core::persist::histoire::{Auteur, Note, Ouvert};
use glucose_core::store::journal::Main;
use glucose_core::types::Annotation;

/// Un avis : sa famille (ou aucune), sa sûreté, son plus proche parent.
fn avis(famille: Option<usize>, surete: f32, parent: Option<&str>) -> AvisDUnNoeud {
    AvisDUnNoeud {
        famille,
        teinte: famille.map(|_| 0.0),
        surete,
        parent: parent.map(String::from),
    }
}

/// Une application qui écrit son brouillon dans un dossier d'épreuve, son tableau vide.
fn application(nom: &str) -> (GlucoseApp, Dossier, String) {
    let dossier = Dossier::nouveau(nom);
    let mut app = GlucoseApp::new();
    app.habiter(&dossier);
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    (app, dossier, board)
}

/// Les écrits de l'IA de Glucose dans l'histoire relue du fichier.
fn rectifications(app: &mut GlucoseApp) -> (Vec<Note>, std::sync::Arc<Ouvert>) {
    let o = app.lire_l_histoire().expect("l'histoire se relit");
    let ia = Auteur::de_glucose().id;
    let notes = o.notes.iter().filter(|n| n.auteur == ia).cloned().collect();
    (notes, o)
}

/// Donne cette couleur à un texte, par un geste.
fn colorer_de(app: &mut GlucoseApp, board: &str, id: &str, couleur: &str) {
    app.store.update_annotation(board, id, |t| {
        if let Annotation::Text { color, .. } = t {
            *color = Some(couleur.into());
        }
    });
}

/// Donne la couleur de l'épreuve à un texte, par un geste.
fn colorer(app: &mut GlucoseApp, board: &str, id: &str) {
    colorer_de(app, board, id, "#e06c75");
}

/// **Colorer un texte que l'IA rangeait dans une famille s'écrit** : au rang de ce geste, sur ce
/// texte, avec sa sûreté, le texte qui lui ressemble le plus, les mots qui les rapprochent et la
/// couleur donnée ; la Time Machine en montre l'auteur. **Ne s'écrit pas** : un texte sans famille
/// (l'IA ne proposait rien), un texte déjà coloré (l'humain l'avait déjà dit), le geste d'un agent.
#[test]
fn rectif_1_colorer_un_texte_de_famille_s_ecrit() {
    let (mut app, _d, board) = application("rectif-1-texte");
    for (id, texte) in [
        ("a", "La pluie tombe sur les toits de la ville."),
        ("b", "La pluie remplit les nappes souterraines."),
        ("seul", "Une cathédrale gothique."),
        ("deja", "Les nuages portent la pluie."),
    ] {
        app.store
            .add_annotation(&board, Annotation::text(id, 0.0, 0.0, texte));
    }
    // Une autre couleur que celle qu'il recevra : un geste qui ne change rien ne s'écrit pas, et
    // l'épreuve ne verrait plus le cas (le sabotage l'a montré, fiche 110).
    colorer_de(&mut app, &board, "deja", "#112233");
    app.consigner();
    let a: Avis = [
        ("a", avis(Some(0), 0.9, Some("b"))),
        ("b", avis(Some(0), 0.9, Some("a"))),
        ("seul", avis(None, 0.0, Some("a"))),
        ("deja", avis(Some(0), 0.8, Some("a"))),
    ]
    .into_iter()
    .map(|(id, a)| (id.to_string(), a))
    .collect();
    app.renderer.sens_des_textes = SensDesTextes::avec_l_avis(&board, a);

    for id in ["seul", "deja", "a"] {
        colorer(&mut app, &board, id);
    }
    app.store.journal.main = Main::Agent("proteo".into());
    colorer(&mut app, &board, "b");
    app.store.journal.main = Main::Humain;
    app.consigner();

    let (notes, o) = rectifications(&mut app);
    assert_eq!(notes.len(), 1, "une seule rectification : {notes:?}");
    let n = &notes[0];
    assert_eq!(n.sujets, ["a"]);
    assert_eq!(
        n.geste as usize,
        o.gestes.len() - 2,
        "le geste qui colore « a »"
    );
    for attendu in [
        "sûre à 90 %",
        "« La pluie remplit les nappes souterraines. »",
        "« pluie »",
        "#e06c75",
    ] {
        assert!(
            n.texte.contains(attendu),
            "« {attendu} » dans : {}",
            n.texte
        );
    }
    let vus: Vec<&str> = app
        .dock_manager
        .temps
        .ecrits
        .iter()
        .map(|e| e.auteur.as_str())
        .collect();
    assert_eq!(vus, ["l'IA de Glucose"], "la Time Machine la nomme");
    // Ce que l'humain voit, une IA le lit : `glucose_histoire` la nomme, avec son sujet.
    let lue = app
        .executer_pour_un_agent("glucose_histoire", &Json::objet([]))
        .expect("l'histoire se lit");
    let gestes = lue
        .get("gestes")
        .and_then(Json::as_liste)
        .expect("des gestes");
    let ecrit = gestes
        .iter()
        .flat_map(|g| g.get("ecrits").and_then(Json::as_liste).unwrap_or_default())
        .next()
        .expect("un écrit");
    assert_eq!(
        ecrit.get("auteur").and_then(Json::as_str),
        Some("l'IA de Glucose")
    );
    let sujets = ecrit
        .get("sujets")
        .and_then(Json::as_liste)
        .unwrap_or_default();
    assert_eq!(sujets.first().and_then(Json::as_str), Some("a"));
    // RETRAIT-1 (fiche 153) : l'humain le retire — l'IA ne le relit plus, la Time Machine le
    // garde, éteint ; remis, il revient. Le fichier le dit, relu d'un bout à l'autre.
    let ecrits_lus = |app: &mut GlucoseApp| {
        let lue = app
            .executer_pour_un_agent("glucose_histoire", &Json::objet([]))
            .expect("l'histoire se lit");
        let gestes = lue
            .get("gestes")
            .and_then(Json::as_liste)
            .unwrap_or_default();
        gestes
            .iter()
            .map(|g| {
                g.get("ecrits")
                    .and_then(Json::as_liste)
                    .unwrap_or_default()
                    .len()
            })
            .sum::<usize>()
    };
    app.agir_dans_le_temps(crate::dock::temps::TempsIntent::Retirer(0));
    assert_eq!(ecrits_lus(&mut app), 0, "retiré : l'IA ne le relit plus");
    assert_eq!(
        app.dock_manager.temps.ecrits.len(),
        1,
        "la Time Machine le garde"
    );
    assert!(app.dock_manager.temps.ecrits[0].retire, "éteint");
    app.agir_dans_le_temps(crate::dock::temps::TempsIntent::Retirer(0));
    assert_eq!(ecrits_lus(&mut app), 1, "remis : il revient");
    assert!(!app.dock_manager.temps.ecrits[0].retire);
}

/// **Retoucher ou retirer une flèche d'agent que l'IA jugeait s'écrit**, au rang du geste, avec sa
/// sûreté — la flèche jugée sûre comme celle d'habitude : aucun seuil. **Ne s'écrit pas** : la
/// flèche de l'humain, une flèche d'agent que l'IA ne jugeait pas, et la retouche d'un agent.
#[test]
fn rectif_1_reprendre_une_fleche_jugee_s_ecrit() {
    let (mut app, _d, board) = application("rectif-1-fleche");
    app.store
        .add_annotation(&board, Annotation::arrow("h", 0.0, 0.0, 9.0, 9.0));
    app.store.journal.main = Main::Agent("squelette".into());
    for id in ["habitude", "sens", "non-jugee", "par-l-agent"] {
        app.store
            .add_annotation(&board, Annotation::arrow(id, 0.0, 0.0, 1.0, 1.0));
    }
    app.store.journal.main = Main::Humain;
    app.consigner();
    let a: Avis = [
        ("h", 0.1),
        ("habitude", 0.2),
        ("sens", 0.85),
        ("par-l-agent", 0.3),
    ]
    .into_iter()
    .map(|(id, s)| (id.to_string(), avis(None, s, None)))
    .collect();
    app.renderer.sens_des_textes = SensDesTextes::avec_l_avis(&board, a);

    let retoucher = |app: &mut GlucoseApp, id: &str| {
        app.store.update_annotation(&board, id, |f| {
            if let Annotation::Arrow { text, .. } = f {
                *text = Some("retouchée".into());
            }
        });
    };
    retoucher(&mut app, "h");
    retoucher(&mut app, "habitude");
    app.store.remove_annotations(&board, &["sens"]);
    retoucher(&mut app, "non-jugee");
    app.store.journal.main = Main::Agent("squelette".into());
    retoucher(&mut app, "par-l-agent");
    app.store.journal.main = Main::Humain;
    app.consigner();

    let (notes, o) = rectifications(&mut app);
    let sujets: Vec<&str> = notes.iter().map(|n| n.sujets[0].as_str()).collect();
    assert_eq!(sujets, ["habitude", "sens"], "{notes:?}");
    let n = o.gestes.len();
    assert_eq!(
        notes[0].geste as usize,
        n - 4,
        "le geste qui retouche « habitude »"
    );
    assert_eq!(
        notes[1].geste as usize,
        n - 3,
        "le geste qui retire « sens »"
    );
    assert!(notes[0].texte.contains("sûre à 20 %") && notes[0].texte.contains("retouchée"));
    assert!(notes[1].texte.contains("sûre à 85 %") && notes[1].texte.contains("retirée"));
}

/// **Suivre une flèche d'agent que l'IA jugeait s'écrit**, attaché au dernier geste du document —
/// et ne la sort pas du jugement : ce n'est pas un geste, il ne se défait pas (D1). Suivre la
/// flèche de l'humain n'écrit rien.
#[test]
fn rectif_1_suivre_une_fleche_jugee_s_ecrit() {
    let (mut app, _d, board) = application("rectif-1-suivre");
    for (id, x) in [("a", 0.0), ("b", 5000.0)] {
        app.store
            .add_annotation(&board, Annotation::text(id, x, 0.0, "un bloc"));
    }
    let relier = |id: &str| {
        let mut f = Annotation::arrow(id, 0.0, 0.0, 5000.0, 0.0);
        if let Annotation::Arrow {
            source_id,
            target_id,
            ..
        } = &mut f
        {
            *source_id = Some("a".into());
            *target_id = Some("b".into());
        }
        f
    };
    app.store.add_annotation(&board, relier("h"));
    app.store.journal.main = Main::Agent("squelette".into());
    app.store.add_annotation(&board, relier("f"));
    app.store.journal.main = Main::Humain;
    app.consigner();
    let a: Avis = [("f", 0.4), ("h", 0.4)]
        .into_iter()
        .map(|(id, s)| (id.to_string(), avis(None, s, None)))
        .collect();
    app.renderer.sens_des_textes = SensDesTextes::avec_l_avis(&board, a);

    for id in ["h", "f"] {
        app.store.clear_selection();
        app.store.select_annotation(id.to_string(), false);
        assert!(app.suivre_le_lien_choisi(), "la flèche {id} se suit");
    }

    let (notes, o) = rectifications(&mut app);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0].sujets, ["f"]);
    assert_eq!(
        notes[0].geste as usize,
        o.gestes.len() - 1,
        "le dernier geste"
    );
    assert!(notes[0].texte.contains("a suivi") && notes[0].texte.contains("sûre à 40 %"));
    assert!(
        app.store.journal.des_agents.contains("f"),
        "suivre ne la sort pas du jugement"
    );
}

/// **RECTIF-2 — déplacer à la main ce qu'un agent a posé s'écrit** (fiche 190 ; demande du 27/11 :
/// ses intentions par ses clics). Un écrit par geste, nommant ce qui a bougé et
/// d'où à où. **Ne s'écrivent pas** : ce que sa membrane emporte (seule la membrane est nommée),
/// le nœud de l'humain, le déplacement d'un agent.
#[test]
fn rectif_2_deplacer_ce_qu_un_agent_a_pose_s_ecrit() {
    let (mut app, _d, board) = application("rectif-2-deplacer");
    app.store.journal.main = Main::Agent("squelette".into());
    app.store
        .add_annotation(&board, Annotation::text("a", 0.0, 0.0, "Le plan du relais"));
    app.store
        .add_annotation(&board, Annotation::membrane("m", 500.0, 0.0, 400.0, 300.0));
    let mut dedans = Annotation::text("b", 540.0, 60.0, "Dans la bulle");
    dedans.set_membrane_id(Some("m".into()));
    app.store.add_annotation(&board, dedans);
    app.store.journal.main = Main::Humain;
    app.store
        .add_annotation(&board, Annotation::text("h", 0.0, 900.0, "Le sien"));
    app.consigner();

    let deplacer = |app: &mut GlucoseApp, id: &str, (dx, dy): (f64, f64)| {
        app.store.clear_selection();
        app.store.select_annotation(id.into(), false);
        app.store.move_selected(&board, dx, dy);
    };
    deplacer(&mut app, "a", (100.0, 40.0));
    deplacer(&mut app, "m", (0.0, 400.0));
    deplacer(&mut app, "h", (10.0, 10.0));
    app.store.journal.main = Main::Agent("squelette".into());
    deplacer(&mut app, "a", (5.0, 5.0));
    app.store.journal.main = Main::Humain;
    app.consigner();

    let (notes, o) = rectifications(&mut app);
    let sujets: Vec<&[String]> = notes.iter().map(|n| n.sujets.as_slice()).collect();
    assert_eq!(sujets, [["a"], ["m"]], "{notes:?}");
    let n = o.gestes.len();
    assert_eq!(notes[0].geste as usize, n - 4, "le geste qui déplace « a »");
    assert!(
        notes[0]
            .texte
            .contains("« Le plan du relais » de (0, 0) à (100, 40)"),
        "{}",
        notes[0].texte
    );
}

/// **Aligner ce qu'une IA a posé est un avis sur sa place** ; ranger en colonnes n'en est pas un, c'est un calcul (🐞 380).
#[test]
fn rectif_2_aligner_s_ecrit_disposer_en_colonnes_non() {
    let (mut app, _d, board) = application("rectif-2-aligner");
    app.store.journal.main = Main::Agent("squelette".into());
    for (id, x, y) in [("a", 0.0, 0.0), ("b", 700.0, 900.0), ("c", 5000.0, 90.0)] {
        app.store
            .add_annotation(&board, Annotation::text(id, x, y, id));
    }
    // Seule une membrane se déplace d'un pas : un texte rangé en colonnes s'écrit tel quel, et ne passerait jamais pour un avis.
    let m = Annotation::membrane("m", 3000.0, 2000.0, 400.0, 300.0);
    app.store.add_annotation(&board, m);
    app.store.journal.main = Main::Humain;
    app.consigner();
    app.store.clear_selection();
    let avant = app.store.project.clone();
    app.disposer_en_colonnes();
    assert_ne!(app.store.project, avant, "les colonnes ont bougé");
    app.consigner();
    assert!(rectifications(&mut app).0.is_empty());

    app.store.select_annotation("a".into(), true);
    app.store.select_annotation("c".into(), true);
    let bougent = app
        .store
        .aligner_la_selection(&board, glucose_core::store::Bord::Bas);
    assert!(bougent > 0);
    app.consigner();
    assert_eq!(rectifications(&mut app).0.len(), 1);
}

/// **Ce que pousse un texte qu'il écrit n'est pas son intention** (POUSSER-145) : un pas de saisie
/// qui déplace le nœud d'un agent n'écrit rien ; le même geste, hors saisie, s'écrit.
#[test]
fn rectif_2_ce_que_pousse_une_saisie_ne_s_ecrit_pas() {
    use glucose_core::store::journal::{Ecrit, Edit, Etiquette, Transaction};
    let mut projet = GlucoseApp::new().store.project;
    let board = projet.active_board_id.clone();
    if let Some(b) = projet.boards.iter_mut().find(|b| b.id == board) {
        b.annotations = vec![Annotation::text("a", 0.0, 50.0, "Poussé")];
    }
    let pousse = Ecrit {
        transaction: Transaction {
            edits: vec![Edit::Translation {
                board: board.clone(),
                delta: (0.0, 50.0),
                images: Vec::new(),
                annotations: vec![0],
                folders: Vec::new(),
                bouts: Vec::new(),
            }],
        },
        main: Main::Humain,
        part: false,
        repris: Vec::new(),
        etiquette: Some(Etiquette::Saisie(7)),
        nom: None,
    };
    let agents: std::collections::HashSet<String> = ["a".to_string()].into();
    assert!(
        super::deplacements::des_gestes(std::slice::from_ref(&pousse), &projet, &agents).is_empty()
    );
    let a_la_main = Ecrit {
        etiquette: None,
        ..pousse
    };
    assert_eq!(
        super::deplacements::des_gestes(&[a_la_main], &projet, &agents).len(),
        1
    );
}

/// **Glissé à la souris dans une membrane, le nœud dit laquelle il a rejointe** : le vrai chemin
/// de la main (appuyer, glisser, lâcher), dont le geste rattache le nœud à sa membrane neuve.
#[test]
fn rectif_2_glisser_dans_une_membrane_dit_laquelle() {
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    let (mut app, _d, board) = application("rectif-2-glisser");
    app.store.set_viewport(
        &board,
        glucose_core::types::Viewport {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
        },
    );
    let mut bulle = Annotation::membrane("m", 600.0, 100.0, 500.0, 400.0);
    if let Annotation::Membrane { text, .. } = &mut bulle {
        *text = Some("Les sources".into());
    }
    app.store.add_annotation(&board, bulle);
    app.store.journal.main = Main::Agent("squelette".into());
    app.store.add_annotation(
        &board,
        Annotation::text("a", 100.0, 200.0, "Une note d'agent"),
    );
    app.store.journal.main = Main::Humain;
    app.store.clear_selection();
    app.consigner();

    let ecran = (1440.0, 900.0);
    app.handle_cursor_moved(PhysicalPosition::new(150.0, 220.0));
    app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
    for x in [300.0, 500.0, 700.0, 800.0] {
        app.handle_cursor_moved(PhysicalPosition::new(x, 260.0));
    }
    app.handle_mouse_up(MouseButton::Left);
    app.consigner();

    let (notes, _) = rectifications(&mut app);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(
        notes[0]
            .texte
            .contains("de aucune membrane à « Les sources »"),
        "{}",
        notes[0].texte
    );
}
