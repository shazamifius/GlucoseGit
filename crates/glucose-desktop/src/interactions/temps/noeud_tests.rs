//! L'onglet « CE NŒUD » de la Time Machine : son compte, ses crans, et ce qu'il devient quand on choisit autre chose.

use crate::app::GlucoseApp;
use crate::dock::temps::TempsIntent;
use crate::epreuve::Dossier;
use glucose_core::store::{Quoi, RienARendre};
use glucose_core::types::Annotation;
use winit::keyboard::{Key, NamedKey};

fn poser(app: &mut GlucoseApp, id: &str) {
    let b = app.store.project.active_board_id.clone();
    let y = 300.0 * app.dock_manager.temps.gestes.len() as f64;
    app.store
        .add_annotation(&b, Annotation::text(id, 0.0, y, id));
    app.consigner();
}

fn ecrire(app: &mut GlucoseApp, id: &str, dit: &str) {
    let b = app.store.project.active_board_id.clone();
    app.store.update_annotation(&b, id, |a| {
        if let Annotation::Text { text, .. } = a {
            *text = dit.into();
        }
    });
    app.consigner();
}

/// Six gestes : `a` posé, `b` posé, `a` écrit, `b` retiré, `a` écrit, `c` posé. La Time Machine est ouverte.
fn six_gestes(dossier: &Dossier) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.habiter(dossier);
    poser(&mut app, "a");
    poser(&mut app, "b");
    ecrire(&mut app, "a", "un");
    let b = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&b, &["b"]);
    app.consigner();
    ecrire(&mut app, "a", "deux");
    poser(&mut app, "c");
    app.store.select_annotation("a".into(), false);
    app.basculer_la_machine();
    assert_eq!(app.dock_manager.temps.gestes.len(), 6);
    app
}

/// Les tours de boucle qu'il faut pour que le compte arrive.
fn compte(app: &mut GlucoseApp) -> Vec<usize> {
    for _ in 0..5000 {
        app.suivre_le_noeud();
        if app.attentes.noeud.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(app.attentes.noeud.is_none(), "le fil n'a pas répondu");
    let n = app.dock_manager.temps.noeud.as_ref();
    n.map(|n| n.points.clone()).unwrap_or_default()
}

fn regarde(app: &GlucoseApp) -> Option<usize> {
    app.dock_manager.temps.regarde
}

/// **`Ctrl+H` ouvre toujours toute la Time Machine**, même avec un nœud choisi ; l'onglet se propose, avec son compte. Un clic,
/// et les flèches vont d'un geste du nœud à l'autre.
#[test]
fn ce_noeud_1_l_onglet_se_propose_et_les_fleches_le_suivent() {
    let dossier = Dossier::nouveau("ce-noeud-1");
    let mut app = six_gestes(&dossier);
    assert_eq!(compte(&mut app), [1, 3, 5]);
    assert_eq!(
        app.dock_manager.temps.crans(),
        6,
        "toute l'histoire d'abord"
    );

    app.agir_dans_le_temps(TempsIntent::CeNoeud(true));
    assert_eq!(app.dock_manager.temps.crans(), 3);
    app.agir_dans_le_temps(TempsIntent::Reglette(5));
    // Entrer dans le passé vide la sélection : l'onglet reste.
    assert_eq!(compte(&mut app), [1, 3, 5]);
    let mut vus = vec![regarde(&app)];
    for touche in [
        NamedKey::ArrowLeft,
        NamedKey::ArrowLeft,
        NamedKey::ArrowLeft,
    ] {
        assert!(app.touche_du_temps(&Key::Named(touche)));
        vus.push(regarde(&app));
    }
    assert_eq!(
        vus,
        [Some(5), Some(3), Some(1), Some(1)],
        "au premier, on y reste"
    );
    for _ in 0..3 {
        assert!(app.touche_du_temps(&Key::Named(NamedKey::ArrowRight)));
    }
    assert_eq!(regarde(&app), None, "après le dernier, le présent");
    app.agir_dans_le_temps(TempsIntent::CeNoeud(false));
    assert_eq!(app.dock_manager.temps.crans(), 6);
}

/// **Un geste de plus ne fait relire que lui** : ce qu'on savait reste, même devenu faux exprès.
#[test]
fn ce_noeud_2_seuls_les_gestes_neufs_se_relisent() {
    let dossier = Dossier::nouveau("ce-noeud-2");
    let mut app = six_gestes(&dossier);
    assert_eq!(compte(&mut app), [1, 3, 5]);
    app.dock_manager.temps.noeud.as_mut().unwrap().points = vec![2];
    poser(&mut app, "d");
    app.store.select_annotation("a".into(), false);
    assert_eq!(
        compte(&mut app),
        [2],
        "un geste d'un autre ne l'allonge pas"
    );
    ecrire(&mut app, "a", "trois");
    assert_eq!(compte(&mut app), [2, 8]);
}

/// **L'onglet suit ce qu'on choisit** : un autre nœud, un effacé choisi dans le passé, deux nœuds, plus rien, un autre document.
#[test]
fn ce_noeud_3_l_onglet_suit_le_choix() {
    let dossier = Dossier::nouveau("ce-noeud-3");
    let mut app = six_gestes(&dossier);
    assert_eq!(compte(&mut app), [1, 3, 5]);
    app.store.select_annotation("c".into(), false);
    assert_eq!(compte(&mut app), [6]);
    app.store.select_annotation("a".into(), true);
    assert_eq!(compte(&mut app), [0; 0], "deux nœuds choisis");
    assert!(app.dock_manager.temps.noeud.is_none());

    app.agir_dans_le_temps(TempsIntent::Voir(3));
    let passe = app.disque.voyage.as_mut().expect("le passé");
    passe.passe.select_annotation("b".into(), false);
    assert_eq!(
        compte(&mut app),
        [2, 4],
        "effacé depuis, ses gestes se comptent"
    );
    app.revenir_au_present();
    assert_eq!(compte(&mut app), [0; 0], "plus rien de choisi");

    app.store.select_annotation("a".into(), false);
    assert_eq!(compte(&mut app), [1, 3, 5]);
    app.agir_dans_le_temps(TempsIntent::CeNoeud(true));
    app.store.clear_selection();
    assert_eq!(compte(&mut app), [1, 3, 5], "la réglette est à lui");
    app.oublier_ce_qui_attendait();
    assert!(app.dock_manager.temps.noeud.is_none(), "un autre document");
    app.store.select_annotation("a".into(), false);
    compte(&mut app);
    app.basculer_la_machine();
    app.suivre_le_noeud();
    assert!(app.dock_manager.temps.noeud.is_none(), "fermée");
}

/// **Un document qui commence plein** : le nœud y était déjà, et son premier état est celui d'avant tout geste. Né d'un geste, non.
#[test]
fn ce_noeud_7_deja_la_au_debut_son_premier_etat_se_regarde() {
    let dossier = Dossier::nouveau("ce-noeud-7");
    let mut app = GlucoseApp::new();
    app.habiter(&dossier);
    let mut plein = glucose_core::store::Store::new("plein");
    let b = plein.project.active_board_id.clone();
    plein.add_annotation(&b, Annotation::text("a", 0.0, 0.0, "au départ"));
    app.adopter_ce_projet(plein.project.clone());
    ecrire(&mut app, "a", "un");
    poser(&mut app, "b");
    app.basculer_la_machine();
    for (id, attendus) in [("a", vec![0, 1]), ("b", vec![2])] {
        app.store.select_annotation(id.into(), false);
        assert_eq!(compte(&mut app), attendus, "{id}");
    }
    ecrire(&mut app, "a", "deux");
    app.store.select_annotation("a".into(), false);
    assert_eq!(compte(&mut app), [0, 1, 3], "la suite ne le redit pas");
}

fn texte(app: &GlucoseApp, id: &str) -> Option<String> {
    let p = &app.store.project;
    let note = p.boards.iter().find_map(|b| b.annotation(id));
    note.and_then(Annotation::own_text)
}

/// La réglette au nœud `a`, sur l'état après `k` gestes : ce que le bouton propose.
fn propose(app: &mut GlucoseApp, k: usize) -> Option<Result<Quoi, RienARendre>> {
    app.agir_dans_le_temps(TempsIntent::CeNoeud(true));
    app.agir_dans_le_temps(TempsIntent::Voir(k));
    compte(app);
    let n = app.dock_manager.temps.noeud.as_ref()?;
    n.rendu.map(|r| r.map(|r| r.quoi))
}

/// **Il reprend ce qu'il disait, et rien d'autre ne bouge** : `b` reste retiré, `c` reste posé. On est au présent, le nœud choisi,
/// et un seul `Ctrl+Z` le défait. Le geste s'ajoute à l'histoire.
#[test]
fn ce_noeud_8_restaurer_ne_rend_que_lui() {
    let dossier = Dossier::nouveau("ce-noeud-8");
    let mut app = six_gestes(&dossier);
    compte(&mut app);
    assert_eq!(propose(&mut app, 3), Some(Ok(Quoi::Contenu)));
    let avant = app.store.project.boards.clone();
    app.agir_dans_le_temps(TempsIntent::RestaurerLeNoeud);
    assert_eq!(regarde(&app), None);
    assert_eq!(texte(&app, "a").as_deref(), Some("un"));
    assert_eq!(
        (texte(&app, "b"), texte(&app, "c")),
        (None, Some("c".into()))
    );
    assert!(app.store.est_choisi("a"));
    assert_eq!(app.dock_manager.temps.gestes.len(), 7);
    assert_eq!(compte(&mut app), [1, 3, 5, 7]);
    let n = app.dock_manager.temps.noeud.as_ref().unwrap();
    assert_eq!(n.rendu, None, "au présent, plus rien à rendre");
    assert!(app.store.undo());
    assert_eq!(app.store.project.boards, avant, "Ctrl+Z, d'un coup");
}

/// **Un texte plus long que le nœud d'aujourd'hui** : il grandit dans le même geste, un seul `Ctrl+Z` rend tout.
#[test]
fn ce_noeud_9_il_grandit_pour_son_texte_d_alors() {
    let dossier = Dossier::nouveau("ce-noeud-9");
    let mut app = six_gestes(&dossier);
    app.basculer_la_machine();
    let long = "une ligne\n".repeat(40);
    ecrire(&mut app, "a", &long);
    ecrire(&mut app, "a", "court");
    let avant = app.store.project.boards.clone();
    app.store.select_annotation("a".into(), false);
    app.basculer_la_machine();
    compte(&mut app);
    propose(&mut app, 7);
    let haut = |app: &GlucoseApp| {
        let note = app.store.project.boards[0].annotation("a").unwrap();
        note.rect().unwrap().height
    };
    let petit = haut(&app);
    app.agir_dans_le_temps(TempsIntent::RestaurerLeNoeud);
    assert_eq!(texte(&app, "a"), Some(long));
    assert!(haut(&app) > petit + 200.0, "{petit} puis {}", haut(&app));
    assert!(app.store.undo());
    assert_eq!(app.store.project.boards, avant);
}

/// **Le bouton suit la réglette et le document** : ce qu'il propose change avec l'état regardé, et quand le nœud change sous lui. Ce
/// qu'il n'a pas dit, il ne le fait pas.
#[test]
fn ce_noeud_10_le_bouton_ne_fait_que_ce_qu_il_a_dit() {
    let dossier = Dossier::nouveau("ce-noeud-10");
    let mut app = six_gestes(&dossier);
    compte(&mut app);
    assert_eq!(propose(&mut app, 5), Some(Err(RienARendre::Pareil)));
    assert_eq!(propose(&mut app, 1), Some(Ok(Quoi::Contenu)));
    // Une IA le retire pendant qu'on regarde : le bouton le dit au tour suivant.
    let b = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&b, &["a"]);
    let trop_tot = app.store.project.boards.clone();
    app.agir_dans_le_temps(TempsIntent::RestaurerLeNoeud);
    assert_eq!(app.store.project.boards, trop_tot, "il disait autre chose");
    let retour = Quoi::Retour { copie: false };
    app.dock_manager.temps.noeud = Some(crate::dock::temps::NoeudVu {
        id: "a".into(),
        ..Default::default()
    });
    assert_eq!(propose(&mut app, 3), Some(Ok(retour)));
    app.agir_dans_le_temps(TempsIntent::RestaurerLeNoeud);
    assert_eq!(texte(&app, "a").as_deref(), Some("un"));
}

/// **Un nom resservi n'est pas le même nœud** (🐞 549) : l'IA de cette machine pose « rapport », on le retire, elle en repose un autre sous
/// ce nom. L'ancien revient à côté, en copie ; le neuf garde ses mots, et `Ctrl+Z` ne laisse que lui.
#[test]
fn ce_noeud_11_l_ancien_ne_recrit_pas_celui_qui_a_pris_son_nom() {
    let dossier = Dossier::nouveau("ce-noeud-11");
    let mut app = GlucoseApp::new();
    app.habiter(&dossier);
    let b = app.store.project.active_board_id.clone();
    let pose = |app: &mut GlucoseApp, mots: &str| {
        let b = app.store.project.active_board_id.clone();
        let note = Annotation::text("rapport", 0.0, 0.0, mots);
        let geste = app.store.geste_d_agent(|s| {
            s.add_annotation(&b, note);
            Ok(())
        });
        assert!(geste.is_ok());
        une_autre_milliseconde(app);
    };
    pose(&mut app, "le premier");
    ecrire(&mut app, "rapport", "le premier, relu");
    une_autre_milliseconde(&mut app);
    app.store.remove_annotations(&b, &["rapport"]);
    une_autre_milliseconde(&mut app);
    pose(&mut app, "le second");
    ecrire(&mut app, "rapport", "le second, relu");
    app.store.select_annotation("rapport".into(), false);
    app.basculer_la_machine();
    compte(&mut app);
    // Le second, à un état d'avant le sien : c'est bien lui, il se récrit sur place.
    assert_eq!(propose(&mut app, 4), Some(Ok(Quoi::Contenu)));
    let copie = Some(Ok(Quoi::Retour { copie: true }));
    assert_eq!(propose(&mut app, 1), copie);
    assert_eq!(propose(&mut app, 2), copie);
    app.agir_dans_le_temps(TempsIntent::RestaurerLeNoeud);
    let mots = |app: &GlucoseApp| -> Vec<String> {
        let notes = app.store.project.boards[0].annotations.iter();
        // Sans le texte de bienvenue.
        let mots = notes.filter_map(Annotation::own_text);
        mots.filter(|m| m.starts_with("le ")).collect()
    };
    assert_eq!(texte(&app, "rapport").as_deref(), Some("le second, relu"));
    assert_eq!(mots(&app), ["le second, relu", "le premier, relu"]);
    assert!(app.store.undo());
    assert_eq!(mots(&app), ["le second, relu"]);
}

/// **Il prend sa place pendant qu'on regarde le passé** : l'histoire lue en entrant ne le connaît pas, et l'ancien revient à côté quand même.
#[test]
fn ce_noeud_12_un_nom_repris_pendant_qu_on_regarde() {
    let dossier = Dossier::nouveau("ce-noeud-12");
    let mut app = six_gestes(&dossier);
    compte(&mut app);
    assert_eq!(propose(&mut app, 1), Some(Ok(Quoi::Contenu)));
    let b = app.store.project.active_board_id.clone();
    une_autre_milliseconde(&mut app);
    app.store.remove_annotations(&b, &["a"]);
    une_autre_milliseconde(&mut app);
    app.store
        .add_annotation(&b, Annotation::text("a", 0.0, 0.0, "un autre"));
    app.consigner();
    let copie = Some(Ok(Quoi::Retour { copie: true }));
    assert_eq!(propose(&mut app, 1), copie);
    app.agir_dans_le_temps(TempsIntent::RestaurerLeNoeud);
    assert_eq!(texte(&app, "a").as_deref(), Some("un autre"));
}

/// **Seul, sans IA** (🐞 549) : le dernier texte et sa flèche effacés, le document fermé puis rouvert, un texte et une flèche neufs. Rendre
/// l'ancien ne touche pas aux neufs, et chaque nom ne sert qu'une fois.
#[test]
fn ce_noeud_13_rouvert_l_ancien_revient_a_cote_des_neufs() {
    let d = crate::persist::disque::tests::dossier("ce-noeud-13");
    let chemin = d.join("noms.glucose");
    let mut app = crate::persist::disque::tests::application(&d);
    app.save_to(chemin.clone());
    let b = app.store.project.active_board_id.clone();
    let poser_deux = |app: &mut GlucoseApp, texte_sur: &str, fleche_sur: &str, mots: &str| {
        let (t, f) = (
            app.store.generate_id("text"),
            app.store.generate_id("arrow"),
        );
        let note = Annotation::text(&t, 0.0, 0.0, mots);
        app.store.add_annotation(texte_sur, note);
        let mut fleche = Annotation::arrow(&f, 0.0, 0.0, 90.0, 90.0);
        if let Annotation::Arrow { source_id, .. } = &mut fleche {
            *source_id = (texte_sur == fleche_sur).then(|| t.clone());
        }
        app.store.add_annotation(fleche_sur, fleche);
        une_autre_milliseconde(app);
        (t, f)
    };
    let (ancien, fleche) = poser_deux(&mut app, &b, &b, "l'ancien");
    let gestes = app.store.project.boards[0].annotations.len();
    app.store.remove_annotations(&b, &[&ancien, &fleche]);
    app.save_to(chemin.clone());
    assert!(app.store.project.boards[0].annotations.len() + 2 == gestes);
    drop(app);

    let mut app = crate::persist::disque::tests::application(&d);
    let (dit, alerte) = app.ouvrir_et_dire(chemin);
    assert!(!alerte, "{dit}");
    let ailleurs = app.store.add_board("Ailleurs");
    let (neuf, _) = poser_deux(&mut app, &b, &ailleurs, "le neuf");
    app.basculer_la_machine();
    let k = (0..=app.dock_manager.temps.gestes.len()).find(|k| {
        app.agir_dans_le_temps(TempsIntent::Reglette(*k));
        let passe = app.disque.voyage.as_ref().map(|v| &v.passe.project);
        passe.is_some_and(|p| {
            let notes = &p.boards[0].annotations;
            notes.iter().any(|a| a.id() == ancien) && notes.iter().any(|a| a.id() == fleche)
        })
    });
    let voyage = app.disque.voyage.as_ref().expect("dans le passé");
    let (passe, histoire) = (voyage.passe.project.clone(), voyage.ouvert.clone());
    let alors = glucose_core::store::Alors {
        projet: &passe,
        histoire: &histoire.gestes,
        rang: k.expect("il est dans l'histoire"),
        salle: false,
    };
    app.revenir_au_present();
    assert!(app.store.rendre_un_noeud(alors, &ancien).is_some());
    assert_eq!(texte(&app, &neuf).as_deref(), Some("le neuf"));
    let notes = || app.store.project.boards.iter().flat_map(|t| &t.annotations);
    assert!(notes().any(|a| a.own_text().as_deref() == Some("l'ancien")));
    let mut noms: Vec<&str> = notes().map(Annotation::id).collect();
    let combien = noms.len();
    noms.sort_unstable();
    noms.dedup();
    assert_eq!(noms.len(), combien, "un nom, un nœud : {noms:?}");
    let _ = std::fs::remove_dir_all(&d);
}

/// Le geste s'écrit, et le suivant aura un autre instant : une épreuve va plus vite qu'une main ou qu'une IA.
fn une_autre_milliseconde(app: &mut GlucoseApp) {
    app.consigner();
    std::thread::sleep(std::time::Duration::from_millis(2));
}
