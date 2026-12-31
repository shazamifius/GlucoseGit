//! COLLER-5 (🐞 305, fiche 553) : le résultat se lit dans l'ordre des gestes, quand que le collage arrive.

use super::super::{Forme, Lu};
use super::*;
use crate::interactions::text_edit::keys::Command;
use crate::ui::question::{Champ, Question};
use glucose_core::text::{Direction, Motion};
use glucose_core::types::Annotation;
use std::sync::mpsc::{channel, Sender};
use winit::keyboard::{Key, NamedKey};

fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    app.ui.current_toast = None;
    app
}

/// Un texte ouvert, ce choix dedans.
fn ecrire(texte: &str, choix: Selection) -> GlucoseApp {
    let mut app = app();
    ouvrir(
        &mut app,
        Annotation::text("n", 0.0, 0.0, texte),
        texte,
        choix,
    );
    app
}

fn ouvrir(app: &mut GlucoseApp, noeud: Annotation, texte: &str, choix: Selection) {
    let board = app.store.project.active_board_id.clone();
    let id = noeud.id().to_string();
    app.store.add_annotation(&board, noeud);
    app.start_text_edit_at(id, texte.into(), choix);
}

fn saisie() -> Cible {
    Cible::Saisie("n".into())
}

/// `Ctrl+V` : une application qui répondra quand l'épreuve le voudra.
fn coller(app: &mut GlucoseApp, cible: Cible) -> Sender<Lu<Forme>> {
    let (envoi, recu) = channel::<Lu<Forme>>();
    app.lire_ailleurs(cible, move || recu.recv().unwrap_or(Ok(None)));
    envoi
}

/// L'application répond, et son collage se pose — lui seul : les autres se lisent encore.
fn arrive(app: &mut GlucoseApp, de: Sender<Lu<Forme>>, lu: Lu<Forme>) {
    let restent = app.echanges.collages.len() - 1;
    de.send(lu).expect("attendu");
    while app.echanges.collages.len() > restent {
        app.suivre_les_echanges(false);
        std::thread::yield_now();
    }
}

fn texte(t: &str) -> Lu<Forme> {
    Ok(Some(Forme::Texte(t.into())))
}

fn taper(app: &mut GlucoseApp, t: &str) {
    for c in t.chars() {
        app.apply_text_command(Command::Insert(c.into()), false);
    }
}

fn reculer(app: &mut GlucoseApp) {
    app.apply_text_command(Command::Move(Motion::Char, Direction::Backward), false);
}

/// Ce qu'on lit dans la saisie, `|` au curseur (ou autour du choix).
fn lit(app: &GlucoseApp) -> String {
    let s = app.editing_session.as_ref().expect("on écrit encore");
    let (debut, fin) = s.selection.range();
    let (a, b, c) = (&s.buffer[..debut], &s.buffer[debut..fin], &s.buffer[fin..]);
    if b.is_empty() {
        format!("{a}|{c}")
    } else {
        format!("{a}|{b}|{c}")
    }
}

/// Une question à champ, déjà rempli de `ecrit`, le curseur à la fin.
fn demander(app: &mut GlucoseApp, ecrit: &str, suite: Suite) -> Cible {
    let question = Question {
        titre: "Un nom ?".into(),
        choix: vec![
            ("Oui".into(), Reponse::Oui),
            ("Annuler".into(), Reponse::Annuler),
        ],
        champ: Some(Champ {
            texte: ecrit.into(),
            selection: Selection::at(ecrit.len()),
        }),
        ..Default::default()
    };
    app.demander(question, suite);
    app.le_champ(OuEcrire::Question)
}

fn touche(app: &mut GlucoseApp, touche: NamedKey) {
    app.touche_de_la_question(&Key::Named(touche), true, None);
}

/// **Coller, puis écrire la suite** : la suite vient après, même tapée avant que le texte arrive.
#[test]
fn coller_5_ce_qu_on_tape_apres_vient_apres() {
    let mut app = ecrire("avant ", Selection::at(6));
    let de = coller(&mut app, saisie());
    taper(&mut app, ", la suite");
    arrive(&mut app, de, texte("COLLÉ"));
    assert_eq!(lit(&app), "avant COLLÉ, la suite|");
}

/// **Coller sur une sélection, puis taper** : elle seule se remplace, et la suite reste.
#[test]
fn coller_5_sur_une_selection_puis_taper() {
    let mut app = ecrire("un mot ici", Selection::spanning(3, 6));
    let de = coller(&mut app, saisie());
    taper(&mut app, "!");
    assert_eq!(lit(&app), "un mot!| ici", "rien ne se perd en attendant");
    arrive(&mut app, de, texte("COLLÉ"));
    assert_eq!(lit(&app), "un COLLÉ!| ici");
}

/// **Coller, puis déplacer le curseur** : le texte arrive où l'on collait, le curseur reste où l'on est.
#[test]
fn coller_5_puis_deplacer_le_curseur() {
    let mut app = ecrire("un deux", Selection::at(3));
    let de = coller(&mut app, saisie());
    app.apply_text_command(Command::Move(Motion::DocEdge, Direction::Forward), false);
    taper(&mut app, " trois");
    app.apply_text_command(Command::Move(Motion::DocEdge, Direction::Backward), false);
    taper(&mut app, "zéro ");
    arrive(&mut app, de, texte("COLLÉ "));
    assert_eq!(lit(&app), "zéro |un COLLÉ deux trois");
}

/// **Deux collages, dans le désordre** : chacun à sa place, quel que soit celui qui répond d'abord.
#[test]
fn coller_5_le_second_arrive_le_premier() {
    for second_d_abord in [true, false] {
        let mut app = ecrire("[x]", Selection::spanning(1, 2));
        let un = coller(&mut app, saisie());
        let deux = coller(&mut app, saisie());
        taper(&mut app, "3");
        if second_d_abord {
            arrive(&mut app, deux, texte("2"));
            assert_eq!(lit(&app), "[x23|]");
            arrive(&mut app, un, texte("1"));
        } else {
            arrive(&mut app, un, texte("1"));
            arrive(&mut app, deux, texte("2"));
        }
        assert_eq!(lit(&app), "[123|]", "le second d'abord : {second_d_abord}");
    }
}

/// **Tout choisir et écrire par-dessus** emporte aussi le collage qu'on attendait.
#[test]
fn coller_5_ecrire_par_dessus_tout_l_emporte() {
    let mut app = ecrire("un mot", Selection::spanning(0, 2));
    let de = coller(&mut app, saisie());
    app.apply_text_command(Command::SelectAll, false);
    taper(&mut app, "x");
    assert!(!app.echanges.en_cours(), "plus rien n'est attendu");
    let _ = de.send(texte("COLLÉ"));
    app.suivre_les_echanges(true);
    assert_eq!(lit(&app), "x|");
}

/// **`Ctrl+Z` juste après** annule le collage avant qu'il arrive ; après une frappe, la frappe d'abord.
#[test]
fn coller_5_annuler_suit_l_ordre_des_gestes() {
    let mut app = ecrire("", Selection::at(0));
    taper(&mut app, "mot");
    app.apply_text_command(Command::SelectAll, false);
    let de = coller(&mut app, saisie());
    taper(&mut app, "s");
    app.apply_text_command(Command::Undo, false);
    assert_eq!(lit(&app), "mot|");
    assert!(app.echanges.en_cours(), "la frappe d'abord");
    app.apply_text_command(Command::Undo, false);
    assert!(!app.echanges.en_cours(), "puis le collage");
    assert_eq!(
        lit(&app),
        "|mot|",
        "ce qu'il remplaçait est de nouveau choisi"
    );
    app.apply_text_command(Command::Undo, false);
    assert_eq!(lit(&app), "|", "puis ce qu'on tapait avant lui");
    drop(de);
}

/// **Une fois arrivé, il s'annule à part**, et rend ce qu'il a remplacé.
#[test]
fn coller_5_arrive_il_s_annule_a_part() {
    let mut app = ecrire("un mot", Selection::spanning(3, 6));
    let de = coller(&mut app, saisie());
    arrive(&mut app, de, texte("COLLÉ"));
    assert_eq!(lit(&app), "un COLLÉ|");
    app.apply_text_command(Command::Undo, false);
    assert_eq!(lit(&app), "un |mot|");
}

/// **Rien n'est venu** : ce qui était choisi l'est de nouveau, si l'on n'a pas bougé.
#[test]
fn coller_5_rien_n_est_venu_le_choix_revient() {
    let mut app = ecrire("un mot", Selection::spanning(3, 6));
    let de = coller(&mut app, saisie());
    arrive(&mut app, de, Ok(None));
    assert_eq!(lit(&app), "un |mot|");
    let de = coller(&mut app, saisie());
    reculer(&mut app);
    arrive(&mut app, de, Err("illisible".into()));
    assert_eq!(lit(&app), "un mo|t", "on a bougé : le curseur reste");
}

/// **`Entrée` au titre d'une membrane** attend le collage, puis valide ; `Échap` ne l'attend pas.
#[test]
fn coller_5_entree_attend_au_titre() {
    let titre = |app: &GlucoseApp| {
        let b = app.store.active_board().expect("tableau");
        match b.annotation("n") {
            Some(Annotation::Membrane { text, .. }) => text.clone().unwrap_or_default(),
            autre => panic!("{autre:?}"),
        }
    };
    let ouverte = || {
        let mut app = app();
        let membrane = Annotation::membrane("n", 0.0, 0.0, 200.0, 100.0);
        ouvrir(&mut app, membrane, "", Selection::at(0));
        app
    };
    let mut app = ouverte();
    let de = coller(&mut app, saisie());
    app.saisie_prend(&Key::Named(NamedKey::Enter), true, None);
    assert_eq!(lit(&app), "|", "elle ne se ferme pas vide");
    arrive(&mut app, de, texte("COLLÉ"));
    assert!(app.editing_session.is_none(), "elle se ferme");
    assert_eq!(titre(&app), "COLLÉ");

    let mut app = ouverte();
    let _de = coller(&mut app, saisie());
    app.saisie_prend(&Key::Named(NamedKey::Escape), true, None);
    assert!(app.editing_session.is_none());
}

/// **Dans le champ d'une question** : la même place, et `Entrée` répond une fois le texte là.
#[test]
fn coller_5_entree_attend_dans_une_question() {
    let mut app = app();
    let champ = demander(&mut app, "ab", Suite::Rejoindre);
    let de = coller(&mut app, champ);
    app.frapper_le_champ(OuEcrire::Question, &Key::Character("c".into()), Some("c"));
    touche(&mut app, NamedKey::Enter);
    assert!(app.ui.question.is_some(), "elle attend");
    arrive(&mut app, de, texte("-"));
    // « ab-c » n'est pas un code : la question revient, avec ce qu'on a validé.
    let (q, _) = app.ui.question.as_ref().expect("reposée");
    assert!(q.texte.contains("pas un code de Glucose"));
    assert_eq!(q.champ.as_ref().map(|c| c.texte.as_str()), Some("ab-c"));
}

/// **Rien n'est venu, ou l'on a écrit depuis : rien ne se valide.** Le bouton suit la même règle.
#[test]
fn coller_5_entree_ne_valide_pas_un_collage_manque() {
    for (reponse, tape) in [(None, false), (Some(Reponse::Oui), false), (None, true)] {
        let mut app = app();
        let champ = demander(&mut app, "", Suite::Rejoindre);
        let de = coller(&mut app, champ);
        assert!(app.la_question_attend(reponse));
        if tape {
            app.frapper_le_champ(OuEcrire::Question, &Key::Character("c".into()), Some("c"));
        }
        arrive(&mut app, de, if tape { texte("-") } else { Ok(None) });
        let (q, _) = app.ui.question.as_ref().expect("toujours posée");
        assert_eq!(q.titre, "Un nom ?", "personne n'a répondu");
    }
}

/// **Deux collages, puis `Entrée`** : elle attend les deux.
#[test]
fn coller_5_entree_attend_tous_les_collages() {
    let mut app = app();
    let champ = demander(&mut app, "", Suite::Rejoindre);
    let un = coller(&mut app, champ.clone());
    let deux = coller(&mut app, champ);
    touche(&mut app, NamedKey::Enter);
    arrive(&mut app, deux, texte("2"));
    let titre = |app: &GlucoseApp| app.ui.question.as_ref().map(|(q, _)| q.titre.clone());
    assert_eq!(titre(&app).as_deref(), Some("Un nom ?"));
    arrive(&mut app, un, texte("1"));
    assert_eq!(
        titre(&app).as_deref(),
        Some("Rejoindre un document partagé")
    );
    let champ = app.champ_ecrit(OuEcrire::Question).expect("champ");
    assert_eq!(champ.texte, "12");
}

/// **La question du code** : `Entrée` ne valide pas un champ que le code copié va remplir ; ce qu'on y colle
/// soi-même passe devant.
#[test]
fn coller_5_la_question_du_code() {
    let code = format!("glucose-lire-{}", "A".repeat(43));
    let mut app = app();
    demander(&mut app, "", Suite::Rejoindre);
    let propose = coller(&mut app, Cible::Code);
    touche(&mut app, NamedKey::Enter);
    let titre = |app: &GlucoseApp| app.ui.question.as_ref().map(|(q, _)| q.titre.clone());
    assert_eq!(
        titre(&app).as_deref(),
        Some("Un nom ?"),
        "rien n'est validé"
    );

    let champ = app.le_champ(OuEcrire::Question);
    let sien = coller(&mut app, champ);
    arrive(&mut app, propose, texte(&code));
    arrive(&mut app, sien, texte("le mien"));
    let champ = app.champ_ecrit(OuEcrire::Question).expect("champ");
    assert_eq!(champ.texte, "le mien");
}

/// **La question se retire** : ce qui s'y collait ne va pas dans la suivante, du même titre.
#[test]
fn coller_5_une_question_retiree_oublie_ses_collages() {
    let mut app = app();
    let champ = demander(&mut app, "", Suite::Rejoindre);
    let _de = coller(&mut app, champ);
    touche(&mut app, NamedKey::Escape);
    assert!(!app.echanges.en_cours());
}

/// **Un message à l'IA** ne part pas sans ce qu'on y colle, par `Entrée` ni par son bouton. Sans clé, partir se lit au
/// refus que le fil montre.
#[test]
fn coller_5_un_message_attend_son_collage() {
    use crate::dock::{discussion::DiscussionIntent, TabId};
    let entree = |app: &mut GlucoseApp| {
        app.frapper_dans_la_discussion(&Key::Named(NamedKey::Enter), None);
    };
    let bouton = |app: &mut GlucoseApp| app.agir_dans_la_discussion(DiscussionIntent::Envoyer);
    for envoyer in [&entree as &dyn Fn(&mut GlucoseApp), &bouton] {
        let mut app = app();
        if !app.dock_manager.is_open(TabId::Discussion) {
            app.dock_manager.toggle_tab(TabId::Discussion);
        }
        app.dock_manager.discussion.tape = true;
        app.dock_manager.discussion.entree.texte = "Lis ceci".into();
        let partis = |app: &GlucoseApp| app.dock_manager.discussion.messages.len();
        let champ = app.le_champ(OuEcrire::Discussion);
        let de = coller(&mut app, champ.clone());
        envoyer(&mut app);
        assert_eq!(partis(&app), 0, "il attend");
        arrive(&mut app, de, Ok(None));
        assert_eq!(partis(&app), 0, "rien n'est venu, rien ne part");
        let de = coller(&mut app, champ);
        envoyer(&mut app);
        arrive(&mut app, de, texte("COLLÉ "));
        assert_eq!(partis(&app), 1, "il part");
    }
}

/// **Un autre supprime le nœud où l'on écrit** : la saisie continue ailleurs, son collage aussi.
#[test]
fn coller_5_le_collage_suit_la_saisie_delogee() {
    let mut app = ecrire("avant", Selection::at(5));
    taper(&mut app, " ");
    let de = coller(&mut app, saisie());
    let board = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&board, &["n"]);
    app.suivre_la_saisie_delogee();
    arrive(&mut app, de, texte("COLLÉ"));
    assert_eq!(lit(&app), "avant COLLÉ|");
}

/// L'onglet se renomme, « 12 » tapé.
fn renommer(app: &mut GlucoseApp) -> Cible {
    let onglet = app.store.project.active_board_id.clone();
    app.ui.onglets.renomme = Some((onglet, Champ::new("12")));
    app.le_champ(OuEcrire::Ligne)
}

/// **Ce qui se colle suit la règle du champ** (LIGNE-1) : un nom reste sur une ligne, un nombre n'en prend que les
/// chiffres, une couleur les siens, et elle se pose aussitôt.
#[test]
fn ligne_390_un_collage_suit_la_regle_du_champ() {
    use crate::dock::champ::{Champ as Nombre, Saisie};
    use crate::dock::TabId;
    let ecrit = |app: &GlucoseApp| app.ligne_ecrite().map(|e| e.texte.clone());

    let mut app = app();
    let cible = renommer(&mut app);
    let de = coller(&mut app, cible);
    arrive(&mut app, de, texte(" des\nrecettes"));
    assert_eq!(ecrit(&app).as_deref(), Some("12 des recettes"));

    app.ui.onglets.renomme = None;
    app.dock_manager.toggle_tab(TabId::Organize);
    app.dock_manager.champ = Some(Saisie::Frappe {
        champ: Nombre::OrdonnerTaille,
        entree: Champ::new_choisi("16"),
    });
    let cible = app.le_champ(OuEcrire::Ligne);
    let de = coller(&mut app, cible);
    arrive(&mut app, de, texte("280 px"));
    assert_eq!(ecrit(&app).as_deref(), Some("280"));

    app.dock_manager.champ = None;
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::text("n", 0.0, 0.0, "n"));
    app.store.select_annotation("n".into(), false);
    assert!(app.ouvrir_la_roue());
    app.ui.roue.as_mut().expect("la roue").code = Some(Champ::new_choisi("123456"));
    let cible = app.le_champ(OuEcrire::Ligne);
    let de = coller(&mut app, cible);
    arrive(&mut app, de, texte("#FF0D4B ; 77"));
    assert_eq!(ecrit(&app).as_deref(), Some("ff0d4b"), "six chiffres");
    let apres = app.ui.roue.as_ref().and_then(|r| r.apres);
    assert_eq!(apres, Some((0xff, 0x0d, 0x4b)));
}

/// **`Entrée` attend le collage d'une ligne**, comme celui d'un titre : le nom posé est le nom collé.
#[test]
fn ligne_390_entree_attend_le_collage() {
    let mut app = app();
    let cible = renommer(&mut app);
    let de = coller(&mut app, cible);
    assert!(app.frapper_dans_un_champ(&Key::Named(NamedKey::Enter), None));
    assert!(app.la_ligne().is_some(), "il attend");
    arrive(&mut app, de, texte(" recettes"));
    assert!(app.la_ligne().is_none(), "puis se pose");
    let nom = app.store.active_board().map(|b| b.name.to_string());
    assert_eq!(nom.as_deref(), Some("12 recettes"));
}
