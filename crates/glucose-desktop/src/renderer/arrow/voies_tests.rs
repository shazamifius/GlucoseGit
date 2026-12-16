//! **🐞 140 — deux flèches forcées dans le même couloir** n'ont aucun trait commun, telles que
//! le rendu les lit (fiche 381).

use crate::app::GlucoseApp;
use glucose_core::types::Annotation;

type Point = (f64, f64);

fn carte(id: &str, (x, y): (f64, f64), (w, h): (f64, f64)) -> Annotation {
    let mut a = Annotation::text(id, x, y, "carte");
    if let Annotation::Text { width, height, .. } = &mut a {
        (*width, *height) = (Some(w), Some(h));
    }
    a
}

fn fleche(id: &str, de: &str, vers: &str) -> Annotation {
    let mut f = Annotation::arrow(id, 0.0, 0.0, 1.0, 1.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut f
    {
        (*source_id, *target_id) = (Some(de.into()), Some(vers.into()));
    }
    f
}

/// « s » à gauche, « t » et « u » à droite, « o » en travers : les deux flèches passent
/// au-dessus de « o », par ses deux mêmes coins.
fn application() -> GlucoseApp {
    application_avec(Vec::new())
}

/// La même scène, et ces nœuds de plus.
fn application_avec(de_plus: Vec<Annotation>) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    for a in [
        carte("s", (0.0, 0.0), (100.0, 60.0)),
        carte("t", (600.0, 0.0), (100.0, 60.0)),
        carte("u", (600.0, 60.0), (100.0, 60.0)),
        carte("o", (250.0, -20.0), (100.0, 260.0)),
        fleche("vers-t", "s", "t"),
        fleche("vers-u", "s", "u"),
    ]
    .into_iter()
    .chain(de_plus)
    {
        app.store.add_annotation(&board, a);
    }
    app.store.clear_selection();
    app.store.journal.clear();
    app.une_image_sans_fenetre((1200, 800));
    app
}

fn chemin(app: &GlucoseApp, id: &str) -> Vec<Point> {
    let board = app.store.active_board().expect("un tableau");
    let fleche = (board.annotations.iter())
        .find(|a| a.id() == id)
        .expect("la flèche");
    glucose_core::arrow::path_with(fleche, noeuds_du_rendu(app)).expect("un chemin")
}

/// Le tableau tel que le rendu le lit pour tracer une flèche.
fn noeuds_du_rendu(app: &GlucoseApp) -> super::NoeudsDuRendu<'_> {
    super::NoeudsDuRendu {
        vues: &[],
        board: app.store.active_board().expect("un tableau"),
        index: Some(&app.renderer.spatial_hash),
        typographie: &app.renderer.typography,
        math: &app.renderer.math,
        contournement: Some(app.renderer.contournement()),
    }
}

/// Deux segments portés par la même droite qui se chevauchent : un trait commun.
fn trait_commun(a: &[Point], b: &[Point]) -> bool {
    let croix = |u: Point, v: Point| u.0 * v.1 - u.1 * v.0;
    a.windows(2).any(|s| {
        let l = (s[1].0 - s[0].0).hypot(s[1].1 - s[0].1);
        let u = ((s[1].0 - s[0].0) / l, (s[1].1 - s[0].1) / l);
        let le_long = |p: Point| u.0 * p.0 + u.1 * p.1;
        let sur = |p: Point| croix(u, (p.0 - s[0].0, p.1 - s[0].1)).abs() < 0.5;
        b.windows(2).any(|t| {
            let (a0, a1) = (le_long(s[0]), le_long(s[1]));
            let (b0, b1) = (le_long(t[0]), le_long(t[1]));
            let commun = a0.max(a1).min(b0.max(b1)) - a0.min(a1).max(b0.min(b1));
            sur(t[0]) && sur(t[1]) && commun > 0.5
        })
    })
}

/// **Sa capture du 16/12** : deux flèches qui contournent le même bloc. Le rendu les montre
/// chacune sur sa voie — aucun trait commun —, toutes deux toujours au-dessus de « o », sans le
/// toucher, et le même tracé à chaque lecture.
#[test]
fn bug_140_deux_fleches_du_meme_couloir_se_montrent_chacune_sur_sa_voie() {
    let app = application();
    let (t, u) = (chemin(&app, "vers-t"), chemin(&app, "vers-u"));
    for c in [&t, &u] {
        assert!(c.len() >= 4, "elle contourne « o » : {c:?}");
        let sur_o: Vec<&Point> = (c.iter())
            .filter(|p| (200.0..400.0).contains(&p.0))
            .collect();
        let dessus = sur_o.len() == 2 && sur_o.iter().all(|p| p.1 < -20.0);
        assert!(dessus, "par-dessus « o », sans le toucher : {c:?}");
    }
    assert!(!trait_commun(&t, &u), "{t:?}\n{u:?}");
    assert_eq!((chemin(&app, "vers-t"), chemin(&app, "vers-u")), (t, u));
}

/// **Le bloc se déplace** : les deux chemins changent, leurs voies suivent — jamais l'écart
/// d'un chemin d'avant posé sur un chemin neuf.
#[test]
fn bug_140_un_chemin_qui_change_retrouve_sa_voie() {
    let mut app = application();
    let avant = chemin(&app, "vers-t");
    let board = app.store.project.active_board_id.clone();
    app.store.select_annotation("o".into(), false);
    app.store.move_selected(&board, 0.0, 30.0);
    app.store.clear_selection();
    app.une_image_sans_fenetre((1200, 800));
    let (t, u) = (chemin(&app, "vers-t"), chemin(&app, "vers-u"));
    assert_ne!(t, avant, "le chemin a changé");
    assert!(!trait_commun(&t, &u), "{t:?}\n{u:?}");
}

/// **🐞 146 — le contrôleur des agents juge ce que l'écran dessine** (fiche 382) : trois flèches
/// au-dessus de « o », chacune sur sa voie ; `glucose_verifier` n'y voit aucune superposition, et
/// chacun de ses tracés est celui du rendu.
#[test]
fn bug_146_le_controleur_juge_les_traces_de_l_ecran() {
    use glucose_core::store::agents::TOLERANCE_DES_TRACES;
    let app = application_avec(vec![
        carte("v", (600.0, 120.0), (100.0, 60.0)),
        fleche("vers-v", "s", "v"),
    ]);
    let board = app.store.project.active_board_id.clone();
    let juges = app.store.traces_juges(&board).expect("les tracés jugés");
    assert_eq!(juges.len(), 3);
    let tableau = app.store.active_board().expect("un tableau");
    for (id, juge) in &juges {
        let fleche = (tableau.annotations.iter()).find(|a| a.id() == id);
        let morceaux =
            fleche.and_then(|f| glucose_core::arrow::morceaux_with(f, noeuds_du_rendu(&app)));
        let dessine = glucose_core::arrow::trace::aplatir(
            &morceaux.expect("des morceaux"),
            TOLERANCE_DES_TRACES,
        );
        assert!(juge.len() >= 4, "{id} contourne « o » : {juge:?}");
        assert_eq!(*juge, dessine, "{id}");
    }
    let constat = app.store.verifier_le_tableau(&board).expect("le constat");
    assert!(constat.superpositions.is_empty(), "{constat:?}");
}

/// **Une flèche retirée ne garde pas sa voie** : les deux qui restent se montrent comme le
/// contrôleur les juge, sur deux voies et non sur trois. La flèche du bord : retirer celle du
/// milieu laisse les deux autres là où elles étaient.
#[test]
fn bug_146_une_fleche_retiree_rend_sa_voie() {
    use glucose_core::store::agents::TOLERANCE_DES_TRACES;
    let mut app = application_avec(vec![
        carte("v", (600.0, 120.0), (100.0, 60.0)),
        fleche("vers-v", "s", "v"),
    ]);
    let board = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&board, &["vers-t"]);
    app.une_image_sans_fenetre((1200, 800));
    let tableau = app.store.active_board().expect("un tableau");
    for (id, juge) in app.store.traces_juges(&board).expect("les tracés jugés") {
        let fleche = (tableau.annotations.iter()).find(|a| a.id() == id);
        let morceaux =
            fleche.and_then(|f| glucose_core::arrow::morceaux_with(f, noeuds_du_rendu(&app)));
        let dessine = glucose_core::arrow::trace::aplatir(
            &morceaux.expect("des morceaux"),
            TOLERANCE_DES_TRACES,
        );
        assert_eq!(juge, dessine, "{id}");
    }
}

/// Le repos : le rattrapage hors image jusqu'à ce que rien ne soit plus dû (le fond compris).
fn au_repos(app: &mut GlucoseApp) {
    for _ in 0..1000 {
        if app.renderer.rattraper_les_itineraires(&app.store).is_none() {
            return;
        }
    }
    panic!("le rattrapage ne finit pas");
}

/// Une image à cette caméra, puis le repos.
fn regarder(app: &mut GlucoseApp, vue: glucose_core::types::Viewport) {
    let board = app.store.project.active_board_id.clone();
    app.store.set_viewport(&board, vue);
    app.une_image_sans_fenetre((1200, 800));
    au_repos(app);
}

/// Un tableau neuf, ces nœuds posés.
fn tableau_de(noeuds: Vec<Annotation>) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    for a in noeuds {
        app.store.add_annotation(&board, a);
    }
    app.store.clear_selection();
    app.store.journal.clear();
    app
}

/// Le long couloir : trois flèches au-dessus de « o », dont « vers-v » arrive loin des deux autres.
fn long_couloir() -> Vec<Annotation> {
    vec![
        carte("s", (0.0, 0.0), (100.0, 60.0)),
        carte("t", (3000.0, 0.0), (100.0, 60.0)),
        carte("u", (3000.0, 60.0), (100.0, 60.0)),
        carte("v", (3000.0, 1500.0), (100.0, 60.0)),
        carte("o", (1000.0, -100.0), (100.0, 2100.0)),
        fleche("vers-t", "s", "t"),
        fleche("vers-u", "s", "u"),
        fleche("vers-v", "s", "v"),
    ]
}

/// De près sur l'arrivée de « vers-v » seule : ses voisines ne sont pas à l'écran.
const DE_PRES: glucose_core::types::Viewport = glucose_core::types::Viewport {
    x: -2950.0 * 4.0,
    y: -1400.0 * 4.0,
    scale: 4.0,
};

/// Tout le long couloir.
const DE_LOIN: glucose_core::types::Viewport = glucose_core::types::Viewport {
    x: 100.0,
    y: 300.0,
    scale: 0.3,
};

/// Le tracé de chaque flèche tel que l'écran le montrerait, sans rien chercher.
fn tous_les_traces(app: &GlucoseApp) -> Vec<(String, Vec<Point>)> {
    let board = app.store.active_board().expect("un tableau");
    (app.renderer.itineraires).sans_chercher(|| {
        (board.fleches())
            .filter_map(|f| {
                let p = glucose_core::arrow::path_with(f, noeuds_du_rendu(app))?;
                Some((f.id().to_string(), p))
            })
            .collect()
    })
}

/// Toutes les flèches de près sur « vers-v », puis de loin, puis de nouveau de près : les mêmes
/// tracés au bit près, qu'on ait vu ses voisines ou non.
fn le_meme_de_pres_et_de_loin(app: &mut GlucoseApp) {
    regarder(app, DE_PRES);
    let premiers = tous_les_traces(app);
    assert!(chemin(app, "vers-v").len() >= 4, "elle contourne « o »");
    regarder(app, DE_LOIN);
    assert_eq!(tous_les_traces(app), premiers, "de loin");
    regarder(app, DE_PRES);
    assert_eq!(tous_les_traces(app), premiers, "de près, de nouveau");
}

/// **🐞 149 — le même tableau, deux caméras** (fiche 384) : rien n'a bougé au tableau, le tracé
/// de « vers-v » est le même, qu'on ait vu ses voisines ou non.
#[test]
fn bug_149_le_meme_tableau_sous_deux_cameras() {
    let mut app = tableau_de(long_couloir());
    le_meme_de_pres_et_de_loin(&mut app);
}

/// **Le fond se paie par tranches** : la plus courte cherche une flèche, puis rend la main ; la
/// suivante reprend où elle s'était arrêtée, jusqu'au bout du tableau.
#[test]
fn bug_149_le_fond_se_paie_par_tranches() {
    let mut app = tableau_de(long_couloir());
    (app.renderer.itineraires).accorder_la_tranche(Some(std::time::Duration::ZERO));
    le_meme_de_pres_et_de_loin(&mut app);
}

/// **Une tranche reprend où la précédente s'est arrêtée** : la plus courte cherche une flèche et
/// rend la main plus loin dans la liste, jamais au début.
#[test]
fn bug_149_le_fond_reprend_ou_il_s_est_arrete() {
    let mut app = tableau_de(long_couloir());
    (app.renderer.itineraires).accorder_la_tranche(Some(std::time::Duration::ZERO));
    let board = app.store.project.active_board_id.clone();
    let loin = glucose_core::types::Viewport {
        x: 1.0e6,
        y: 1.0e6,
        scale: 1.0,
    };
    app.store.set_viewport(&board, loin);
    app.une_image_sans_fenetre((1200, 800));
    let mut curseurs = Vec::new();
    while let Some(k) = app.renderer.itineraires.fond_reprend_a() {
        curseurs.push(k);
        assert!(curseurs.len() < 10, "le fond ne finit pas : {curseurs:?}");
        app.renderer.rattraper_les_itineraires(&app.store);
    }
    // Une mémoire neuve doit tout, puis une flèche par tranche : les trois flèches, rangs 5 à 7.
    assert_eq!(curseurs, [0, 6, 7]);
}

/// **Un geste, une glissade** — sans version — rendent le fond dû s'ils touchent un itinéraire,
/// et seulement alors.
#[test]
fn bug_149_un_geste_qui_touche_un_itineraire_rend_le_fond_du() {
    let mut app = tableau_de(long_couloir());
    regarder(&mut app, DE_LOIN);
    let memoire = &app.renderer.itineraires;
    assert_eq!(memoire.fond_reprend_a(), None, "tout est payé");
    memoire.oublier_les_touches(&[(u32::MAX, None)]);
    assert_eq!(memoire.fond_reprend_a(), None, "rien n'est touché");
    let o = app
        .renderer
        .spatial_hash
        .rang_de("o")
        .expect("« o » indexé");
    memoire.oublier_les_touches(&[(o, None)]);
    assert_eq!(memoire.fond_reprend_a(), Some(0), "« o » barre le couloir");
}

/// **Un itinéraire par tour du réveil** (le doute du chef, 17 h 09) : même avec une tranche
/// immense, le fond rend la main après un itinéraire — un geste n'attend jamais une tranche.
#[test]
fn bug_149_le_fond_rend_la_main_a_chaque_itineraire() {
    let mut app = tableau_de(long_couloir());
    (app.renderer.itineraires).accorder_la_tranche(Some(std::time::Duration::from_secs(3600)));
    let board = app.store.project.active_board_id.clone();
    let loin = glucose_core::types::Viewport {
        x: 1.0e6,
        y: 1.0e6,
        scale: 1.0,
    };
    app.store.set_viewport(&board, loin);
    app.une_image_sans_fenetre((1200, 800));
    app.renderer.rattraper_les_itineraires(&app.store);
    assert_eq!(
        app.renderer.itineraires.fond_reprend_a(),
        Some(6),
        "« vers-t » seule"
    );
}

/// **Une voie ne bouge qu'une fois** (la condition 1 du chef) : de près sur « vers-v », ses deux
/// voisines connues une à une par le fond ; son tracé à l'écran change une fois, quand le fond est
/// payé — pas à chaque voisine découverte.
#[test]
fn bug_149_une_voie_ne_bouge_qu_une_fois() {
    let mut app = tableau_de(long_couloir());
    (app.renderer.itineraires).accorder_la_tranche(Some(std::time::Duration::ZERO));
    let board = app.store.project.active_board_id.clone();
    app.store.set_viewport(&board, DE_PRES);
    app.une_image_sans_fenetre((1200, 800));
    let vers_v = |app: &GlucoseApp| {
        let tous = tous_les_traces(app);
        (tous.into_iter())
            .find(|(id, _)| id == "vers-v")
            .map(|(_, p)| p)
    };
    let mut vus = vec![vers_v(&app)];
    let avant = app.renderer.itineraires.repartitions();
    for tour in 0.. {
        assert!(tour < 100, "le fond ne finit pas");
        if app.renderer.rattraper_les_itineraires(&app.store).is_none() {
            break;
        }
        let p = vers_v(&app);
        if vus.last() != Some(&p) {
            vus.push(p);
        }
    }
    assert!(
        vus.len() <= 2,
        "{} tracés successifs de « vers-v »",
        vus.len()
    );
    let fois = app.renderer.itineraires.repartitions() - avant;
    assert_eq!(fois, 1, "les voies réparties une fois, le fond payé");
}

/// **Deux flèches d'un même nom** (un vieux document) : la mémoire n'en connaît qu'une, le compte
/// ne s'égale jamais ; la passe qui atteint la fin solde le fond, le repos vient.
#[test]
fn bug_149_deux_fleches_d_un_meme_nom_n_empechent_pas_le_repos() {
    let mut noeuds = long_couloir();
    noeuds.push(fleche("vers-t", "s", "u"));
    let mut app = tableau_de(noeuds);
    regarder(&mut app, DE_PRES);
    assert_eq!(app.renderer.itineraires.fond_reprend_a(), None);
}

/// **Une version de plus** : tout connu, une flèche entre dans le couloir, hors de l'écran.
#[test]
fn bug_149_une_fleche_posee_hors_ecran_est_connue() {
    let mut app = tableau_de(long_couloir());
    regarder(&mut app, DE_LOIN);
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, carte("w", (3000.0, 120.0), (100.0, 60.0)));
    app.store.add_annotation(&board, fleche("vers-w", "s", "w"));
    le_meme_de_pres_et_de_loin(&mut app);
}

/// **Un autre tableau**, de mêmes longueurs : tout ce qu'il porte est à connaître.
#[test]
fn bug_149_un_autre_tableau_est_connu() {
    let mut app = tableau_de(long_couloir());
    let autre = app.store.add_board("autre");
    for a in long_couloir() {
        app.store.add_annotation(&autre, a);
    }
    regarder(&mut app, DE_LOIN);
    app.store.set_active_board_id(autre);
    le_meme_de_pres_et_de_loin(&mut app);
}

/// **🐞 149 — un geste ne fait bouger que son couloir** : « t » s'en va, « vers-t » quitte le
/// couloir de « o » ; ses voisines du même couloir peuvent changer de voie, mais les deux flèches
/// d'un autre couloir, au-dessus de « p », ne bougent pas d'un bit.
#[test]
fn bug_149_un_geste_ne_fait_bouger_que_son_couloir() {
    use glucose_core::types::Viewport;
    let mut app = tableau_de(vec![
        carte("s", (0.0, 0.0), (100.0, 60.0)),
        carte("t", (600.0, 0.0), (100.0, 60.0)),
        carte("u", (600.0, 60.0), (100.0, 60.0)),
        carte("v", (600.0, 120.0), (100.0, 60.0)),
        carte("o", (250.0, -20.0), (100.0, 260.0)),
        fleche("vers-t", "s", "t"),
        fleche("vers-u", "s", "u"),
        fleche("vers-v", "s", "v"),
        carte("s2", (0.0, 1000.0), (100.0, 60.0)),
        carte("t2", (600.0, 1000.0), (100.0, 60.0)),
        carte("u2", (600.0, 1060.0), (100.0, 60.0)),
        carte("p", (250.0, 980.0), (100.0, 260.0)),
        fleche("w1", "s2", "t2"),
        fleche("w2", "s2", "u2"),
    ]);
    let tout = Viewport {
        x: 300.0,
        y: 300.0,
        scale: 0.5,
    };
    regarder(&mut app, tout);
    let ailleurs = (chemin(&app, "w1"), chemin(&app, "w2"));
    let avant = chemin(&app, "vers-t");
    assert!(
        ailleurs.0.len() >= 4 && avant.len() >= 4,
        "elles contournent"
    );
    let board = app.store.project.active_board_id.clone();
    app.store.select_annotation("t".into(), false);
    app.store.move_selected(&board, 0.0, -400.0);
    app.store.clear_selection();
    regarder(&mut app, tout);
    assert_ne!(
        chemin(&app, "vers-t"),
        avant,
        "« vers-t » a quitté le couloir"
    );
    assert_eq!((chemin(&app, "w1"), chemin(&app, "w2")), ailleurs);
}
