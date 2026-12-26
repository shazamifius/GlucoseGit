//! **Les lecteurs de la place vraie** (fiche 299 du 09/12) : un texte dont la place
//! vraie est loin (1 500, 1 500), dans une minimisée de 100 × 100 en (100, 100) — chaque lecteur
//! dit ce qu'il rend, et la liste est figée ici. Un lecteur nouveau qui lirait la place vraie sans
//! la conversion fait tomber la ligne qui le nomme.

use crate::app::GlucoseApp;
use glucose_core::geometry::Rect;
use glucose_core::types::{Annotation, MembraneMode};

const BOITE_M: (f64, f64, f64, f64) = (100.0, 100.0, 100.0, 100.0);

fn minimisee_et_deux_textes() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    // La carte d'accueil couvrirait la boîte qu'on regarde.
    app.store.remove_annotations(&b, &["welcome-card"]);
    let mut m = Annotation::membrane("m", BOITE_M.0, BOITE_M.1, BOITE_M.2, BOITE_M.3);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Minimized;
    }
    app.store.add_annotation(&b, m);
    for (id, x, y) in [("t", 400.0, 400.0), ("u", 700.0, 600.0)] {
        let mut t = Annotation::text(id, x, y, "loin");
        t.set_membrane_id(Some("m".into()));
        app.store.add_annotation(&b, t);
    }
    app.renderer
        .reduites
        .regler((&app.store, app.store.active_board()), None, None);
    app
}

fn dans_la_boite_de_m(r: Rect) -> bool {
    let m = Rect::new(BOITE_M.0, BOITE_M.1, BOITE_M.2, BOITE_M.3);
    r.left >= m.left - 1e-6
        && r.top >= m.top - 1e-6
        && r.right() <= m.right() + 1e-6
        && r.bottom() <= m.bottom() + 1e-6
}

#[test]
fn lecteurs_1_chacun_dit_ou_se_voit_un_noeud_reduit() {
    let mut app = minimisee_et_deux_textes();
    let vraie = app
        .store
        .active_board()
        .unwrap()
        .annotations
        .iter()
        .find(|a| a.id() == "t")
        .and_then(Annotation::rect)
        .expect("t a une boîte");
    assert!(vraie.left > 250.0, "la place vraie reste loin : {vraie:?}");

    // (1) La boîte dessinée, l'unique définition, et (2) Ctrl+F / l'écriture (`montree`).
    let carte = app.renderer.reduites.carte();
    let dessinee = crate::renderer::reduites::boite_dessinee(carte, "t", vraie);
    assert!(
        dans_la_boite_de_m(dessinee),
        "boite_dessinee : {dessinee:?}"
    );
    let montree = app.renderer.reduites.montree("t", vraie);
    assert!(dans_la_boite_de_m(montree), "montree : {montree:?}");
    assert_eq!(montree, dessinee, "montree = boite_dessinee");

    // (3) La sélection au rectangle prend là où il se voit : dans la boîte, oui ; à la place vraie, non.
    let board = app.store.active_board().unwrap();
    let pris = board.pris_par(dessinee, |_| true, carte, &Default::default(), |_, _| false);
    assert!(
        pris.annotations.iter().any(|i| i == "t"),
        "le lasso sur sa boîte dessinée la prend"
    );
    let loin = Rect::new(vraie.left, vraie.top, vraie.width, vraie.height);
    let pris = board.pris_par(loin, |_| true, carte, &Default::default(), |_, _| false);
    assert!(
        !pris.annotations.iter().any(|i| i == "t"),
        "le lasso sur sa place vraie ne la prend pas"
    );

    // (4) Le cadre du groupe : l'emprise des boîtes dessinées, jamais celle des places vraies.
    app.store.select_annotation("t".into(), false);
    app.store.select_annotation("u".into(), true);
    let (cadre, _) = crate::renderer::reduites::emprise_du_groupe_dessinee(&app.store, carte)
        .expect("deux nœuds choisis");
    assert!(dans_la_boite_de_m(cadre), "le cadre du groupe : {cadre:?}");

    // (5) Les bornes du contenu (cadrer tout) comptent la boîte de la minimisée (BORNES-3).
    let b = app.store.project.active_board_id.clone();
    let bornes = app.store.content_bounds(&b).expect("une membrane");
    assert!(
        bornes.right() < 400.0 && bornes.bottom() < 400.0,
        "bornes : {bornes:?}"
    );
}

/// **L'accroche d'une flèche** (fiche 299, décision) : le bout qu'on tire s'accroche
/// à un nœud réduit là où il est dessiné — jamais à sa place vraie, que l'œil ne voit pas.
#[test]
fn lecteurs_2_l_accroche_d_une_fleche_vise_le_reduit_la_ou_il_se_voit() {
    let mut app = minimisee_et_deux_textes();
    let vraie = (app.store.active_board().unwrap().annotations.iter())
        .find(|a| a.id() == "t")
        .and_then(Annotation::rect)
        .expect("t a une boîte");
    let dessinee = app.renderer.reduites.montree("t", vraie);
    let centre = (
        dessinee.left + dessinee.width / 2.0,
        dessinee.top + dessinee.height / 2.0,
    );
    let ici = app.snap_for_arrow(centre, &[]);
    assert_eq!(
        ici.node.as_deref(),
        Some("t"),
        "au centre où il se voit : {ici:?}"
    );
    // À sa place vraie, plus rien : le nœud n'y est pas dessiné.
    let la_bas = (
        vraie.left + vraie.width / 2.0,
        vraie.top + vraie.height / 2.0,
    );
    let ailleurs = app.snap_for_arrow(la_bas, &[]);
    assert_eq!(ailleurs.node, None, "à sa place vraie : {ailleurs:?}");
}

/// **Suivre le lien** (fiche 299) : le bout le plus loin se juge là où les nœuds se voient. Le texte
/// réduit « t » se voit tout près de `depuis` (sa boîte dessinée) mais sa place vraie en est loin : le
/// bout le plus loin est le texte libre « z », et le vol part vers lui — pas vers « t ».
#[test]
fn lecteurs_3_suivre_un_lien_juge_les_bouts_a_leur_place_dessinee() {
    let mut app = minimisee_et_deux_textes();
    let b = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&b, Annotation::text("z", 450.0, 150.0, "libre"));
    let mut fleche = Annotation::arrow("f", 0.0, 0.0, 1.0, 1.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut fleche
    {
        *source_id = Some("t".into());
        *target_id = Some("z".into());
    }
    app.store.add_annotation(&b, fleche);
    app.renderer
        .reduites
        .regler((&app.store, app.store.active_board()), None, None);
    let vraie = (app.store.active_board().unwrap().annotations.iter())
        .find(|a| a.id() == "t")
        .and_then(Annotation::rect)
        .expect("boîte");
    let vue = app.renderer.reduites.montree("t", vraie);
    let depuis = (vue.left + vue.width / 2.0, vue.top + vue.height / 2.0);
    assert!(app.suivre_le_lien("f", depuis));
    let cible = app.vol.cible().expect("un vol est parti");
    let (l, h) = app.taille_de_la_fenetre();
    let centre = (
        (f64::from(l) / 2.0 - cible.x) / cible.scale,
        (f64::from(h) / 2.0 - cible.y) / cible.scale,
    );
    // « z » est à (450, 150) ; « t » se voit dans (100..200) : le vol vise « z ».
    assert!(
        centre.0 > 300.0,
        "le vol vise le texte libre, pas le nœud réduit : {centre:?}"
    );
}

/// **Le dépôt dans un dossier** (fiche 299, « non » à prouver) : un dossier n'appartient à aucune
/// membrane (`carte_des_reductions`), donc jamais réduit — même posé sur la boîte d'une minimisée, il
/// se voit à sa place vraie, et la boîte du dépôt (`boite_du_depot`, qui lit cette place) est juste.
/// Si un dossier devenait réductible, cette ligne tombe et le dépôt doit passer par `montree`.
#[test]
fn lecteurs_4_un_dossier_n_est_jamais_reduit_donc_le_depot_se_lit_a_sa_place_vraie() {
    let mut app = minimisee_et_deux_textes();
    let b = app.store.project.active_board_id.clone();
    let mut d = glucose_core::types::CanvasFolder::new("d", "archive", "");
    (d.x, d.y) = (120.0, 120.0); // posé dans la boîte de la minimisée
    app.store.create_folder(&b, d);
    app.renderer
        .reduites
        .regler((&app.store, app.store.active_board()), None, None);
    assert!(
        app.renderer.reduites.de("d").is_none(),
        "un dossier n'est jamais réduit"
    );
}

/// **Cadrer la sélection** (la touche `F`, fiche 299) : un nœud choisi dans une minimisée se cadre
/// là où il se voit, dans la boîte de la minimisée — jamais à sa place vraie, où l'œil ne trouve
/// que du vide.
#[test]
fn lecteurs_5_cadrer_la_selection_vole_vers_le_reduit_la_ou_il_se_voit() {
    let mut app = minimisee_et_deux_textes();
    app.store.select_annotation("t".into(), false);
    let ecran = glucose_core::membrane_focus::ScreenSize {
        width: 1440.0,
        height: 900.0,
    };
    app.cadrer_sur_la_selection(ecran, 0.0);
    let cible = app.vol.cible().expect("un vol est parti");
    let centre = (
        (ecran.width / 2.0 - cible.x) / cible.scale,
        (ecran.height / 2.0 - cible.y) / cible.scale,
    );
    let dedans = (BOITE_M.0..=BOITE_M.0 + BOITE_M.2).contains(&centre.0)
        && (BOITE_M.1..=BOITE_M.1 + BOITE_M.3).contains(&centre.1);
    assert!(
        dedans,
        "F vise la boîte de la minimisée {BOITE_M:?}, pas la place vraie : centre {centre:?}"
    );
}

/// **En focus, une minimisée se montre comme si elle ne l'était pas** (sur
/// un retour d'usage : « en mode focus on s'apercevra de rien ») : son cadre dessiné est sa boîte vue de
/// l'intérieur, son contenu à l'échelle 1 tient dedans — rien ne déborde — et la caméra le cadre.
#[test]
fn lecteurs_6_en_focus_le_contenu_d_une_minimisee_tient_dans_son_cadre() {
    let mut app = minimisee_et_deux_textes();
    app.renderer.sync_spatial_index(&app.store);
    app.entrer_dans("m");
    assert_eq!(app.focus.membrane(), Some("m"), "le focus est pris");
    // Ce que `cadrer` fait à chaque image, avant les places vues : la carte suit le focus.
    app.renderer
        .reduites
        .regler((&app.store, app.store.active_board()), Some("m"), None);
    let cadre = app
        .renderer
        .vues_en_glissade(&app.store, None)
        .into_iter()
        .find_map(|(_, v)| match v {
            glucose_core::quadtree::Vu::Annotation(a) if a.id() == "m" => a.rect(),
            _ => None,
        })
        .expect("la minimisée du focus se dessine à son cadre");
    let board = app.store.active_board().unwrap();
    for id in ["t", "u"] {
        let vraie = board.annotation(id).and_then(Annotation::rect).unwrap();
        let vue = app.renderer.reduites.montree(id, vraie);
        assert_eq!(vue, vraie, "{id} : en focus, à l'échelle 1");
        assert!(
            vue.left >= cadre.left
                && vue.top >= cadre.top
                && vue.right() <= cadre.right()
                && vue.bottom() <= cadre.bottom(),
            "{id} {vue:?} déborde du cadre {cadre:?}"
        );
    }
    // Le cadre est la boîte gardée, la réduction défaite autour du même point fixe : réduit
    // autour de lui, son coin retombe sur celui de la boîte.
    let (px, py) = glucose_core::membrane_space::point_fixe(Rect::new(
        BOITE_M.0, BOITE_M.1, BOITE_M.2, BOITE_M.3,
    ));
    let k = BOITE_M.2 / cadre.width;
    let coin = (px + k * (cadre.left - px), py + k * (cadre.top - py));
    assert!(
        (coin.0 - BOITE_M.0).abs() < 1e-9 && (coin.1 - BOITE_M.1).abs() < 1e-9,
        "le point fixe de la boîte gardée : {coin:?}"
    );
    // La caméra cadre ce cadre : son centre est au centre de l'écran utile.
    let cible = app.vol.cible().expect("le focus a fait voler la vue");
    let (l, h) = app.taille_de_la_fenetre();
    let bandeau = f64::from(app.ui.header_height());
    let centre = (
        (f64::from(l) / 2.0 - cible.x) / cible.scale,
        (bandeau + (f64::from(h) - bandeau) / 2.0 - cible.y) / cible.scale,
    );
    let milieu = (
        cadre.left + cadre.width / 2.0,
        cadre.top + cadre.height / 2.0,
    );
    assert!(
        (centre.0 - milieu.0).abs() < 1.0 && (centre.1 - milieu.1).abs() < 1.0,
        "la caméra vise le cadre {milieu:?}, pas la boîte : {centre:?}"
    );
    // Son bord et ses poignées vivent à sa boîte, qu'on ne voit plus : rien ne s'y attrape (L4).
    app.store.select_annotation("m".into(), false);
    let coin = (BOITE_M.0 + BOITE_M.2, BOITE_M.1 + BOITE_M.3);
    assert!(
        !app.begin_resize_at(coin.0, coin.1),
        "le coin de la boîte gardée ne s'attrape pas en focus"
    );
}
