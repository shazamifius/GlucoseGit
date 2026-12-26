//! « Ranger » joué sur le vrai `GlucoseApp` : la commande, le calcul à part, le geste d'une IA.

use super::*;
use glucose_core::geometry::Rect;
use glucose_core::store::journal::partage::{Deplacement, EditionPartagee, GestePartage};
use glucose_core::store::journal::Main;
use glucose_core::store::{Arrivee, Envoi};
use glucose_core::types::Annotation;
use glucose_core::types::Viewport;

/// Ce qu'une IA demande, signé de son nom.
fn ia(app: &mut GlucoseApp, outil: &str, arguments: &str) -> Result<Json, String> {
    app.executer_dans_sa_portee(&protocole::Appel {
        id: Json::Nul,
        nom: outil.into(),
        arguments: Json::lire(arguments).expect("JSON"),
        client: "une IA".into(),
        moderne: true,
        portee: Default::default(),
    })
}

fn poser(app: &mut GlucoseApp, outil: &str, a: &str) {
    ia(app, outil, a).expect("posé");
}

/// Une question à lui, la réponse d'une IA à l'autre bout de la membrane.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&b, &["welcome-card"]);
    poser(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"m","titre":"Questions","x":0,"y":0,"largeur":4000,"hauteur":2000}"#,
    );
    let mut question = Annotation::text("q", 100.0, 100.0, "Pourquoi le ciel est bleu ?");
    question.set_membrane_id(Some("m".into()));
    app.store.add_annotation(&b, question);
    poser(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"r","texte":"La diffusion de Rayleigh.","x":3000,"y":1200,"dans":"m"}"#,
    );
    poser(
        &mut app,
        "glucose_relier",
        r#"{"id":"f","source":"r","cible":"q","texte":"réponse"}"#,
    );
    app.consigner();
    app.store.journal.clear();
    app.store.clear_selection();
    app
}

fn boite(app: &GlucoseApp, id: &str) -> Rect {
    let b = app.store.project.active_board_id.clone();
    app.store.project.annotation(&b, id).expect(id).bounds()
}

/// La boucle repasse jusqu'à ce que le calcul soit posé. **Aucune image ne passe** : le fil la réveille, il n'en demande pas, et
/// « Ranger » attendait que la souris bouge (fiche 592).
fn attendre(app: &mut GlucoseApp) {
    let debut = std::time::Instant::now();
    while !app.attentes.ordres.is_empty() {
        assert!(debut.elapsed().as_secs() < 20, "le calcul ne revient pas");
        app.prochain_reveil();
        std::thread::yield_now();
    }
}

/// **Le tableau se range par la commande**, en un geste, et une ligne le dit ; un second appui ne bouge plus rien.
#[test]
fn ranger_587_la_commande_range_et_se_defait() {
    let mut app = app();
    let avant = app.store.project.clone();
    assert!(app.executer(Commande::Ranger));
    assert!(
        app.executer(Commande::Ranger),
        "un second appui pendant le calcul"
    );
    assert_eq!(app.attentes.ordres.len(), 1, "un seul calcul");
    assert_eq!(
        app.store.project, avant,
        "rien ne bouge avant qu'il finisse"
    );
    attendre(&mut app);
    let (q, r) = (boite(&app, "q"), boite(&app, "r"));
    let ecart = (r.left - q.left).abs() + (r.top - q.bottom() - 32.0).abs();
    assert!(ecart < 1e-6, "la réponse sous sa question : {q:?} {r:?}");
    assert!(boite(&app, "m").width < 1000.0, "la membrane se referme");
    let sens = app
        .store
        .project
        .annotation(&app.store.project.active_board_id, "f");
    assert!(
        matches!(sens, Some(Annotation::Arrow { source_id: Some(s), .. }) if s == "q"),
        "la flèche descend"
    );
    app.consigner();
    assert!(
        app.store.journal.des_agents.contains("f"),
        "retournée, elle reste à l'IA qui l'a posée"
    );
    assert_eq!(app.store.undo_depth(), 1, "un seul geste");
    app.executer(Commande::Ranger);
    attendre(&mut app);
    assert_eq!(
        app.store.undo_depth(),
        1,
        "déjà rangé : aucun geste de plus"
    );
    assert!(app.store.undo());
    assert_eq!(app.store.project, avant);
}

/// **Il écrit pendant le calcul** : ce qu'il a fait reste, et le rangement se fait quand même.
#[test]
fn ranger_587_le_tableau_change_pendant_le_calcul() {
    let mut app = app();
    let b = app.store.project.active_board_id.clone();
    app.executer(Commande::Ranger);
    app.store
        .update_annotation(&b, "r", |a| a.translate(-500.0, 40.0));
    app.store.add_annotation(
        &b,
        Annotation::text("neuf", 9000.0, 0.0, "écrit pendant ce temps"),
    );
    attendre(&mut app);
    assert_eq!(boite(&app, "r").left, boite(&app, "q").left);
    let ecart = boite(&app, "neuf").left - boite(&app, "m").right();
    assert!((0.0..200.0).contains(&ecart), "rangé aussi : {ecart}");
}

/// **Quelqu'un écrit sans s'arrêter** : une copie d'avant ne se pose jamais, le calcul repart sur son fil sans rien bouger ; après
/// [`ESSAIS`] départs, il se fait sur place.
#[test]
fn ranger_594_une_copie_d_avant_repart_puis_se_fait_sur_place() {
    let mut app = app();
    let b = app.store.project.active_board_id.clone();
    app.executer(Commande::Ranger);
    for depart in 1..=ESSAIS + 1 {
        app.store
            .update_annotation(&b, "r", |a| a.translate(0.0, 7.0));
        let avant = app.store.project.clone();
        let debut = std::time::Instant::now();
        while (app.attentes.ordres.first()).is_some_and(|o| o.essais < depart) {
            assert!(debut.elapsed().as_secs() < 20, "le calcul ne revient pas");
            app.poursuivre_les_ordres();
            std::thread::yield_now();
        }
        if depart <= ESSAIS {
            assert_eq!(app.attentes.ordres.len(), 1, "départ {depart} : reparti");
            assert_eq!(app.store.project, avant, "départ {depart} : rien ne bouge");
        }
    }
    assert!(app.attentes.ordres.is_empty(), "sur place, enfin");
    assert_eq!(boite(&app, "r").left, boite(&app, "q").left);
}

/// Le message affiché a été vu, et la main appuie au milieu de son bouton.
fn appuyer_sur_revenir(app: &mut GlucoseApp, (l, h): (f32, f32)) {
    let vu = app.ui.current_toast.as_ref().expect("un message");
    vu.montrer();
    let visible = app.ui.ecran_visible((l, h));
    let (typo, echelle) = (&app.renderer.typography, app.ui.scale_factor);
    let sous = app.ui.sous_les_barres(&app.store);
    let bas = crate::ui::toast::bas_du_toast(sous, typo, (visible, echelle));
    let (x, y, bl, bh) = (vu.placer(typo, (visible, bas), echelle).bouton).expect("un bouton");
    app.mouse_pos = (f64::from(x + bl / 2.0), f64::from(y + bh / 2.0));
    app.handle_mouse_down(winit::event::MouseButton::Left, l, h);
    app.handle_mouse_up(winit::event::MouseButton::Left);
}

/// **REVENIR-1 — le bouton du message défait ce rangement**, au bureau comme sur un écran étroit, et `Ctrl+Y` le refait.
#[test]
fn ranger_594_revenir_defait_ce_rangement() {
    for ecran in [(1440.0, 900.0), (360.0, 760.0)] {
        let mut app = app();
        let avant = app.store.project.boards.clone();
        ranger(&mut app);
        let range = app.store.project.boards.clone();
        appuyer_sur_revenir(&mut app, ecran);
        assert_eq!(app.store.project.boards, avant, "{ecran:?}");
        assert!(app.executer(Commande::Retablir));
        assert_eq!(app.store.project.boards, range, "{ecran:?} : refait");
        ranger(&mut app);
        let dit = app.ui.current_toast.as_ref().expect("dit");
        assert_eq!(dit.revenir, None, "rien n'a bougé : rien à défaire");
    }
}

/// **REVENIR-2 — une IA a écrit entre-temps** : les nœuds reviennent, ce qu'elle a posé reste, le message dit combien, et un
/// seul `Ctrl+Z` rend le rangement. « Ranger » les reprend ensuite : revenir n'est pas sortir un nœud de son fil.
#[test]
fn ranger_595_revenir_apres_une_ia() {
    let mut app = app();
    let (q, r) = (boite(&app, "q"), boite(&app, "r"));
    ranger(&mut app);
    let range = boite(&app, "r");
    assert_ne!((r.left, r.top), (range.left, range.top));
    poser(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"r3","texte":"Entre-temps.","x":6000,"y":0}"#,
    );
    let r3 = boite(&app, "r3");
    appuyer_sur_revenir(&mut app, (1440.0, 900.0));
    let coin = |r: Rect| (r.left, r.top);
    assert_eq!(coin(boite(&app, "q")), coin(q));
    assert_eq!(coin(boite(&app, "r")), coin(r));
    assert_eq!(boite(&app, "r3"), r3);
    let dit = app.ui.toast_message().expect("il le dit").to_string();
    assert!(
        dit.contains("à leur place d'avant") || dit.contains("à sa place d'avant"),
        "{dit}"
    );
    assert!(app.executer(Commande::Annuler));
    assert_eq!(coin(boite(&app, "r")), coin(range), "un seul Ctrl+Z");
    assert!(app.executer(Commande::Retablir));
    app.consigner();
    ranger(&mut app);
    assert_eq!(
        boite(&app, "r").left,
        boite(&app, "q").left,
        "« Ranger » le reprend"
    );
}

/// **Revenir n'est pas sortir un nœud de son fil** : « Ranger » le reprend. Hors de toute membrane, où rien ne l'emporte, et sa
/// flèche descend déjà : le retour n'est que des places, comme un glisser de la main.
#[test]
fn ranger_596_ce_qui_est_revenu_se_range_encore() {
    let mut app = app();
    let b = app.store.project.active_board_id.clone();
    let question = Annotation::text("r8", 9000.0, 0.0, "Pourquoi la nuit est noire ?");
    app.store.add_annotation(&b, question);
    for (outil, a) in [
        (
            "glucose_poser_texte",
            r#"{"id":"r9","texte":"Le paradoxe d'Olbers.","x":12000,"y":1500}"#,
        ),
        (
            "glucose_relier",
            r#"{"id":"f9","source":"r8","cible":"r9","texte":"réponse"}"#,
        ),
    ] {
        poser(&mut app, outil, a);
    }
    app.store.clear_selection();
    app.consigner();
    let r9 = boite(&app, "r9");
    ranger(&mut app);
    assert_eq!(
        boite(&app, "r9").left,
        boite(&app, "r8").left,
        "dans le fil"
    );
    poser(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"r3","texte":"Entre-temps.","x":30000,"y":0}"#,
    );
    appuyer_sur_revenir(&mut app, (1440.0, 900.0));
    assert_eq!(boite(&app, "r9"), r9);
    app.consigner();
    ranger(&mut app);
    assert_eq!(boite(&app, "r9").left, boite(&app, "r8").left, "repris");
}

/// Ce qui est parti revient numéroté, comme la salle le ferait, après ces lettres d'un autre.
fn la_salle_repond(app: &mut GlucoseApp, n: &mut u64, des_autres: Vec<GestePartage>) {
    app.store.partager_les_gestes();
    let mut lettres: Vec<_> = (des_autres.into_iter().enumerate())
        .map(|(k, g)| (format!("k3-{n}-{k}"), g))
        .collect();
    for s in app.store.prendre_les_sortants() {
        match s.envoi {
            Envoi::Geste(g) => lettres.push((s.id, g)),
            Envoi::Base(_) => lettres.push((s.id, GestePartage::default())),
            Envoi::Ecrit { .. } => {}
        }
    }
    for (id, geste) in lettres {
        *n += 1;
        let main = Main::Participant {
            nom: "Bob".into(),
            marque: "k3".into(),
        };
        app.store.recevoir(Arrivee {
            n: *n,
            id,
            main,
            geste,
        });
    }
    app.store.appliquer_les_arrivees();
}

/// **Retiré parce qu'un autre a déplacé un de ses nœuds** (🐞 380), le rangement se dit, et un second « Ranger » reprend tout : ses
/// nœuds ne sont pas sortis de leur fil par une main.
#[test]
fn ranger_380_retire_il_se_dit_et_se_refait() {
    let mut app = app();
    let b = app.store.project.active_board_id.clone();
    let question = Annotation::text("r8", 9000.0, 0.0, "Pourquoi la nuit est noire ?");
    app.store.add_annotation(&b, question);
    let reponse = r#"{"id":"r9","texte":"Le paradoxe d'Olbers.","x":12000,"y":1500}"#;
    poser(&mut app, "glucose_poser_texte", reponse);
    let fleche = r#"{"id":"f9","source":"r8","cible":"r9","texte":"réponse"}"#;
    poser(&mut app, "glucose_relier", fleche);
    app.store.clear_selection();
    assert!(app.store.partager_ce_canevas("a7"));
    app.store.relier_a_la_salle(true);
    let mut n = 0;
    la_salle_repond(&mut app, &mut n, Vec::new());
    app.consigner();
    let r9 = boite(&app, "r9");
    ranger(&mut app);
    assert_eq!(boite(&app, "r9").left, boite(&app, "r8").left);
    let pas = Deplacement {
        board: b,
        delta: (40.0, 0.0),
        images: Vec::new(),
        annotations: vec!["r9".into()],
        bouts: Vec::new(),
        folders: Vec::new(),
    };
    let editions = vec![EditionPartagee::Deplacement(pas)];
    la_salle_repond(&mut app, &mut n, vec![GestePartage { editions }]);
    assert_eq!(
        boite(&app, "r9").left,
        r9.left + 40.0,
        "le pas de Bob, seul"
    );
    assert_eq!(
        app.dire_les_rangements_retires().as_deref(),
        Some(RANGEMENT_CROISE)
    );
    assert_eq!(app.dire_les_rangements_retires(), None, "une fois");
    la_salle_repond(&mut app, &mut n, Vec::new());
    app.consigner();
    ranger(&mut app);
    assert_eq!(boite(&app, "r9").left, boite(&app, "r8").left, "repris");
    la_salle_repond(&mut app, &mut n, Vec::new());
    assert_eq!(app.dire_les_rangements_retires(), None, "il reste");
}

/// **La vue ne revient que s'il ne voit plus rien** : là où il s'est mis pour regarder la réponse, elle est repartie, et la
/// vue d'avant le rangement revient. La question, elle, est encore sous ses yeux : rien ne bouge. Une IA a écrit, ou non.
#[test]
fn ranger_596_la_vue_revient_s_il_ne_voit_plus_rien() {
    for (regarde, une_ia) in [("r", false), ("r", true), ("q", false), ("q", true)] {
        let mut app = app();
        // Hors de toute membrane, dont le cadre se verrait encore.
        let b = app.store.project.active_board_id.clone();
        for id in ["q", "r"] {
            app.store
                .update_annotation(&b, id, |a| a.set_membrane_id(None));
        }
        app.store.remove_annotations(&b, &["m"]);
        app.consigner();
        app.store.journal.clear();
        let vue = app.store.viewport();
        ranger(&mut app);
        assert_ne!(app.vol.cible(), Some(vue), "la vue part voir les colonnes");
        let la = boite(&app, regarde);
        assert_ne!(boite(&app, "r").left, 3000.0, "rangée");
        app.vol.poser();
        let pres = Viewport {
            x: 20.0 - la.left * 8.0,
            y: 130.0 - la.top * 8.0,
            scale: 8.0,
        };
        app.store.set_viewport(&b, pres);
        if une_ia {
            poser(
                &mut app,
                "glucose_poser_texte",
                r#"{"id":"r3","texte":"Plus loin.","x":60000,"y":0}"#,
            );
        }
        appuyer_sur_revenir(&mut app, (1440.0, 900.0));
        let voulue = (regarde == "r").then_some(vue);
        assert_eq!(
            app.vol.cible(),
            voulue,
            "il regarde {regarde}, une IA a écrit : {une_ia}"
        );
    }
}

/// Ce qu'une IA a mis ailleurs depuis y reste, et se compte.
#[test]
fn ranger_595_revenir_laisse_ce_qu_une_ia_a_deplace() {
    let mut app = app();
    ranger(&mut app);
    let place = r#"{"id":"r","x":2000,"y":3000}"#;
    poser(&mut app, "glucose_deplacer", place);
    let r = boite(&app, "r");
    appuyer_sur_revenir(&mut app, (1440.0, 900.0));
    assert_eq!(boite(&app, "r"), r);
    let dit = app.ui.toast_message().expect("il le dit");
    assert!(dit.ends_with("1 reste où on l'a mis depuis"), "{dit}");
}

/// **Ce qu'il a posé lui-même entre-temps ne bouge pas** : le nœud qui revient se met à côté, et le message le dit.
#[test]
fn ranger_596_revenir_laisse_ce_qu_il_a_pose() {
    let mut app = app();
    let (r, avant) = (boite(&app, "r"), boite(&app, "m"));
    ranger(&mut app);
    let b = app.store.project.active_board_id.clone();
    // Là où la réponse reviendra, une fois la membrane remise.
    let m = boite(&app, "m");
    let (x, y) = (r.left + m.left - avant.left, r.top + m.top - avant.top);
    let mut a_lui = Annotation::text("a-lui", x, y, "Ma note.");
    a_lui.set_membrane_id(
        app.store
            .project
            .annotation(&b, "r")
            .and_then(|a| a.membrane_id().map(str::to_string)),
    );
    app.store.add_annotation(&b, a_lui);
    let (la, m) = (boite(&app, "a-lui"), boite(&app, "m"));
    appuyer_sur_revenir(&mut app, (1440.0, 900.0));
    let suivie = (
        la.left + boite(&app, "m").left - m.left,
        la.top + boite(&app, "m").top - m.top,
    );
    let ici = boite(&app, "a-lui");
    assert_eq!(
        (ici.left, ici.top),
        suivie,
        "elle suit sa membrane, rien d'autre"
    );
    assert!(!ici.overlaps(boite(&app, "r")));
    let dit = app.ui.toast_message().expect("il le dit");
    assert!(dit.contains("1 juste à côté, sa place est prise"), "{dit}");
}

/// **Le jour de naissance vient de l'histoire du document**, et il décide de l'ordre d'une discussion.
#[test]
fn ranger_596_l_ordre_est_celui_de_l_histoire() {
    for (q, r) in [(1, 2), (2, 1)] {
        let mut app = app();
        let b = app.store.project.active_board_id.clone();
        let nes = app.store.journal.provenances.get_mut(&b).expect("écrits");
        assert!(
            ["q", "r"].iter().all(|i| nes[*i].ne.is_some()),
            "nés dans l'histoire"
        );
        nes.get_mut("q").expect("q").ne = Some(q);
        nes.get_mut("r").expect("r").ne = Some(r);
        ranger(&mut app);
        assert_eq!(boite(&app, "q").top < boite(&app, "r").top, q < r);
    }
}

/// **Ce qui n'a pas pu se ranger se dit, avec sa raison** ; « déjà rangé », seulement quand tout l'est.
#[test]
fn ranger_596_le_message_dit_ce_qui_reste() {
    let dit = |bougent: usize, fils, tenus, a_cheval| {
        let r = Rect::new(0.0, 0.0, 1.0, 1.0);
        ce_qui_a_bouge(&EnOrdre {
            places: vec![("a".to_string(), r, r); bougent],
            fils,
            tenus,
            a_cheval,
            ..EnOrdre::default()
        })
    };
    assert_eq!(dit(0, 0, 0, 0), "Déjà rangé : rien n'a bougé");
    assert_eq!(
        dit(30, 12, 1, 0),
        "12 fils rangés, 30 nœuds déplacés · 1 fil est resté, une photo verrouillée le tient"
    );
    assert_eq!(
        dit(0, 0, 2, 1),
        "Rien n'a bougé · 2 fils sont restés, des photos verrouillées les tiennent · 1 fil est resté, il est dans deux membranes"
    );
}

/// Un document qu'on quitte emporte son calcul : rien ne se pose dans le suivant.
#[test]
fn ranger_587_un_autre_document_ne_recoit_rien() {
    let mut app = app();
    app.executer(Commande::Ranger);
    app.oublier_ce_qui_attendait();
    assert!(app.attentes.ordres.is_empty());
}

/// **Une IA range la membrane qu'elle nomme**, sous son nom, et lit ce qui a bougé.
#[test]
fn ranger_587_une_ia_range_une_membrane() {
    let mut app = app();
    let lu = ia(&mut app, "glucose_mettre_en_ordre", r#"{"dans":"m"}"#).expect("rangé");
    assert_eq!(lu.get("fils"), Some(&Json::Nombre(1.0)));
    assert_eq!(boite(&app, "r").left, boite(&app, "q").left);
    assert_eq!(app.store.undo_depth(), 1);
    for refus in [r#"{"dans":"q"}"#, r#"{"dans":"rien"}"#, "{}"] {
        assert!(
            ia(&mut app, "glucose_mettre_en_ordre", refus).is_err(),
            "{refus}"
        );
    }
    assert_eq!(app.store.undo_depth(), 1, "un refus n'écrit rien");
}

/// Le nœud glissé à la main, d'un trait, comme la souris le fait.
fn glisser(app: &mut GlucoseApp, id: &str, (dx, dy): (f64, f64)) {
    let b = app.store.project.active_board_id.clone();
    app.store.clear_selection();
    app.store.select_annotation(id.to_string(), false);
    app.store.move_selected(&b, dx, dy);
    app.store.clear_selection();
}

fn ranger(app: &mut GlucoseApp) {
    app.executer(Commande::Ranger);
    attendre(app);
}

/// **Un nœud sorti d'un fil exprès reste dehors**, trois rangements de suite ; remis dans la colonne, il est rentré.
#[test]
fn ranger_587_ce_qu_il_a_sorti_reste_dehors() {
    let mut app = app();
    poser(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"r2","texte":"Encore.","x":2000,"y":900,"dans":"m"}"#,
    );
    poser(
        &mut app,
        "glucose_relier",
        r#"{"id":"f2","source":"r2","cible":"q","texte":"réponse"}"#,
    );
    ranger(&mut app);
    let (q, r2) = (boite(&app, "q"), boite(&app, "r2"));
    assert_eq!(r2.left, q.left, "dans le fil");
    glisser(&mut app, "r2", (900.0, 0.0));
    for fois in 1..=3 {
        ranger(&mut app);
        assert!(
            boite(&app, "r2").left > boite(&app, "q").right(),
            "{fois} : ramené"
        );
        assert_eq!(
            boite(&app, "r").left,
            boite(&app, "q").left,
            "{fois} : le reste du fil"
        );
    }
    let (r, r2) = (boite(&app, "r"), boite(&app, "r2"));
    glisser(
        &mut app,
        "r2",
        (r.left - r2.left, r.bottom() + 10.0 - r2.top),
    );
    ranger(&mut app);
    assert_eq!(
        boite(&app, "r2").top,
        boite(&app, "r").bottom() + 32.0,
        "rentré"
    );
}

/// **Un nœud neuf n'est pas un nœud sorti** : posé puis glissé à côté, il entre dans son fil. Et un « Ranger » défait ne
/// retient rien.
#[test]
fn ranger_587_un_noeud_neuf_entre_et_un_rangement_defait_ne_compte_pas() {
    let mut app = app();
    ranger(&mut app);
    poser(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"r2","texte":"Encore.","x":2000,"y":900,"dans":"m"}"#,
    );
    poser(
        &mut app,
        "glucose_relier",
        r#"{"id":"f2","source":"r2","cible":"q","texte":"réponse"}"#,
    );
    glisser(&mut app, "r2", (300.0, 50.0));
    ranger(&mut app);
    assert_eq!(
        boite(&app, "r2").left,
        boite(&app, "q").left,
        "le neuf entre"
    );
    assert!(app.executer(Commande::Annuler));
    app.consigner();
    glisser(&mut app, "r2", (40.0, 0.0));
    ranger(&mut app);
    assert_eq!(
        boite(&app, "r2").left,
        boite(&app, "q").left,
        "défait, il ne compte pas"
    );
}

/// **Un écrit par rangement**, que la Time Machine montre et que les IA ne lisent pas ; rien de bougé, rien d'écrit.
#[test]
fn ranger_587_un_ecrit_par_rangement() {
    let mut app = app();
    ranger(&mut app);
    ranger(&mut app);
    let o = app.lire_l_histoire().expect("une histoire");
    let ecrits: Vec<(&str, &[String])> = (o.notes.iter())
        .map(|n| (n.texte.as_str(), n.sujets.as_slice()))
        .collect();
    assert_eq!(
        ecrits,
        [("1 fil rangé", ["q".to_string(), "r".to_string()].as_slice())]
    );
    let lu = ia(&mut app, "glucose_histoire", "{}")
        .expect("lue")
        .ecrire();
    assert!(!lu.contains("fil rangé"), "{lu}");
}
