//! LIGNE-1 (🐞 390) : tant qu'un champ a le clavier, aucune touche ne va au tableau.

use super::*;
use crate::dock::champ::Champ as Nombre;
use crate::dock::domains::DomainRename;
use crate::dock::TabId;
use crate::interactions::shortcuts::Frappe as Touche;
use crate::ui::question::{Question, Reponse, Suite};
use glucose_core::types::Annotation;
use winit::keyboard::ModifiersState;

mod au_doigt;

/// Où l'on écrit : les lignes, puis les autres endroits où une touche s'écrit.
const CHAMPS: [&str; 9] = [
    "onglet",
    "domaine",
    "jalon",
    "nombre",
    "couleur",
    "discussion",
    "question",
    "texte d'un nœud",
    "titre d'une membrane",
];

/// Trois nœuds, « a » choisi, et ce champ ouvert, « 12 » écrit dedans. Tous à l'écran : la vue n'a pas à suivre le
/// curseur d'un texte.
fn ouvert(champ: &str) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    for (i, id) in ["a", "b", "c"].into_iter().enumerate() {
        let note = Annotation::text(id, 400.0 * i as f64, 300.0, "un texte");
        app.store.add_annotation(&board, note);
    }
    let m = Annotation::membrane("m", 100.0, 450.0, 600.0, 200.0);
    app.store.add_annotation(&board, m);
    app.store.select_annotation("a".into(), false);
    let ligne = || TextEntry::new("12");
    let dock = &mut app.dock_manager;
    match champ {
        "onglet" => app.ui.onglets.renomme = Some((board, ligne())),
        "domaine" => {
            dock.toggle_tab(TabId::Domains);
            dock.domains.rename = Some(DomainRename {
                domain_id: "d".into(),
                entry: ligne(),
            });
        }
        "jalon" => dock.temps.nom = Some(ligne()),
        "nombre" => {
            dock.toggle_tab(TabId::Organize);
            dock.champ = Some(Saisie::Frappe {
                champ: Nombre::OrdonnerTaille,
                entree: ligne(),
            });
        }
        "couleur" => {
            assert!(app.ouvrir_la_roue());
            app.ui.roue.as_mut().expect("la roue").code = Some(ligne());
        }
        "discussion" => {
            dock.toggle_tab(TabId::Discussion);
            dock.discussion.tape = true;
            dock.discussion.entree = ligne();
        }
        "question" => {
            let question = Question {
                titre: "Un nom ?".into(),
                choix: vec![("Annuler".into(), Reponse::Annuler)],
                champ: Some(ligne()),
                ..Default::default()
            };
            app.demander(question, Suite::Rejoindre);
        }
        "texte d'un nœud" => app.start_text_edit("a".into(), "12".into()),
        _ => app.start_text_edit("m".into(), "12".into()),
    }
    app
}

fn frapper(app: &mut GlucoseApp, key: &Key, mods: ModifiersState) {
    app.modifiers = mods;
    let texte = match key {
        Key::Character(c) if !mods.control_key() && !mods.alt_key() => Some(c.as_str()),
        _ => None,
    };
    app.frapper(&Touche {
        logique: key,
        raccourci: key.clone(),
        appuyee: true,
        texte,
        repetee: false,
    });
}

/// Ce que le champ porte, et ce qui y est choisi, où qu'il soit.
fn ecrit(app: &GlucoseApp) -> (String, String) {
    let lu = |t: &str, s: glucose_core::text::Selection| (t.to_string(), s.slice(t).to_string());
    let question = (app.ui.question.as_ref()).and_then(|(q, _)| q.champ.as_ref());
    match (question, app.champ_tape(), &app.editing_session) {
        (Some(c), ..) => lu(&c.texte, c.selection),
        // Un nombre choisi en entier se présente vide au clavier du téléphone.
        (_, Some((Frappe::Nombre(_), ..)), _) => {
            let e = app.ligne_ecrite().expect("ouvert");
            lu(&e.texte, e.selection)
        }
        (_, Some((_, texte, s)), _) => lu(texte, s),
        (.., Some(s)) => lu(&s.buffer, s.selection),
        _ => panic!("le champ s'est fermé"),
    }
}

/// Ce qu'une touche partie au tableau changerait.
fn tableau(app: &GlucoseApp) -> String {
    let b = app.store.active_board().expect("un tableau");
    // Un nœud qu'on écrit grandit avec son texte : sa place compte, pas sa taille.
    let noeuds: Vec<_> = (b.noeuds_en_boite().map(|(id, r, _)| (id, r.left, r.top))).collect();
    let v = app.store.viewport();
    format!(
        "{noeuds:?} {:?} {:?} {:?} {} {:?} {:?}",
        app.store.selected_annotation_ids,
        app.store.selected_image_ids,
        (v.x, v.y, v.scale),
        app.ui.zen,
        app.ui.active_tool,
        app.vol.cible().is_some(),
    )
}

/// **Chaque champ, avec chaque touche** : celles qui éditent, et tout le clavier, avec et sans `Ctrl`, `Maj` et `Alt`.
#[test]
fn ligne_390_aucune_touche_ne_va_au_tableau() {
    let nommees = [
        NamedKey::Delete,
        NamedKey::Backspace,
        NamedKey::ArrowLeft,
        NamedKey::ArrowRight,
        NamedKey::ArrowUp,
        NamedKey::ArrowDown,
        NamedKey::Home,
        NamedKey::End,
        NamedKey::PageUp,
        NamedKey::PageDown,
        NamedKey::Space,
        NamedKey::Tab,
        NamedKey::F2,
        NamedKey::F11,
    ];
    let lettres = ('a'..='z').chain('0'..='9').chain("+-*/=,;:!?".chars());
    let touches: Vec<Key> = (nommees.into_iter().map(Key::Named))
        .chain(lettres.map(|c| Key::Character(c.to_string().into())))
        .collect();
    let (ctrl, maj, alt) = (
        ModifiersState::CONTROL,
        ModifiersState::SHIFT,
        ModifiersState::ALT,
    );
    let tenus = [
        ModifiersState::empty(),
        maj,
        ctrl,
        ctrl | maj,
        alt,
        ctrl | alt,
    ];
    let mut sorties = Vec::new();
    for champ in CHAMPS {
        let mut app = ouvert(champ);
        let avant = tableau(&app);
        for (touche, mods) in touches.iter().flat_map(|t| tenus.map(|m| (t, m))) {
            // Une touche qui sort du champ est à part, plus bas.
            if sort_de_la_saisie(&mods, touche) {
                continue;
            }
            frapper(&mut app, touche, mods);
            let apres = tableau(&app);
            if apres != avant {
                sorties.push(format!("{champ} : {mods:?} {touche:?}"));
            }
            let ferme = app.champ_tape().is_none()
                && app.ui.question.is_none()
                && app.editing_session.is_none();
            if ferme || apres != avant {
                app = ouvert(champ);
            }
        }
    }
    assert!(sorties.is_empty(), "{sorties:#?}");
}

/// **`Ctrl+A`, puis `Suppr`** : le nom se vide, aucun nœud ne part. C'est son geste, du début à la fin.
#[test]
fn ligne_390_tout_choisir_puis_effacer_vide_le_champ() {
    for champ in CHAMPS {
        let mut app = ouvert(champ);
        let avant = tableau(&app);
        frapper(
            &mut app,
            &Key::Character("a".into()),
            ModifiersState::CONTROL,
        );
        assert_eq!(ecrit(&app), ("12".into(), "12".into()), "{champ}");
        frapper(
            &mut app,
            &Key::Named(NamedKey::Delete),
            ModifiersState::empty(),
        );
        assert_eq!(ecrit(&app).0, "", "{champ}");
        assert_eq!(tableau(&app), avant, "{champ}");
    }
}

/// `Maj` et une flèche choisissent une lettre, la frappe la remplace.
#[test]
fn ligne_390_une_partie_se_choisit_et_se_remplace() {
    for champ in CHAMPS {
        let mut app = ouvert(champ);
        frapper(
            &mut app,
            &Key::Named(NamedKey::ArrowLeft),
            ModifiersState::SHIFT,
        );
        assert_eq!(ecrit(&app).1, "2", "{champ}");
        frapper(
            &mut app,
            &Key::Character("3".into()),
            ModifiersState::empty(),
        );
        assert_eq!(ecrit(&app), ("13".into(), String::new()), "{champ}");
    }
}

/// Une touche morte s'écrit telle que le clavier l'a composée.
#[test]
fn ligne_390_un_accent_compose_s_ecrit() {
    let mut app = ouvert("onglet");
    app.modifiers = ModifiersState::empty();
    let e = Key::Character("e".into());
    assert!(app.frapper_dans_un_champ(&e, Some("ê")));
    assert_eq!(ecrit(&app).0, "12ê");
}

/// **`Ctrl+F` sort du champ** : ce qui est tapé se pose d'abord, et la recherche s'ouvre.
#[test]
fn ligne_390_ce_qui_sort_valide_d_abord() {
    let mut app = ouvert("onglet");
    frapper(
        &mut app,
        &Key::Character("f".into()),
        ModifiersState::CONTROL,
    );
    let nom = app.store.active_board().map(|b| b.name.to_string());
    assert_eq!(nom.as_deref(), Some("12"));
    assert!(app.la_ligne().is_none() && app.ui.question.is_some());
}
