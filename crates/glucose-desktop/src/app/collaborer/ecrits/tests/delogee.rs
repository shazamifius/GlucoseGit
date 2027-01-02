//! 🐞 330 et 331 — **un autre ôte à la saisie sa place** pendant qu'on tape : ce qui est tapé ne se perd pas, et l'écran le dit.

use super::*;
use crate::agents::outils::Portee;
use crate::agents::protocole::Appel;
use crate::interactions::text_edit::keys::Command;
use crate::ui::question::{Reponse, Suite};
use glucose_core::store::journal::Main;
use glucose_core::types::{Annotation, Board, Viewport};

/// Bob ouvre « c1 » et y tape.
fn bob_tape(bob: &mut Dedans) {
    bob.app.start_text_edit("c1".into(), "à plusieurs".into());
    let taper = Command::Insert(", dix minutes de note".into());
    bob.app.apply_text_command(taper, false);
    une_image(bob);
    bob.confies.try_iter().for_each(drop);
}

const TAPE: &str = "à plusieurs, dix minutes de note";

/// Les textes d'un tableau, celui de bienvenue mis à part.
fn textes(app: &GlucoseApp, tableau: &str) -> Vec<String> {
    let b = app.store.project.boards.iter().find(|b| b.id == tableau);
    (b.into_iter().flat_map(|b| &b.annotations))
        .filter_map(Annotation::own_text)
        .filter(|t| !t.starts_with("# Bienvenue"))
        .collect()
}

fn place(app: &GlucoseApp, id: &str) -> (f64, f64) {
    let p = &app.store.project;
    let r = p
        .annotation(&p.active_board_id, id)
        .and_then(Annotation::rect);
    r.map(|r| (r.left, r.top)).expect("il est là")
}

/// **Alice supprime le nœud où Bob tape** : la saisie continue dans une carte neuve, au même endroit, et la salle l'apprend.
#[test]
fn delogee_330_le_noeud_supprime_par_un_autre_rend_le_texte() {
    let (mut alice, mut bob) = alice_et_bob("delogee-330");
    let ici = alice.app.store.project.active_board_id.clone();
    let avant = place(&bob.app, "c1");
    bob_tape(&mut bob);
    alice.app.store.remove_annotations(&ici, &["c1"]);
    une_image(&mut alice);
    donner(&mut bob, 2, &partis(&alice));
    let neuve = bob.app.editing_session.as_ref().expect("il tape encore");
    assert_eq!(neuve.buffer, TAPE);
    let id = neuve.ann_id.clone();
    assert_ne!(id, "c1");
    assert_eq!(place(&bob.app, &id), avant, "à la place du nœud");
    let dit = bob.app.ui.toast_message().unwrap_or_default().to_string();
    assert!(
        dit.contains("Quelqu'un d'autre vient de supprimer"),
        "{dit}"
    );
    bob.app
        .apply_text_command(Command::Insert(", et la suite".into()), false);
    bob.app.commit_editing();
    une_image(&mut bob);
    assert_eq!(textes(&bob.app, &ici), [format!("{TAPE}, et la suite")]);
    donner(&mut alice, 3, &partis(&bob));
    assert_eq!(textes(&alice.app, &ici), [format!("{TAPE}, et la suite")]);
}

/// **L'onglet entier est parti** : la carte neuve est sur celui que Bob regarde.
#[test]
fn delogee_330_l_onglet_supprime_par_un_autre_rend_le_texte() {
    let (mut alice, mut bob) = alice_et_bob("delogee-330-onglet");
    let ici = alice.app.store.project.active_board_id.clone();
    let autre = alice.app.store.add_board("Autre".to_string());
    une_image(&mut alice);
    donner(&mut bob, 2, &partis(&alice));
    bob_tape(&mut bob);
    assert!(alice.app.store.try_remove_board(&ici).is_ok());
    une_image(&mut alice);
    donner(&mut bob, 3, &partis(&alice));
    assert_eq!(bob.app.store.project.active_board_id, autre);
    assert_eq!(textes(&bob.app, &autre), [TAPE]);
}

/// Rien de tapé : le nœud s'en va, sans une carte de plus, et l'écran dit pourquoi le curseur n'est plus là (🐞 617).
#[test]
fn delogee_330_rien_de_tape_ne_revient_pas() {
    let (mut alice, mut bob) = alice_et_bob("delogee-330-rien");
    let ici = alice.app.store.project.active_board_id.clone();
    bob.app.start_text_edit("c1".into(), "à plusieurs".into());
    alice.app.store.remove_annotations(&ici, &["c1"]);
    une_image(&mut alice);
    donner(&mut bob, 2, &partis(&alice));
    assert!(bob.app.editing_session.is_none());
    assert!(textes(&bob.app, &ici).is_empty());
    let dit = bob.app.ui.toast_message().unwrap_or_default().to_string();
    assert!(
        dit.contains("supprimer le bloc où tu allais écrire."),
        "{dit}"
    );
}

/// **Une IA range dans un dossier le nœud où l'on tape** : le texte l'y suit. Le supprimer soi-même, lui, ne le rend pas.
#[test]
fn delogee_330_le_noeud_range_emporte_le_texte() {
    let (_, mut bob) = alice_et_bob("delogee-330-range");
    let ici = bob.app.store.project.active_board_id.clone();
    bob_tape(&mut bob);
    let ranger = Json::lire(r#"{"ids":["c1"],"nouveau":"Archives"}"#);
    (bob.app)
        .executer_pour_un_agent("glucose_ranger", &ranger.expect("du JSON"))
        .expect("rangé");
    let suite = Command::Insert(", et la suite".into());
    une_image(&mut bob);
    bob.app.apply_text_command(suite, false);
    bob.app.commit_editing();
    let la = bob
        .app
        .store
        .project
        .boards
        .last()
        .expect("un dossier")
        .id
        .clone();
    assert_ne!(la, ici);
    assert_eq!(textes(&bob.app, &la), [format!("{TAPE}, et la suite")]);

    let (_, mut bob) = alice_et_bob("delogee-330-soi");
    bob_tape(&mut bob);
    bob.app.store.select_annotation("c1".to_string(), false);
    bob.app.delete_selection();
    une_image(&mut bob);
    assert!(bob.app.editing_session.is_none());
    assert!(textes(&bob.app, &ici).is_empty(), "rien ne revient seul");
    bob.app.store.undo();
    assert_eq!(textes(&bob.app, &ici), [TAPE], "Ctrl+Z le rend entier");
}

/// 🐞 617 — **l'image d'après ne ferme pas la saisie du bloc rangé** : la vue l'a suivi, il n'a pas bougé à l'écran, l'écran dit où il est, et
/// « Revenir » ramène.
#[test]
fn delogee_617_la_vue_suit_le_bloc_range_et_la_saisie_continue() {
    let (_, mut bob) = alice_et_bob("delogee-617");
    let ici = bob.app.store.project.active_board_id.clone();
    let vue = Viewport {
        x: 37.0,
        y: 212.0,
        scale: 1.5,
    };
    bob.app.store.set_viewport(&ici, vue);
    let a_l_ecran = |app: &GlucoseApp| {
        let vue = app.store.active_board().expect("un tableau").viewport;
        vue.vers_l_ecran(place(app, "c1"))
    };
    let avant = a_l_ecran(&bob.app);
    bob_tape(&mut bob);
    let ranger = Json::lire(r#"{"ids":["c1"],"nouveau":"Archives"}"#);
    (bob.app)
        .executer_pour_un_agent("glucose_ranger", &ranger.expect("du JSON"))
        .expect("rangé");
    une_image(&mut bob);
    let la = bob.app.store.project.active_board_id.clone();
    assert_ne!(la, ici, "on est dans le dossier");
    assert!(bob.app.editing_session.is_some(), "il tape encore");
    let apres = a_l_ecran(&bob.app);
    assert!(
        (apres.0 - avant.0).abs() < 1e-6 && (apres.1 - avant.1).abs() < 1e-6,
        "{avant:?} → {apres:?}"
    );
    let dit = bob.app.ui.toast_message().unwrap_or_default().to_string();
    assert!(dit.contains("ranger ce bloc dans « Archives »"), "{dit}");
    assert!(bob.app.la_touche_ecrit(Some("e")), "elle le laisse à lire");
    assert!(!bob.app.la_touche_ecrit(Some("\u{1b}")) && !bob.app.la_touche_ecrit(None));
    let suite = Command::Insert(", et la suite".into());
    bob.app.apply_text_command(suite, false);
    bob.app.commit_editing();
    une_image(&mut bob);
    assert_eq!(textes(&bob.app, &la), [format!("{TAPE}, et la suite")]);
    assert!(!bob.app.la_touche_ecrit(Some("e")), "un raccourci le lit");
    assert!(bob.app.revenir(true), "il y a où revenir");
    let b = bob.app.store.active_board().expect("un tableau");
    assert_eq!((b.id.as_str(), b.viewport), (ici.as_str(), vue));
}

/// 🐞 617 — **rangé dans le rideau qu'un autre montre** : on n'y entre pas, on n'y écrit pas, et ce qui est tapé continue ici.
#[test]
fn delogee_617_range_dans_le_rideau_d_un_autre_le_texte_reste_ici() {
    let (_, mut bob) = alice_et_bob("delogee-617-rideau");
    let ici = bob.app.store.project.active_board_id.clone();
    let avant = place(&bob.app, "c1");
    bob_tape(&mut bob);
    let la = "rideau-r~unautre-1";
    let p = &mut bob.app.store.project;
    let b = p.boards.iter_mut().find(|b| b.id == ici).expect("le sien");
    let i = b.annotations.iter().position(|a| a.id() == "c1");
    let parti = b.annotations.remove(i.expect("il y est"));
    let mut rideau = Board::new(la, "Rideau");
    rideau.annotations.push(parti);
    p.boards.push(rideau);
    assert!(bob.app.store.lecteur_de(la));
    bob.app.suivre_la_saisie_delogee();
    une_image(&mut bob);
    assert_eq!(
        bob.app.store.project.active_board_id, ici,
        "on n'y entre pas"
    );
    let neuve = bob.app.editing_session.as_ref().expect("il tape encore");
    let id = neuve.ann_id.clone();
    assert_eq!(place(&bob.app, &id), avant, "à la place du bloc");
    let dit = bob.app.ui.toast_message().unwrap_or_default().to_string();
    assert!(dit.contains("dans son rideau"), "{dit}");
    let suite = Command::Insert(", et la suite".into());
    bob.app.apply_text_command(suite, false);
    bob.app.commit_editing();
    assert_eq!(textes(&bob.app, &ici), [format!("{TAPE}, et la suite")]);
}

/// **Seul, sans canevas partagé**, une IA retire le nœud où l'on tape : le texte continue aussi, tout de suite.
#[test]
fn delogee_330_une_ia_retire_le_noeud_dans_un_canevas_a_soi() {
    let mut app = application(&dossier("delogee-330-ia"));
    let ici = app.store.project.active_board_id.clone();
    noter(&mut app, "c1", "à plusieurs");
    app.start_text_edit("c1".into(), "à plusieurs".into());
    app.apply_text_command(Command::Insert(", dix minutes de note".into()), false);
    let retirer = Json::lire(r#"{"ids":["c1"]}"#).expect("du JSON");
    (app.executer_pour_un_agent("glucose_retirer", &retirer)).expect("retiré");
    let neuve = app.editing_session.as_ref().expect("il tape encore");
    assert_eq!(neuve.buffer, TAPE);
    app.commit_editing();
    assert_eq!(textes(&app, &ici), [TAPE]);
}

/// Un appel de l'IA « claude », et la main de chaque geste qu'il laisse.
fn les_mains_d_un_appel(app: &mut GlucoseApp, nom: &str, arguments: &str) -> Vec<Main> {
    app.store.journal.prendre_les_ecrits_signes();
    let appel = Appel {
        nom: nom.into(),
        arguments: Json::lire(arguments).expect("du JSON"),
        client: "claude".into(),
        portee: Portee::MACHINE,
        id: Json::Nul,
        moderne: true,
    };
    app.executer_dans_sa_portee(&appel).expect("fait");
    let ecrits = app.store.journal.prendre_les_ecrits_signes();
    ecrits.into_iter().map(|e| e.main).collect()
}

/// Un document où l'on tape dans `ou` : un texte, un post-it, le titre d'une membrane, les mots d'une flèche.
fn il_tape_dans(ou: &str) -> GlucoseApp {
    let mut app = application(&dossier("delogee-signe"));
    noter(&mut app, "c1", "avant");
    for (nom, arguments) in [
        (
            "glucose_poser_texte",
            r#"{"id":"p","texte":"avant","post_it":true}"#,
        ),
        ("glucose_poser_membrane", r#"{"id":"m","titre":"avant"}"#),
        (
            "glucose_relier",
            r#"{"id":"f","source":"c1","cible":"p","texte":"avant"}"#,
        ),
    ] {
        let arguments = Json::lire(arguments).expect("du JSON");
        app.executer_pour_un_agent(nom, &arguments).expect("fait");
    }
    app.start_text_edit(ou.into(), "avant".into());
    app.apply_text_command(Command::Insert(", et la suite".into()), false);
    app
}

/// **Ce que l'utilisateur tape est signé de lui** (🐞 336), même quand une IA agit au milieu de sa frappe : ce
/// qui est déjà écrit entre au document pendant l'appel, et la carte neuve naît pendant l'appel.
#[test]
fn delogee_336_ce_qu_il_tape_reste_signe_de_lui() {
    let ia = || Main::Agent("claude".into());
    // Le nœud où il tape, et celui dont le retrait l'emporte.
    for (ou, retire) in [("c1", "c1"), ("p", "p"), ("m", "m"), ("f", "c1")] {
        let mut app = il_tape_dans(ou);
        let poser = r#"{"id":"n","texte":"De l'IA."}"#;
        let mains = les_mains_d_un_appel(&mut app, "glucose_poser_texte", poser);
        assert_eq!(mains, [Main::Humain, ia()], "il tape dans {ou}");
        let mut app = il_tape_dans(ou);
        let retirer = format!(r#"{{"ids":["{retire}"]}}"#);
        let mains = les_mains_d_un_appel(&mut app, "glucose_retirer", &retirer);
        let voulues = [Main::Humain, ia(), Main::Humain];
        assert_eq!(mains, voulues, "elle retire {retire}, il tape dans {ou}");
        let ici = app.store.project.active_board_id.clone();
        assert!(textes(&app, &ici).contains(&"avant, et la suite".into()));
    }
}

/// **La salle ne laisse plus Bob écrire** : son texte reste à l'écran, avec la raison ; il le copie, Échap compris.
#[test]
fn delogee_331_la_lecture_seule_laisse_le_texte_a_copier() {
    for (reponse, copie) in [
        (Reponse::Oui, true),
        (Reponse::Annuler, true),
        (Reponse::Non, false),
    ] {
        let (_, mut bob) = alice_et_bob("delogee-331");
        let ici = bob.app.store.project.active_board_id.clone();
        bob_tape(&mut bob);
        let presse = || crate::interactions::presse_papiers::ouvrir().expect("le sien");
        presse().ecrire("d'avant".into()).expect("écrit");
        let refus = Nouvelle::Refus("ce code ne fait que lire".into());
        bob.salle.send(refus).expect("le fil");
        une_image(&mut bob);
        crate::interactions::question::tests::entree_n_y_fait_rien(&mut bob.app);
        let (question, suite) = bob.app.ui.question.as_ref().expect("il l'apprend");
        assert!(question.texte.contains(TAPE), "{}", question.texte);
        assert_eq!(*suite, Suite::TexteDeloge(TAPE.into()));
        bob.app.repondre_a_la_question(Some(reponse));
        let attendu = if copie { TAPE } else { "d'avant" };
        assert_eq!(presse().texte().expect("lu").as_deref(), Some(attendu));
        assert_eq!(
            textes(&bob.app, &ici),
            ["à plusieurs"],
            "le document est intact"
        );
    }
}

/// **Le presse-papiers refuse** : la question reste, avec le texte.
#[test]
fn delogee_331_une_copie_qui_echoue_ne_perd_pas_le_texte() {
    let (_, mut bob) = alice_et_bob("delogee-331-copie");
    bob_tape(&mut bob);
    let refus = Nouvelle::Refus("ce code ne fait que lire".into());
    bob.salle.send(refus).expect("le fil");
    une_image(&mut bob);
    crate::interactions::presse_papiers::tomber_en_panne(Some("écriture"), "occupé");
    bob.app.repondre_a_la_question(Some(Reponse::Oui));
    let (_, suite) = bob.app.ui.question.as_ref().expect("elle se repose");
    assert_eq!(*suite, Suite::TexteDeloge(TAPE.into()));
}

/// Un lecteur qui n'a fait que choisir ne se voit rien demander.
#[test]
fn delogee_331_un_lecteur_qui_n_a_rien_tape_n_apprend_rien() {
    let (_, mut bob) = alice_et_bob("delogee-331-rien");
    bob.app.start_text_edit("c1".into(), "à plusieurs".into());
    let refus = Nouvelle::Refus("ce code ne fait que lire".into());
    bob.salle.send(refus).expect("le fil");
    une_image(&mut bob);
    assert!(bob.app.ui.question.is_none());
}
