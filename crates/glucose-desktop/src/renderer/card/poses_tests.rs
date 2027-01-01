use super::*;
use glucose_core::store::Store;
use glucose_core::types::{BoardImage, CanvasFolder};

/// Un texte de 200 × 100 à cette place.
fn texte(id: &str, x: f64, y: f64) -> Annotation {
    let mut t = Annotation::text(id, x, y, "mot");
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(200.0), Some(100.0));
    }
    t
}

/// Un tableau de textes seuls : « nu », puis, chacun sur sa chose, « photo », « dossier », « note », « texte » ; « voile » dans une
/// membrane, « bord » contre une photo sans la toucher.
fn tableau() -> Store {
    let mut store = Store::new("poses");
    let b = store.project.active_board_id.clone();
    store.add_image(&b, BoardImage::new("p", 1100.0, 50.0, 100.0, 100.0));
    if let Some(board) = store.active_board_mut() {
        let mut d = CanvasFolder::new("d", "d", "ailleurs");
        (d.x, d.y) = (2150.0, 50.0);
        board.folders.push(d);
    }
    for a in [
        texte("nu", 0.0, 0.0),
        texte("photo", 1000.0, 0.0),
        texte("dossier", 2000.0, 0.0),
        Annotation::sticky("n", 3050.0, 20.0, "note"),
        texte("note", 3000.0, 0.0),
        texte("dessous", 4000.0, 0.0),
        texte("texte", 4150.0, 50.0),
        Annotation::membrane("m", 4900.0, -100.0, 500.0, 500.0),
        texte("voile", 5000.0, 0.0),
        texte("bord", 1150.0, 0.0),
    ] {
        store.add_annotation(&b, a);
    }
    store
}

fn poses(r: &Renderer) -> Vec<String> {
    let mut v: Vec<String> = r.defilement.poses.textes.iter().cloned().collect();
    v.sort();
    v
}

/// **Celui qui a quelque chose sous lui, et lui seul** : le texte du dessous reste nu, une membrane ne compte pas.
#[test]
fn texte_nu_676_ce_qu_un_texte_a_sous_lui() {
    let store = tableau();
    let mut r = Renderer::new();
    r.sync_spatial_index(&store);
    assert!(poses(&r).is_empty(), "éteint, rien ne se relève");
    r.theme.texte_nu = true;
    r.sync_spatial_index(&store);
    // « bord » recouvre « photo », posé avant lui.
    assert_eq!(poses(&r), ["bord", "dossier", "note", "photo", "texte"]);
}

/// **Une photo glissée dessous rend son papier, une photo retirée le reprend** : la liste suit le document, et sa révision ne bouge
/// que si elle change.
#[test]
fn texte_nu_676_la_liste_suit_le_document() {
    let mut store = tableau();
    let b = store.project.active_board_id.clone();
    let mut r = Renderer::new();
    r.theme.texte_nu = true;
    r.sync_spatial_index(&store);
    let avant = r.defilement.poses.revision();
    store.add_annotation(&b, texte("loin", 9000.0, 0.0));
    r.sync_spatial_index(&store);
    assert_eq!(r.defilement.poses.revision(), avant, "un texte de plus, nu");
    store.add_image(&b, BoardImage::new("q", 0.0, 0.0, 50.0, 50.0));
    r.sync_spatial_index(&store);
    assert!(r.defilement.est_pose("nu"));
    assert!(r.defilement.poses.revision() > avant);
}

/// **Un texte nu que la fenêtre allumée éclaire garde son papier** : le voisin tout proche, pas celui d'à côté ni celui qu'elle entoure.
/// Rien de choisi, ou l'essai éteint, et il est nu de nouveau.
#[test]
fn essais_726_un_texte_nu_dans_la_lumiere_garde_son_papier() {
    let mut store = Store::new("lumiere");
    let b = store.project.active_board_id.clone();
    for a in [
        texte("allume", 0.0, 0.0),
        texte("dessous", 0.0, 130.0),
        texte("loin", 0.0, 260.0),
    ] {
        store.add_annotation(&b, a);
    }
    let mut r = Renderer::new();
    r.theme.texte_nu = true;
    let mut habilles = |store: &Store, fenetre: bool| {
        r.defilement.poses.montrer_la_fenetre(fenetre);
        r.sync_spatial_index(store);
        let papier = |id: &&str| r.defilement.est_pose(id);
        let v: Vec<&str> = ["allume", "dessous", "loin"]
            .into_iter()
            .filter(papier)
            .collect();
        (v, r.defilement.poses.revision())
    };
    store.clear_selection();
    store.selected_annotation_ids.push("allume".into());
    let (eteint, avant) = habilles(&store, false);
    assert!(eteint.is_empty(), "{eteint:?}");
    let (allume, apres) = habilles(&store, true);
    assert_eq!(allume, ["dessous"]);
    assert!(apres > avant, "les tuiles se refont");
    assert_eq!(habilles(&store, true).1, apres, "et une seule fois");
    store.clear_selection();
    assert!(habilles(&store, true).0.is_empty());
}
