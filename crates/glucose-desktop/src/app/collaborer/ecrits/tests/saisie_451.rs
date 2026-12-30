//! 🐞 451 — **écrire par-dessus un autre se dit** : ses mots arrivent dans le nœud où l'on a déjà tapé, un message, une fois, sans
//! toucher à la saisie ; et la Time Machine les rend vraiment.

use super::saisie_450::{agir, alice_recrit, mot, passer, quatre_noeuds, APRES, AVANT, NOEUDS};
use super::*;
use crate::interactions::text_edit::keys::Command;
use glucose_core::store::journal::Main;
use glucose_core::text::selection::{Direction, Motion};

const DIT: &str = "Alice vient de récrire ce bloc. Si tu gardes ce que tu tapes, ses mots resteront dans la Time Machine.";

fn message(app: &GlucoseApp) -> String {
    app.ui.toast_message().unwrap_or_default().to_string()
}

fn dit_recrit(app: &GlucoseApp) -> bool {
    message(app).contains("vient de récrire")
}

/// Bob a ouvert ce nœud, et tapé.
fn bob_tape(bob: &mut Dedans, id: &str) {
    bob.app.start_text_edit(id.into(), AVANT.into());
    agir(&mut bob.app, &[|| Command::Insert(" et moi".into())]);
    bob.app.ui.current_toast = None;
}

/// Les tours de boucle qu'il faut pour que la Time Machine sache tout de ce nœud.
fn suivre_le_noeud(app: &mut GlucoseApp) {
    for _ in 0..5000 {
        app.suivre_le_noeud();
        if app.attentes.noeud.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(app.attentes.noeud.is_none(), "le fil n'a pas répondu");
}

/// La Time Machine de Bob, ouverte sur ce nœud, rend les mots qui y étaient.
fn rendre_par_la_time_machine(app: &mut GlucoseApp, id: &str, mots: &str) {
    app.consigner();
    app.store.select_annotation(id.into(), false);
    app.basculer_la_machine();
    suivre_le_noeud(app);
    let gestes = app.dock_manager.temps.gestes.len();
    let trouve = (0..=gestes).rev().find(|k| {
        app.agir_dans_le_temps(TempsIntent::Reglette(*k));
        let passe = app.disque.voyage.as_ref().map(|v| &v.passe.project);
        passe.is_some_and(|p| {
            crate::persist::frappe::texte_porte(p, &p.active_board_id, id) == Some(mots)
        })
    });
    let k = trouve.expect("ses mots sont dans l'histoire");
    app.agir_dans_le_temps(TempsIntent::CeNoeud(true));
    app.agir_dans_le_temps(TempsIntent::Reglette(k));
    suivre_le_noeud(app);
    app.agir_dans_le_temps(TempsIntent::RestaurerLeNoeud);
    assert_eq!(mot(app, id).as_deref(), Some(mots), "{id} : rendu");
}

/// Le message, son nom, la saisie intacte ; ce qu'il a tapé reste, et les mots d'Alice se retrouvent.
#[test]
fn bug_451_un_autre_recrit_ce_que_je_tape_et_cela_se_dit() {
    for id in NOEUDS {
        let (mut alice, mut bob, n) = quatre_noeuds("saisie-451");
        bob_tape(&mut bob, id);
        let avant = bob.app.editing_session.clone().expect("ouverte");
        alice_recrit(&mut alice, id);
        passer(&mut alice, &mut bob, n);
        assert_eq!(message(&bob.app), DIT, "{id}");
        let apres = bob.app.editing_session.clone().expect("toujours ouverte");
        assert_eq!(apres.buffer, avant.buffer, "{id}");
        assert_eq!(apres.selection, avant.selection, "{id}");
        bob.app.commit_editing();
        assert_eq!(mot(&bob.app, id).as_deref(), Some("avant et moi"), "{id}");
        rendre_par_la_time_machine(&mut bob.app, id, APRES);
    }
}

/// Deux fois récrit : une saisie ne le dit qu'une fois ; la suivante le redit.
#[test]
fn bug_451_une_fois_par_saisie() {
    let (mut alice, mut bob, n) = quatre_noeuds("saisie-451-une-fois");
    bob_tape(&mut bob, "t");
    alice_recrit(&mut alice, "t");
    let n = passer(&mut alice, &mut bob, n);
    assert!(dit_recrit(&bob.app));
    bob.app.ui.current_toast = None;
    let ici = alice.app.store.project.active_board_id.clone();
    alice.app.store.ecrire_le_texte(&ici, "t", "encore");
    une_image(&mut alice);
    let n = passer(&mut alice, &mut bob, n);
    assert!(!dit_recrit(&bob.app), "{}", message(&bob.app));
    bob.app.commit_editing();
    une_image(&mut bob);
    let n = passer(&mut bob, &mut alice, n);
    bob.app.start_text_edit("t".into(), "avant et moi".into());
    agir(&mut bob.app, &[|| Command::Insert("!".into())]);
    alice_recrit(&mut alice, "t");
    passer(&mut alice, &mut bob, n);
    assert!(dit_recrit(&bob.app), "une autre saisie");
}

/// Un message que l'écran n'a pas encore montré se lit avant, et reste.
#[test]
fn bug_451_il_ne_recouvre_pas_un_message_pas_encore_lu() {
    let (mut alice, mut bob, n) = quatre_noeuds("saisie-451-avant");
    bob_tape(&mut bob, "t");
    alice_recrit(&mut alice, "t");
    bob.app.ui.show_toast_a_lire("De retour.");
    passer(&mut alice, &mut bob, n);
    let dit = message(&bob.app);
    assert!(dit.starts_with("De retour.") && dit.contains(DIT), "{dit}");
}

/// Rien à dire : rien n'est tapé, elle n'a changé que la place ou la couleur, elle a écrit les mêmes mots, ou un autre nœud.
#[test]
fn bug_451_rien_a_dire_rien_de_dit() {
    type Geste = fn(&mut GlucoseApp, &str);
    let gestes: [(&str, Geste); 4] = [
        ("la place", |a, t| {
            a.store.update_annotation(t, "t", |n| {
                if let Annotation::Text { x, .. } = n {
                    *x += 40.0;
                }
            });
        }),
        ("la couleur", |a, t| {
            a.store.update_annotation(t, "t", |n| {
                if let Annotation::Text { color, .. } = n {
                    *color = Some("#ff0000".into());
                }
            });
        }),
        ("les mêmes mots", |a, t| {
            a.store.ecrire_le_texte(t, "t", "avant et moi");
        }),
        ("un autre nœud", |a, t| {
            a.store.ecrire_le_texte(t, "p", APRES);
        }),
    ];
    for (quoi, geste) in gestes {
        let (mut alice, mut bob, n) = quatre_noeuds("saisie-451-rien");
        bob_tape(&mut bob, "t");
        let ici = alice.app.store.project.active_board_id.clone();
        geste(&mut alice.app, &ici);
        une_image(&mut alice);
        passer(&mut alice, &mut bob, n);
        assert!(!dit_recrit(&bob.app), "{quoi} : {}", message(&bob.app));
    }
    let (mut alice, mut bob, n) = quatre_noeuds("saisie-451-lu");
    bob.app.start_text_edit("t".into(), AVANT.into());
    alice_recrit(&mut alice, "t");
    let n = passer(&mut alice, &mut bob, n);
    assert!(!dit_recrit(&bob.app), "il lit : il voit ses mots");
    // Il écrit à leur suite : il les a vus, rien à dire quand autre chose arrive.
    agir(&mut bob.app, &[|| Command::Insert(" et moi".into())]);
    let ici = alice.app.store.project.active_board_id.clone();
    alice.app.store.ecrire_le_texte(&ici, "p", APRES);
    une_image(&mut alice);
    passer(&mut alice, &mut bob, n);
    assert!(!dit_recrit(&bob.app), "il écrit après eux");
}

/// Une lettre tapée puis effacée : l'écran garde les anciens mots tant qu'il reste de quoi annuler. Il doit le savoir avant d'écrire.
#[test]
fn bug_451_les_mots_qu_il_ne_voit_pas_encore_se_disent() {
    let (mut alice, mut bob, n) = quatre_noeuds("saisie-451-efface");
    bob_tape(&mut bob, "t");
    let effacer: fn() -> Command = || Command::Delete(Motion::Char, Direction::Backward);
    agir(&mut bob.app, &[effacer; 7]);
    alice_recrit(&mut alice, "t");
    passer(&mut alice, &mut bob, n);
    let saisie = bob.app.editing_session.as_ref().expect("ouverte");
    assert_eq!(saisie.buffer, AVANT);
    assert_eq!(message(&bob.app), DIT);
}

/// **Seul, une IA récrit ce qu'il tape** : elle est nommée ; une IA qui écrit ailleurs, ou qui ne fait que lire, ne dit rien.
#[test]
fn bug_451_une_ia_recrit_ce_que_je_tape() {
    let ia = |app: &mut GlucoseApp, nom: &str, arguments: &str| {
        let arguments = Json::lire(arguments).expect("du JSON");
        app.store.journal.main = Main::Agent("claude-code".into());
        app.executer_pour_un_agent(nom, &arguments).expect("fait");
        app.store.journal.main = Main::Humain;
    };
    let mut app = application(&dossier("saisie-451-ia"));
    app.store.journal.main = Main::Humain;
    noter(&mut app, "c1", AVANT);
    app.start_text_edit("c1".into(), AVANT.into());
    agir(&mut app, &[|| Command::Insert(" et moi".into())]);
    app.ui.current_toast = None;
    ia(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"autre","texte":"ailleurs"}"#,
    );
    ia(&mut app, "glucose_lire", "{}");
    agir(&mut app, &[|| Command::Insert("!".into())]);
    ia(&mut app, "glucose_lire", "{}");
    assert!(!dit_recrit(&app), "{}", message(&app));
    app.ui.current_toast = None;
    ia(
        &mut app,
        "glucose_ecrire",
        r#"{"id":"c1","texte":"de l'IA"}"#,
    );
    let dit = message(&app);
    assert!(
        dit.starts_with("L'IA claude-code vient de récrire ce bloc."),
        "{dit}"
    );
    let saisie = app.editing_session.as_ref().expect("ouverte");
    assert_eq!(saisie.buffer, "avant et moi!");
    app.commit_editing();
    assert_eq!(mot(&app, "c1").as_deref(), Some("avant et moi!"));
    rendre_par_la_time_machine(&mut app, "c1", "de l'IA");
}

/// **Une IA change un passage du nœud qu'il a ouvert** : rien de tapé, ses mots y entrent ; déjà tapé, il l'apprend, et sa saisie reste.
#[test]
fn bug_451_une_ia_change_un_passage_du_noeud_ouvert() {
    for tape in [false, true] {
        let mut app = application(&dossier("saisie-451-passage"));
        app.store.journal.main = Main::Humain;
        noter(&mut app, "c1", "un, deux, trois");
        app.start_text_edit("c1".into(), "un, deux, trois".into());
        if tape {
            agir(&mut app, &[|| Command::Insert("!".into())]);
        }
        let avant = app.editing_session.clone().expect("ouverte").buffer;
        let passage =
            Json::lire(r#"{"id":"c1","passage":"deux","texte":"DEUX"}"#).expect("du JSON");
        app.store.journal.main = Main::Agent("claude-code".into());
        (app.executer_pour_un_agent("glucose_ecrire", &passage)).expect("fait");
        app.store.journal.main = Main::Humain;
        assert_eq!(dit_recrit(&app), tape, "{}", message(&app));
        let buffer = &app.editing_session.as_ref().expect("ouverte").buffer;
        let attendu = if tape {
            avant.as_str()
        } else {
            "un, DEUX, trois"
        };
        assert_eq!(buffer, attendu, "tapé : {tape}");
    }
}
