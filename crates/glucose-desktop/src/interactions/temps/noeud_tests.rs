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
