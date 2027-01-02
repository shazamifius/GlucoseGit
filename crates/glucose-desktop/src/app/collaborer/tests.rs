//! Ce que la boucle dit et montre d'un canevas partagé (fiche 117).

use super::*;
use crate::ui::question::Question;
use glucose_core::salle::lettre::Corps;
use glucose_core::store::journal::par_propriete::Lecture;
use glucose_core::store::journal::partage::Rencontre;
use glucose_core::store::journal::{Main, Placeur};
use glucose_core::store::{Croisement, Retire};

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
    let montres = presence::curseurs_sur(&[&a, &b, &c], "main");
    assert_eq!(
        montres,
        [crate::params::CurseurDuPair {
            monde: (10.0, 20.0),
            couleur: identite::COULEURS[2],
            nom: "Renard Bleu".into(),
        }]
    );
}

/// 🐞 540 — le canevas qu'on attendait ne tient pas en mémoire : on n'attend plus, et la question de Collaborer dit quoi faire. Celui
/// où l'on est déjà n'en entend jamais parler.
#[test]
fn place_540_trop_grand_on_renonce_a_entrer() {
    for (entree, reste) in [(Entree::AttendLaBase, false), (Entree::Dedans, true)] {
        let mut app = crate::app::GlucoseApp::new();
        let code = Code::neuf([9; 32]);
        let lien = lien::lancer(
            "http://127.0.0.1:9",
            code.clone(),
            0,
            crate::agents::Boite::nouvelle(std::sync::Arc::new(|| {})),
            Default::default(),
            Default::default(),
        );
        let qui = app.qui_je_suis("b0b".into());
        let objets = std::sync::Arc::clone(&app.disque.objets);
        app.lancement.agents.partage = Some(CanevasPartage::neuf(lien, code, qui, entree, objets));
        app.montrer_collaborer_avec(None);
        app.une_nouvelle(Nouvelle::PasLaPlace);
        assert_eq!(app.lancement.agents.partage.is_some(), reste);
        let Some((q, Suite::Collaborer)) = &app.ui.question else {
            panic!("la question de Collaborer");
        };
        assert_eq!(q.texte.contains(rejoindre::PAS_LA_PLACE), !reste);
    }
    // Entrer par un code demande la place ; revenir dans un canevas d'ici, jamais.
    let entre = include_str!("../collaborer.rs");
    assert!(entre.contains("self.relier_pour_entrer(code.clone())"));
    assert!(include_str!("retrouver.rs").contains("self.relier_pour_entrer(code.clone())"));
    assert!(!include_str!("revenir.rs").contains("relier_pour_entrer"));
    assert!(include_str!("appareils.rs")
        .contains("self.relier_dans(code, 0, Some(self.disque.machine))"));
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
        Default::default(),
    );
    let qui = app.qui_je_suis("b0b".into());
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

/// **🐞 133 : un trou dit par le fil arrête la borne du document** avant lui.
#[test]
fn bug_133_le_trou_arrete_la_borne() {
    let mut app = GlucoseApp::new();
    assert!(app.store.partager_ce_canevas("moi"));
    if let Some(p) = app.store.partage.as_mut() {
        p.confirme = 9;
    }
    app.une_nouvelle(Nouvelle::Trou(5));
    assert_eq!(app.store.borne_sure(), Some(4));
}

/// **Une membrane revenue parce que mon rideau personnel y vit se dit**, une fois, et rien ne recouvre la phrase : ni la
/// rencontre que son retrait a faite, qui la dirait remplacée, ni ce qu'un autre a changé au même instant, qui se dit aussi.
#[test]
fn porte_260_la_membrane_revenue_se_dit_une_fois() {
    let mut app = GlucoseApp::new();
    assert!(app.store.partager_ce_canevas("moi"));
    let rencontre = |nom: &str, champ| Croisement {
        rencontre: Rencontre::Conflit(nom.into(), vec![champ]),
        par: Main::Humain,
        ici_l_emporte: false,
    };
    let dit = |app: &GlucoseApp| app.ui.toast_message().unwrap_or_default().to_string();
    app.dire_les_croisements(vec![rencontre("m", "le tout")], 0);
    assert!(!dit(&app).contains("ton rideau"), "{}", dit(&app));
    assert!(dit(&app).contains("le tout"), "{}", dit(&app));
    if let Some(p) = app.store.partage.as_mut() {
        p.portes_reposees = vec!["m".into()];
    }
    app.dire_les_croisements(vec![rencontre("m", "le tout"), rencontre("f", "color")], 0);
    assert!(dit(&app).contains("ton rideau"), "{}", dit(&app));
    assert!(!dit(&app).contains("le tout"), "{}", dit(&app));
    assert!(dit(&app).contains("la couleur"), "{}", dit(&app));
    app.dire_les_croisements(vec![rencontre("f", "color")], 0);
    assert!(!dit(&app).contains("ton rideau"), "{}", dit(&app));
}

/// **Un rangement retiré se dit avec le reste** (🐞 380) : rien ne recouvre la phrase. Celui d'une IA se tait.
#[test]
fn ranger_380_un_rangement_retire_se_dit_a_l_ecran() {
    for ma_main in [true, false] {
        let mut app = GlucoseApp::new();
        assert!(app.store.partager_ce_canevas("moi"));
        if let Some(p) = app.store.partage.as_mut() {
            p.rangements.retires.push(Retire {
                par: Placeur::Ranger,
                main: Main::Humain,
                rendus: vec![("main".into(), "n".into())],
                a_refaire: ma_main,
                emporte: false,
            });
        }
        app.dire_les_croisements(Vec::new(), 0);
        let dit = app.ui.toast_message().unwrap_or_default();
        assert_eq!(dit.contains("Clique encore"), ma_main, "{dit}");
    }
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
        assert!(app.revenir_par_le_code(code, (0, Lecture::ParChamp), String::new()));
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

/// **🐞 653 : un partage coupé pendant que son document partait** : la salle a des morceaux et pas de document. Celui qui l'a le redonne,
/// et peut alors l'arrêter ; une lettre qu'on n'a pas su lire, elle, n'est pas une salle sans document : rien ne s'y remplit.
#[test]
fn base_653_un_partage_coupe_en_route_se_redonne() {
    for (inachevee, entre) in [(true, true), (false, false)] {
        let mut app = crate::app::GlucoseApp::new();
        app.lancement.agents.boite =
            Some(crate::agents::Boite::nouvelle(std::sync::Arc::new(|| {})));
        let code = Code::neuf([8; 32]);
        assert!(app.revenir_par_le_code(code, (0, Lecture::ParChamp), String::new()));
        if inachevee {
            app.une_nouvelle(Nouvelle::RienDEntier);
        }
        app.une_nouvelle(Nouvelle::AJour(2));
        let entree = app.lancement.agents.partage.as_ref().map(|cp| cp.entree);
        let dedans = entree == Some(Entree::Dedans);
        assert_eq!((dedans, app.store.partage.is_some()), (entre, entre));
    }
}

/// **🐞 678 : la salle se remplit pendant qu'on tient un bloc** : le document attend le lâcher, et part avec la place où on l'a laissé.
#[test]
fn bug_678_un_bloc_tenu_part_de_la_ou_on_le_lache() {
    for inachevee in [true, false] {
        let mut app = crate::app::GlucoseApp::new();
        app.lancement.agents.boite =
            Some(crate::agents::Boite::nouvelle(std::sync::Arc::new(|| {})));
        let tableau = app.store.project.active_board_id.clone();
        let bloc = glucose_core::types::Annotation::text("tenu", 0.0, 0.0, "tenu");
        app.store.add_annotation(&tableau, bloc);
        app.store.set_selected_annotation_ids(vec!["tenu".into()]);
        let code = Code::neuf([8; 32]);
        assert!(app.revenir_par_le_code(code, (0, Lecture::ParChamp), String::new()));
        if inachevee {
            app.une_nouvelle(Nouvelle::RienDEntier);
        }
        app.store.begin_live_edit();
        app.store.glisser_la_selection(&tableau, (40.0, 0.0));
        app.une_nouvelle(Nouvelle::AJour(if inachevee { 2 } else { 0 }));
        app.revenir_une_fois_annonce();
        assert!(app.store.partage.is_none(), "rien ne part d'un geste");
        app.store.glisser_la_selection(&tableau, (100.0, 0.0));
        app.store.end_live_edit();
        app.revenir_une_fois_annonce();
        let entree = app.lancement.agents.partage.as_ref().map(|cp| cp.entree);
        assert!(entree == Some(Entree::Dedans), "lâché, il part");
        let partent = app.store.prendre_les_sortants();
        let [premier] = &partent[..] else {
            panic!("le document, et rien après lui : {}", partent.len());
        };
        let glucose_core::store::participation::Envoi::Base(base) = &premier.envoi else {
            panic!("le document part le premier");
        };
        let x = base.boards[0].annotations.iter().find(|a| a.id() == "tenu");
        assert_eq!(x.map(|a| a.bounds().left), Some(100.0));
    }
}

/// **🐞 43 : la fenêtre Collaborer ouverte se récrit quand l'état du partage change** — « Il se
/// relie… » ne reste pas affiché une fois le lien fait ; une autre fenêtre n'est pas touchée.
#[test]
fn la_fenetre_collaborer_ouverte_suit_l_etat_du_partage() {
    let mut app = crate::app::GlucoseApp::new();
    app.lancement.agents.boite = Some(crate::agents::Boite::nouvelle(std::sync::Arc::new(|| {})));
    assert!(app.revenir_par_le_code(Code::neuf([7; 32]), (0, Lecture::ParChamp), String::new()));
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
        assert!(app.revenir_par_le_code(
            Code::neuf([6; 32]),
            (50, Lecture::ParChamp),
            connue.into()
        ));
        app.recueillir(1, "neuve".into(), Main::Humain, Corps::Base(Box::new(base)));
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
    assert!(app.revenir_par_le_code(Code::neuf([5; 32]), (0, Lecture::ParChamp), String::new()));
    app.salle_a_jour(0);
    app.une_base_numerotee(1, "autre-1".into(), Main::Humain, "autre");
    let entree = app.lancement.agents.partage.as_ref().map(|cp| cp.entree);
    assert_eq!(entree, Some(Entree::Revient));
    assert!(app.store.partage.is_none());
}

/// La salle croisée de la fiche 367 : « a » en x (n° 2, un appareil à jour), puis en y (n° 3, un
/// appareil d'avant, d'un geste né avant le n° 2). Lue par champ : x = 1, y = 7.
fn salle_croisee() -> (glucose_core::types::Project, [Corps; 2]) {
    use glucose_core::store::journal::partage::{EditionPartagee, GestePartage};
    use glucose_core::store::journal::{Edit, Slot};
    let photo = |x, y| {
        let mut p = glucose_core::types::BoardImage::new("a", x, 0.0, 9.0, 9.0);
        p.y = y;
        p
    };
    let geste = |apres| {
        Corps::Geste(GestePartage {
            editions: vec![EditionPartagee::Telle(Edit::Image {
                board: "main".into(),
                slot: Slot::changed(0, photo(0.0, 0.0), apres),
            })],
        })
    };
    let mut base = crate::app::GlucoseApp::new().store.project;
    base.boards[0].images = vec![photo(0.0, 0.0)];
    (base, [geste(photo(1.0, 0.0)), geste(photo(0.0, 7.0))])
}

/// **🐞 132 : l'appareil d'avant, mis à jour, revient sans écraser la salle** (fiche 367) — son
/// souvenir sans la clé « par_champ » : l'ancêtre se rebâtit nœud entier, comme il a lu ; son x
/// d'avant n'est pas un changement d'ici. Revenu, il lit par champ.
#[test]
fn fusion_132_revenir_d_une_version_d_avant_rebatit_l_ancetre_comme_elle() {
    let mut app = crate::app::GlucoseApp::new();
    app.lancement.agents.boite = Some(crate::agents::Boite::nouvelle(std::sync::Arc::new(|| {})));
    let (base, [en_x, en_y]) = salle_croisee();
    let mut fichier = base.clone();
    fichier.boards[0].images[0].y = 7.0;
    app.store.load_project(fichier);
    let retenu = (3, Lecture::NoeudEntier);
    assert!(app.revenir_par_le_code(Code::neuf([4; 32]), retenu, "s".into()));
    app.recueillir(1, "s".into(), Main::Humain, Corps::Base(Box::new(base)));
    app.recueillir(2, "s-2".into(), Main::Humain, en_x);
    app.recueillir(3, "s-3".into(), Main::Humain, en_y);
    app.salle_a_jour(3);
    let a = &app.store.project.boards[0].images[0];
    assert_eq!((a.x, a.y), (1.0, 7.0), "le x de la salle écrasé");
    let lecture = app
        .lancement
        .agents
        .partage
        .as_ref()
        .map(|cp| cp.borne.lecture);
    assert_eq!(lecture, Some(Lecture::ParChamp), "revenu, il lit par champ");
}

/// **La clé « par_champ » dit qui a écrit le souvenir** : cette version l'écrit ; une version
/// d'avant le récrit sans elle (un retour en arrière), et il se relit nœud entier ; une version
/// d'après le relit tel quel.
#[test]
fn fusion_132_le_souvenir_d_une_version_d_avant_se_lit_noeud_entier() {
    use super::reprise::{lire, retenir, Souvenir};
    let d = crate::persist::disque::tests::dossier("souvenir-par-champ");
    let chemin = d.join("canevas.json");
    let s = Souvenir {
        code: "c".into(),
        retenu: 3,
        salle: "s".into(),
        dedans: true,
        lecture: Lecture::ParChamp,
        ..Souvenir::default()
    };
    retenir(&chemin, "doc", Some(&s)).unwrap();
    assert_eq!(
        lire(&chemin, "doc").map(|s| s.lecture),
        Some(Lecture::ParChamp)
    );
    let d_avant = r#"{"doc":{"code":"c","retenu":3,"dedans":true,"salle":"s"}}"#;
    std::fs::write(&chemin, d_avant).unwrap();
    let relu = lire(&chemin, "doc").expect("se relit");
    assert_eq!(relu.lecture, Lecture::NoeudEntier);
    retenir(&chemin, "doc", Some(&relu)).unwrap();
    assert_eq!(
        lire(&chemin, "doc").map(|s| s.lecture),
        Some(Lecture::NoeudEntier)
    );
}

/// **La clé « sans_blocs »** (🐞 385) : la version d'avant lisait déjà par champ, mais les cases d'un storyboard entières. Elle ne connaît
/// pas la clé, et son souvenir se relit comme elle a lu.
#[test]
fn case_385_le_souvenir_d_une_version_d_avant_lit_les_cases_entieres() {
    use super::reprise::{lire, retenir};
    let d = crate::persist::disque::tests::dossier("souvenir-cases-par-champ");
    let chemin = d.join("canevas.json");
    let d_avant = r#"{"doc":{"code":"c","retenu":3,"dedans":true,"salle":"s","par_champ":true}}"#;
    std::fs::write(&chemin, d_avant).unwrap();
    let mut relu = lire(&chemin, "doc").expect("se relit");
    for lecture in [Lecture::EnBlocs, Lecture::ParChamp, Lecture::NoeudEntier] {
        if lecture != Lecture::EnBlocs {
            relu.lecture = lecture;
        }
        assert_eq!(relu.lecture, lecture);
        retenir(&chemin, "doc", Some(&relu)).unwrap();
        relu = lire(&chemin, "doc").expect("se relit");
        assert_eq!(relu.lecture, lecture);
    }
}

/// **Une seule phrase pour un champ perdu** (fiche 369) : la couleur d'une flèche changée ici,
/// hors ligne, et dans la salle par Bob. Au retour, la phrase est celle du direct — le croisement
/// que le direct rend pour ce conflit (`fusion_132_le_meme_champ_un_seul_gagne_et_le_perdant_le_sait`,
/// dans le noyau) : le nœud, le champ, et qui.
#[test]
fn revenir_le_champ_perdu_se_dit_comme_en_direct() {
    use glucose_core::store::journal::partage::{EditionPartagee, GestePartage};
    use glucose_core::store::journal::{Edit, Slot};
    use glucose_core::types::Annotation;
    let fleche = |c: Option<&str>| {
        let mut f = Annotation::arrow("f", 0.0, 0.0, 10.0, 0.0);
        if let Annotation::Arrow { color, .. } = &mut f {
            *color = c.map(Into::into);
        }
        f
    };
    let mut app = crate::app::GlucoseApp::new();
    app.lancement.agents.boite = Some(crate::agents::Boite::nouvelle(std::sync::Arc::new(|| {})));
    let mut base = crate::app::GlucoseApp::new().store.project;
    base.boards[0].annotations = vec![fleche(None)];
    let mut fichier = base.clone();
    fichier.boards[0].annotations = vec![fleche(Some("#60a5fa"))];
    app.store.load_project(fichier);
    let bob = Main::Participant {
        marque: "k3".into(),
        nom: "Bob".into(),
    };
    let rouge = Corps::Geste(GestePartage {
        editions: vec![EditionPartagee::Telle(Edit::Annotation {
            board: "main".into(),
            slot: Slot::changed(0, fleche(None), fleche(Some("#f87171"))),
        })],
    });
    assert!(app.revenir_par_le_code(Code::neuf([6; 32]), (1, Lecture::ParChamp), "s".into()));
    app.recueillir(1, "s".into(), Main::Humain, Corps::Base(Box::new(base)));
    app.recueillir(2, "s-2".into(), bob.clone(), rouge);
    app.salle_a_jour(2);
    let au_retour = app.ui.toast_message().unwrap_or_default().to_string();
    let croise = Croisement {
        rencontre: Rencontre::Conflit("f".into(), vec!["color"]),
        par: bob,
        ici_l_emporte: false,
    };
    let direct =
        croisements::ce_qui_n_a_pas_tenu(&[croise], &app.store.project, 0, &app.ui.clavier);
    assert_eq!(
        Some(au_retour),
        direct.map(|d| format!("{d} — Un geste des autres est arrivé")),
        "la même phrase, en direct et au retour, et d'abord"
    );
}

/// **Deux boutons de Collaborer ne disent jamais la même réponse** (🐞 326) : « Plus haut », dans la liste des IA, portait le
/// numéro de « Laisser entrer quand même », et rouvrait la salle aux nouveaux.
#[test]
fn reponses_326_un_numero_n_a_qu_un_sens() {
    let pages = [
        include_str!("../collaborer.rs"),
        include_str!("acces.rs"),
        include_str!("api.rs"),
        include_str!("appareils.rs"),
        include_str!("changer.rs"),
        include_str!("effacer.rs"),
        include_str!("limiter.rs"),
        include_str!("photos_discretes.rs"),
        include_str!("portes.rs"),
        include_str!("../porte_publique/liste.rs"),
    ];
    let mut noms = std::collections::BTreeMap::new();
    for ligne in pages.iter().flat_map(|p| p.lines()) {
        let Some((nom, numero)) = ligne.split_once(": Reponse = Reponse::Choix(") else {
            continue;
        };
        let nom = nom.rsplit(' ').next().unwrap();
        let avant = noms.insert(numero, nom).unwrap_or(nom);
        assert_eq!(avant, nom, "Choix({numero}");
    }
    assert!(noms.len() > 25, "{} seulement : tourne à vide", noms.len());
}
