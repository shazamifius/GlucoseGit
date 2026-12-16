//! **🐞 138 — chaque cadre ne mesure que ce qu'il porte** (fiche 373). L'arbitre du clic lit la
//! souris dans le monde, puis dans le contenu de chaque minimisée ; il mesurait chaque nœud proche
//! dans chacun de ces cadres, et ne jetait qu'après ce qu'un autre portait. Mesurer une flèche,
//! c'est chercher son tracé : cherché dans un cadre qui n'est pas le sien, il remplaçait dans la
//! mémoire des itinéraires celui que le dessin venait de trouver, et l'image suivante montrait
//! l'autre — tout droit à travers le texte, puis le détour, au gré de la souris (sa bêta 12).
//! Le réveil qui paie les tracés dus les cherchait tous dans le monde : la même faute.

use crate::app::GlucoseApp;
use glucose_core::types::{Annotation, MembraneMode};

/// Une carte de texte de taille connue, dans la membrane `dans`.
fn carte(id: &str, (x, y, w, h): (f64, f64, f64, f64), dans: Option<&str>) -> Annotation {
    let mut a = Annotation::text(id, x, y, "carte");
    if let Annotation::Text { width, height, .. } = &mut a {
        (*width, *height) = (Some(w), Some(h));
    }
    a.set_membrane_id(dans.map(Into::into));
    a
}

/// La flèche `id` de `s` à `t`, dans la membrane `dans`.
fn fleche(id: &str, (s, t): (&str, &str), dans: Option<&str>) -> Annotation {
    let mut f = Annotation::arrow(id, 0.0, 0.0, 1.0, 1.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut f
    {
        (*source_id, *target_id) = (Some(s.into()), Some(t.into()));
    }
    f.set_membrane_id(dans.map(Into::into));
    f
}

/// Des flèches qui contournent un texte : « monde » et « monde-bis », dans le monde, de y = 30 ;
/// « dedans » et « dedans-bis », dans la minimisée « m » (100 × 100 en (100, 100)), de y = 1 030 à
/// leur place vraie.
fn deux_cadres() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    if let Some(board) = app.store.active_board_mut() {
        board.annotations.clear();
    }
    let mut m = Annotation::membrane("m", 100.0, 100.0, 100.0, 100.0);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Minimized;
    }
    app.store.add_annotation(&b, m);
    for (suffixe, (dx, dy), dans) in [("", (0.0, 0.0), None), ("2", (1000.0, 1000.0), Some("m"))] {
        for (id, (x, y, w, h)) in [
            ("s", (0.0, 0.0, 100.0, 60.0)),
            ("t", (600.0, 0.0, 100.0, 60.0)),
            ("o", (250.0, -40.0, 100.0, 140.0)),
        ] {
            let boite = (x + dx, y + dy, w, h);
            app.store
                .add_annotation(&b, carte(&format!("{id}{suffixe}"), boite, dans));
        }
        let id = if dans.is_some() { "dedans" } else { "monde" };
        let bouts = (&*format!("s{suffixe}"), &*format!("t{suffixe}"));
        app.store.add_annotation(&b, fleche(id, bouts, dans));
        app.store
            .add_annotation(&b, fleche(&format!("{id}-bis"), bouts, dans));
    }
    app.store.clear_selection();
    app.une_image_sans_fenetre((1200, 800));
    app
}

/// Le tracé de la flèche `id` tel que l'image suivante le montrera : sa mémoire, sans chercher.
fn montre(app: &GlucoseApp, id: &str) -> Vec<(f64, f64)> {
    let board = app.store.active_board().expect("un tableau");
    let f = (board.annotations.iter())
        .find(|a| a.id() == id)
        .expect("la flèche");
    let noeuds = app.renderer.noeuds_du_rendu(board);
    (app.renderer.itineraires)
        .sans_chercher(|| glucose_core::arrow::path_with(f, noeuds).expect("un tracé"))
}

/// La souris au point du monde où la minimisée montre `p` de son contenu.
fn ou_la_minimisee_montre(app: &GlucoseApp, p: (f64, f64)) -> (f64, f64) {
    let carte = app.renderer.reduites.carte().expect("une minimisée");
    carte.reductions[0].vers_le_monde(p)
}

/// **La souris lue dans le contenu de la minimisée ne cherche pas le tracé d'une flèche du
/// monde** : sous elle, le contenu montre la ligne de « monde » — rien ne s'y cherche (chercher
/// à chaque mouvement, dans chaque minimisée, un tracé qu'on jette coûtait jusqu'à deux
/// millisecondes chacun), et son détour reste celui du dessin.
#[test]
fn mesure_138_le_cadre_d_une_minimisee_ne_change_pas_une_fleche_du_monde() {
    let mut app = deux_cadres();
    let avant = montre(&app, "monde");
    assert!(avant.len() > 2, "elle contourne « o » : {avant:?}");
    let (wx, wy) = ou_la_minimisee_montre(&app, (420.0, 30.0));
    let recherches = app.renderer.itineraires.recherches();
    let _ = app.pick_candidates_at(wx, wy);
    assert_eq!(
        app.renderer.itineraires.recherches(),
        recherches,
        "rien de cherché"
    );
    assert_eq!(montre(&app, "monde"), avant, "le tracé du dessin est resté");
    app.une_image_sans_fenetre((1200, 800));
    assert_eq!(montre(&app, "monde"), avant);
}

/// **La souris lue dans le monde ne cherche pas le tracé d'une flèche qu'une minimisée porte** :
/// à sa place vraie, sous la souris, la ligne de « dedans » ; son détour reste celui du dessin.
#[test]
fn mesure_138_le_monde_ne_change_pas_une_fleche_d_une_minimisee() {
    let mut app = deux_cadres();
    let avant = montre(&app, "dedans");
    assert!(avant.len() > 2, "elle contourne « o2 » : {avant:?}");
    let recherches = app.renderer.itineraires.recherches();
    let _ = app.pick_candidates_at(1420.0, 1030.0);
    assert_eq!(
        app.renderer.itineraires.recherches(),
        recherches,
        "rien de cherché"
    );
    assert_eq!(
        montre(&app, "dedans"),
        avant,
        "le tracé du dessin est resté"
    );
    app.une_image_sans_fenetre((1200, 800));
    assert_eq!(montre(&app, "dedans"), avant);
}

/// **Le réveil paie chaque tracé dû dans le cadre qui le porte** : ceux d'une minimisée, dans son
/// contenu. Cherchés dans le monde, l'image suivante les retrouvait faux, ne pouvait en refaire
/// qu'un, et redevait les autres — sans fin.
#[test]
fn mesure_138_le_reveil_paie_dans_le_cadre_de_la_fleche() {
    let mut app = deux_cadres();
    let ids = ["monde", "monde-bis", "dedans", "dedans-bis"];
    let avant: Vec<_> = ids.iter().map(|id| montre(&app, id)).collect();
    (app.renderer.itineraires).accorder_la_tranche(Some(std::time::Duration::ZERO));
    let b = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&b, carte("loin", (5_000.0, 5_000.0, 100.0, 60.0), None));
    app.une_image_sans_fenetre((1200, 800));
    let mut appels = 0;
    while app.attente_des_itineraires() == Some(false) {
        appels += 1;
        assert!(appels <= ids.len(), "la cascade finit");
    }
    app.une_image_sans_fenetre((1200, 800));
    assert!(!app.renderer.itineraires.en_retard(), "plus rien n'est dû");
    let apres: Vec<_> = ids.iter().map(|id| montre(&app, id)).collect();
    assert_eq!(apres, avant, "chaque tracé, celui de son cadre");
}

/// **ITINERAIRE-3 — un itinéraire vaut pour son cadre** : la même flèche lue dans une minimisée
/// ne remplace pas son tracé du monde ; à court de temps, chaque cadre montre le sien.
#[test]
fn mesure_138_chaque_cadre_garde_son_itineraire() {
    use glucose_core::arrow::{Bout, Itineraire};
    let app = deux_cadres();
    let it = &app.renderer.itineraires;
    let bout = |x, y| Bout {
        point: (x, y),
        boite: None,
    };
    let cle = |y| Itineraire {
        fleche: "z",
        depart: bout(0.0, y),
        arrivee: bout(500.0, y),
        courbe: false,
        coudes: &[],
    };
    let (monde, dedans) = (vec![(100.0, 50.0)], vec![(400.0, 900.0)]);
    assert_eq!(it.retenu(None, &cle(0.0), &mut || monde.clone()), monde);
    assert_eq!(
        it.retenu(Some(0), &cle(800.0), &mut || dedans.clone()),
        dedans
    );
    let rien = &mut || panic!("retenu : rien ne se cherche");
    assert_eq!(
        it.retenu(None, &cle(0.0), rien),
        monde,
        "le monde a gardé le sien"
    );
    assert_eq!(it.retenu(Some(0), &cle(800.0), rien), dedans);
    it.perimer();
    it.accorder_la_tranche(Some(std::time::Duration::ZERO));
    it.ouvrir_la_tranche();
    assert_eq!(
        it.retenu(Some(0), &cle(800.0), &mut || dedans.clone()),
        dedans
    );
    let monde_d_avant = it.retenu(None, &cle(0.0), rien);
    assert_eq!(
        monde_d_avant, monde,
        "à court de temps, le chemin d'avant de son cadre"
    );
}
