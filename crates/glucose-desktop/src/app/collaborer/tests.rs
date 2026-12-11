//! Ce que la boucle dit et montre d'un canevas partagé (fiche 117).

use super::*;
use crate::ui::question::Question;
use glucose_core::salle::lettre::Corps;
use glucose_core::store::journal::Main;

fn pair(nom: &str, couleur: u8, curseur: Option<(&str, f64, f64)>) -> Pair {
    Pair {
        nom: nom.into(),
        couleur,
        curseur: curseur.map(|(t, x, y)| (t.to_string(), x, y)),
        regard: None,
        lecture: Default::default(),
        vu: Instant::now(),
    }
}

/// **Seuls se montrent les curseurs des autres qui regardent ce tableau-ci**, de leur couleur — pas
/// celui qui regarde un autre onglet, ni celui dont la souris n'a jamais bougé.
#[test]
fn les_curseurs_qui_se_montrent_sont_ceux_de_ce_tableau() {
    let (a, b, c) = (
        pair("Renard Bleu", 2, Some(("main", 10.0, 20.0))),
        pair("Ours Rouge", 0, Some(("autre", 1.0, 1.0))),
        pair("Loup Vert", 1, None),
    );
    let montres = curseurs_sur(&[&a, &b, &c], "main");
    assert_eq!(
        montres,
        [crate::params::CurseurDuPair {
            monde: (10.0, 20.0),
            couleur: identite::COULEURS[2],
            nom: "Renard Bleu".into(),
        }]
    );
}

/// **Ce qui n'a pas tenu, en une phrase** : un geste de lecteur défait, ou deux gestes croisés — et
/// rien quand tout a tenu.
#[test]
fn ce_qui_n_a_pas_tenu_se_dit_en_une_phrase() {
    assert_eq!(ce_qui_n_a_pas_tenu(false, 0), None);
    assert!(ce_qui_n_a_pas_tenu(true, 0).is_some_and(|p| p.contains("le plus récent")));
    assert!(ce_qui_n_a_pas_tenu(false, 2).is_some_and(|p| p.contains("ne fait que regarder")));
    assert!(ce_qui_n_a_pas_tenu(true, 1).is_some_and(|p| p.contains("ne fait que regarder")));
}

/// **Un code qui mène à une salle vide se dit** — dans la question de Collaborer, là où l'on a
/// rejoint — au lieu d'attendre en silence ; jamais par-dessus une autre question.
#[test]
fn un_code_qui_mene_a_une_salle_vide_se_dit() {
    let mut app = crate::app::GlucoseApp::new();
    let code = Code::neuf([9; 32]);
    let lien = lien::lancer(
        "http://127.0.0.1:9",
        code.clone(),
        0,
        crate::agents::Boite::nouvelle(std::sync::Arc::new(|| {})),
        Default::default(),
    );
    let qui = ("b0b".into(), "Bob".into(), 0);
    let objets = std::sync::Arc::clone(&app.disque.objets);
    app.lancement.agents.partage = Some(CanevasPartage::neuf(
        lien,
        code,
        qui,
        Entree::AttendLaBase,
        objets,
    ));
    app.salle_a_jour(0);
    let Some((q, Suite::Collaborer)) = &app.ui.question else {
        panic!("la question de Collaborer");
    };
    assert!(q.texte.starts_with(SALLE_VIDE), "{}", q.texte);
    app.ui.question = Some((Question::default(), Suite::Telemetrie));
    app.salle_a_jour(0);
    assert!(
        matches!(app.ui.question, Some((_, Suite::Telemetrie))),
        "une autre question reste"
    );
}

/// **Une lettre d'un appareil plus neuf se dit à l'écran** (BETA6-2, fiche 238) : le toast nomme la mise à
/// jour, il ne reste pas seulement dans la console.
#[test]
fn une_lettre_trop_recente_se_dit_dans_un_toast() {
    let mut app = GlucoseApp::new();
    app.une_nouvelle(Nouvelle::TropRecent(99));
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(dit.contains("plus récente"), "{dit}");
}

/// **🐞 42 : revenir dans une salle VIDE la remplit** (un autre serveur, une salle effacée) : celui
/// qui peut écrire redonne son canevas, il entre ; un lecteur, lui, attend.
#[test]
fn revenir_dans_une_salle_vide_la_remplit() {
    for (code, entre) in [
        (Code::neuf([8; 32]), true),
        (
            Code::lire_le_texte(&Code::neuf([8; 32]).texte_lire()).expect("code lecteur"),
            false,
        ),
    ] {
        let mut app = crate::app::GlucoseApp::new();
        app.lancement.agents.boite =
            Some(crate::agents::Boite::nouvelle(std::sync::Arc::new(|| {})));
        assert!(app.revenir_par_le_code(code, 0, String::new()));
        app.salle_a_jour(0);
        let entree = app.lancement.agents.partage.as_ref().map(|cp| cp.entree);
        let attendu = if entre {
            Entree::Dedans
        } else {
            Entree::Revient
        };
        assert_eq!(entree, Some(attendu));
        assert_eq!(app.store.partage.is_some(), entre);
    }
}

/// **🐞 43 : la fenêtre Collaborer ouverte se récrit quand l'état du partage change** — « Il se
/// relie… » ne reste pas affiché une fois le lien fait ; une autre fenêtre n'est pas touchée.
#[test]
fn la_fenetre_collaborer_ouverte_suit_l_etat_du_partage() {
    let mut app = crate::app::GlucoseApp::new();
    app.lancement.agents.boite = Some(crate::agents::Boite::nouvelle(std::sync::Arc::new(|| {})));
    assert!(app.revenir_par_le_code(Code::neuf([7; 32]), 0, String::new()));
    app.montrer_collaborer();
    let avant = app
        .ui
        .question
        .as_ref()
        .map(|(q, _)| q.texte.clone())
        .unwrap_or_default();
    // L'état change (qui est là) sans que la fenêtre soit rouverte.
    app.lancement
        .agents
        .partage
        .as_mut()
        .expect("partage")
        .pairs
        .insert(
            "x".into(),
            Pair {
                nom: "Zoé".into(),
                couleur: 0,
                curseur: None,
                regard: None,
                lecture: Default::default(),
                vu: Instant::now(),
            },
        );
    app.rafraichir_la_fenetre_collaborer();
    let apres = app
        .ui
        .question
        .as_ref()
        .map(|(q, _)| q.texte.clone())
        .unwrap_or_default();
    assert_ne!(avant, apres);
    assert!(apres.contains("Zoé"), "{apres}");
    // Une autre page (IA) reste comme elle est.
    app.montrer_les_ia_de_collaborer();
    let ia = app
        .ui
        .question
        .as_ref()
        .map(|(q, _)| q.texte.clone())
        .unwrap_or_default();
    app.rafraichir_la_fenetre_collaborer();
    assert_eq!(
        app.ui.question.as_ref().map(|(q, _)| q.texte.clone()),
        Some(ia)
    );
}

/// **🐞 44 : dans une salle qu'on n'a pas connue, rien ne se retire** — ce que la base porte et que
/// ce document n'a pas reste, quelle que soit la borne retenue de l'ancienne salle.
#[test]
fn revenir_dans_une_autre_salle_ne_retire_rien() {
    for (connue, reste) in [("ancienne", true), ("", true), ("neuve", false)] {
        let mut app = crate::app::GlucoseApp::new();
        app.lancement.agents.boite =
            Some(crate::agents::Boite::nouvelle(std::sync::Arc::new(|| {})));
        let mut base = app.store.project.clone();
        base.boards[0]
            .images
            .push(glucose_core::types::BoardImage::new(
                "d", 0.0, 0.0, 9.0, 9.0,
            ));
        assert!(app.revenir_par_le_code(Code::neuf([6; 32]), 50, connue.into()));
        app.recueillir(1, "neuve".into(), Corps::Base(Box::new(base)));
        app.salle_a_jour(1);
        let la = app.store.project.boards[0]
            .images
            .iter()
            .any(|i| i.id == "d");
        assert_eq!(la, reste, "salle connue : {connue:?}");
    }
}

/// **🐞 44 : deux appareils remplissent la même salle vide** — celui dont la base arrive seconde le
/// voit à la première, et revient dans la salle de l'autre.
#[test]
fn une_salle_remplie_par_un_autre_d_abord_se_rejoint() {
    let mut app = crate::app::GlucoseApp::new();
    app.lancement.agents.boite = Some(crate::agents::Boite::nouvelle(std::sync::Arc::new(|| {})));
    assert!(app.revenir_par_le_code(Code::neuf([5; 32]), 0, String::new()));
    app.salle_a_jour(0);
    app.une_base_numerotee(1, "autre-1".into(), Main::Humain, "autre");
    let entree = app.lancement.agents.partage.as_ref().map(|cp| cp.entree);
    assert_eq!(entree, Some(Entree::Revient));
    assert!(app.store.partage.is_none());
}
