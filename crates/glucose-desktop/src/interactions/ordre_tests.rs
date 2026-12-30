//! « Ranger » joué sur le vrai `GlucoseApp` : la commande, le calcul à part, le geste d'une IA.

use super::*;
use glucose_core::geometry::Rect;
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

pub(crate) fn poser(app: &mut GlucoseApp, outil: &str, a: &str) {
    ia(app, outil, a).expect("posé");
}

/// Une question à lui, la réponse d'une IA à l'autre bout de la membrane.
pub(crate) fn app() -> GlucoseApp {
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

pub(crate) fn boite(app: &GlucoseApp, id: &str) -> Rect {
    let b = app.store.project.active_board_id.clone();
    app.store.project.annotation(&b, id).expect(id).bounds()
}

/// La boucle repasse jusqu'à ce que le calcul soit posé. **Aucune image ne passe** : le fil la réveille, il n'en demande pas, et
/// « Ranger » attendait que la souris bouge (fiche 592).
pub(crate) fn attendre(app: &mut GlucoseApp) {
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
    let avant = tableaux(&app);
    assert!(app.executer(Commande::Ranger));
    assert!(
        app.executer(Commande::Ranger),
        "un second appui pendant le calcul"
    );
    assert_eq!(app.attentes.ordres.len(), 1, "un seul calcul");
    assert_eq!(tableaux(&app), avant, "rien ne bouge avant qu'il finisse");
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
    assert_eq!(tableaux(&app), avant);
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

/// Les tableaux, où qu'on les regarde : la vue suit ce qu'on regarde, au dernier bit près.
pub(crate) fn tableaux(app: &GlucoseApp) -> Vec<Board> {
    let mut b = app.store.project.boards.clone();
    b.iter_mut().for_each(|b| b.viewport = Viewport::default());
    b
}

/// Le message affiché a été vu : le milieu de son bouton.
pub(crate) fn milieu_de_revenir(app: &GlucoseApp, (l, h): (f32, f32)) -> (f64, f64) {
    let vu = app.ui.current_toast.as_ref().expect("un message");
    vu.montrer();
    let visible = app.ui.ecran_visible((l, h));
    let (typo, echelle) = (&app.renderer.typography, app.ui.scale_factor);
    let sous = app.ui.sous_les_barres(&app.store);
    let bas = crate::ui::toast::bas_du_toast(sous, typo, (visible, echelle));
    let (x, y, bl, bh) = (vu.placer(typo, (visible, bas), echelle).bouton).expect("un bouton");
    (f64::from(x + bl / 2.0), f64::from(y + bh / 2.0))
}

/// La main appuie au milieu de ce bouton.
pub(crate) fn appuyer_sur_revenir(app: &mut GlucoseApp, (l, h): (f32, f32)) {
    app.mouse_pos = milieu_de_revenir(app, (l, h));
    app.handle_mouse_down(winit::event::MouseButton::Left, l, h);
    app.handle_mouse_up(winit::event::MouseButton::Left);
}

/// **REVENIR-1 — le bouton du message défait ce rangement**, au bureau comme sur un écran étroit, et `Ctrl+Y` le refait.
#[test]
fn ranger_594_revenir_defait_ce_rangement() {
    for ecran in [(1440.0, 900.0), (360.0, 760.0)] {
        let mut app = app();
        let avant = tableaux(&app);
        ranger(&mut app);
        let range = tableaux(&app);
        appuyer_sur_revenir(&mut app, ecran);
        assert_eq!(tableaux(&app), avant, "{ecran:?}");
        assert!(app.executer(Commande::Retablir));
        assert_eq!(tableaux(&app), range, "{ecran:?} : refait");
        ranger(&mut app);
        let dit = app.ui.current_toast.as_ref().expect("dit");
        assert!(dit.bouton.is_none(), "rien n'a bougé : rien à défaire");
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
    // « Ranger » la retournerait, et le retour ne serait plus fait que de places.
    app.store.remove_annotations(&b, &["f"]);
    let question = Annotation::text("r8", 9000.0, 0.0, "Pourquoi la nuit est noire ?");
    app.store.add_annotation(&b, question);
    for (outil, a) in [
        (
            "glucose_poser_texte",
            r#"{"id":"r9","texte":"Le paradoxe d'Olbers.","x":12000,"y":1500}"#,
        ),
        (
            "glucose_poser_texte",
            r#"{"id":"r10","texte":"Elle ne l'est pas partout.","x":9000,"y":300}"#,
        ),
        (
            "glucose_relier",
            r#"{"id":"f9","source":"r8","cible":"r9","texte":"réponse"}"#,
        ),
        (
            "glucose_relier",
            r#"{"id":"f10","source":"r8","cible":"r10","texte":"réponse"}"#,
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
        ce_qui_a_bouge(
            "Tout est rangé",
            &EnOrdre {
                places: vec![("a".to_string(), r, r); bougent],
                fils,
                tenus,
                a_cheval,
                ..EnOrdre::default()
            },
        )
    };
    assert_eq!(dit(0, 0, 0, 0), "Déjà rangé : rien n'a bougé");
    assert_eq!(
        dit(30, 12, 1, 0),
        "Tout est rangé : 12 fils rangés, 30 nœuds déplacés · 1 fil est resté, une photo verrouillée le tient"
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

pub(crate) fn ranger(app: &mut GlucoseApp) {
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

/// **Un nœud choisi hors de toute membrane ne range pas tout le tableau** (fiche 654) : le bouton suit
/// la loi de la commande et du menu. Rien de choisi, il range le tableau.
#[test]
fn ranger_654_un_noeud_hors_de_toute_membrane_ne_range_rien() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::text("seul", 9000.0, 9000.0, "seul"));
    app.store.clear_selection();
    app.store.select_annotation("seul".to_string(), false);
    let ecran = app.screen_frame(1440.0, 900.0);
    app.apply_ui_action(crate::ui::UiAction::Ranger, ecran);
    assert!(app.attentes.ordres.is_empty(), "rien ne se calcule");
    app.store.clear_selection();
    app.apply_ui_action(crate::ui::UiAction::Ranger, ecran);
    assert_eq!(app.attentes.ordres.len(), 1, "le tableau se range");
}

/// **Arrêtée, l'IA ne range plus** (🐞 524) : le calcul qu'elle avait demandé ne se pose pas.
#[test]
fn discussion_693_un_rangement_arrete_ne_se_pose_pas() {
    use std::sync::atomic::{AtomicBool, Ordering};
    for arretee in [false, true] {
        let mut app = app();
        let avant = boite(&app, "r");
        let arret = std::sync::Arc::new(AtomicBool::new(false));
        let (reponse, _recu) = mpsc::channel();
        app.ordre_pour_un_agent(Demande {
            appel: protocole::Appel {
                id: Json::Nul,
                nom: "glucose_mettre_en_ordre".into(),
                arguments: Json::lire(r#"{"dans":"m"}"#).expect("JSON"),
                client: "une IA".into(),
                moderne: true,
                portee: Default::default(),
            },
            reponse,
            cle: None,
            sort: crate::agents::sort::Sort::par(&arret),
        });
        arret.store(arretee, Ordering::SeqCst);
        attendre(&mut app);
        assert_eq!(boite(&app, "r") == avant, arretee, "arrêtée : {arretee}");
    }
}
