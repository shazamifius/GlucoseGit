//! **Le texte serré défile**, côté gestes (🐞 192 A, fiche 438) : la frappe entre quatre murs, la
//! molette, l'étiquette touchée.

use crate::app::GlucoseApp;
use crate::dock::molette::cran;
use crate::interactions::resize::tests::text_card;
use crate::interactions::text_edit::keys::Command;
use crate::renderer::card::defile::Fenetre;
use crate::renderer::card::signe::{etiquettes, Cote};
use glucose_core::geometry::Rect;
use glucose_core::store::zones::ECART;
use glucose_core::types::{Annotation, BoardImage};

fn boite(app: &GlucoseApp, id: &str) -> Rect {
    (app.store.active_board())
        .and_then(|b| b.annotations.iter().find(|a| a.id() == id))
        .and_then(Annotation::rect)
        .expect("une boîte")
}

fn poser_le_mur(app: &mut GlucoseApp, id: &str, (x, y, l, h): (f64, f64, f64, f64)) -> Rect {
    let board = app.store.project.active_board_id.clone();
    let mut p = BoardImage::new(id, x + l / 2.0, y + h / 2.0, l, h);
    p.locked = true;
    app.store.add_image(&board, p);
    Rect::new(x, y, l, h)
}

fn se_recouvrent(a: Rect, b: Rect) -> bool {
    a.left < b.right() && b.left < a.right() && a.top < b.bottom() && b.top < a.bottom()
}

/// La fenêtre que le texte `t` montre, telle que le dessin la pose.
fn fenetre(app: &GlucoseApp) -> Fenetre {
    let ann = (app
        .store
        .project
        .annotation(&app.store.project.active_board_id, "t"))
    .expect("le texte");
    (app.renderer
        .mise_en_place(ann, app.editing_session.as_ref()))
    .expect("un texte")
    .fenetre
}

/// La boîte que le texte `t` montre (ce que lisent sa lueur, ses flèches).
fn montree(app: &GlucoseApp) -> Rect {
    let r = &app.renderer;
    let ann = (app
        .store
        .project
        .annotation(&app.store.project.active_board_id, "t"))
    .expect("le texte");
    crate::renderer::card::boite_montree(
        (&r.typography, &r.math, &r.mises_en_page),
        ann,
        app.editing_session.as_ref(),
        r.defilement.murs(),
    )
    .expect("un texte")
}

/// **Un texte pris entre quatre murs, et trente paragraphes tapés** : à chaque frappe, ni sa
/// boîte ni ce qu'il montre ne recouvre un mur ; la ligne qu'on tape reste dans sa fenêtre.
fn tape_entre_quatre_murs() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    app.store
        .add_annotation(&board, text_card("t", 30.0, 42.0, 240.0, "une ligne"));
    app.fit_text_card_height("t");
    let d = boite(&app, "t");
    let murs = [
        poser_le_mur(&mut app, "haut", (0.0, d.top - 140.0, 400.0, 100.0)),
        poser_le_mur(&mut app, "bas", (0.0, d.bottom() + 60.0, 400.0, 100.0)),
        poser_le_mur(&mut app, "gauche", (d.left - 130.0, -200.0, 100.0, 600.0)),
        poser_le_mur(&mut app, "droite", (d.right() + 30.0, -200.0, 100.0, 600.0)),
    ];
    app.renderer.sync_spatial_index(&app.store);
    app.start_text_edit("t".into(), "une ligne".into());
    for i in 2..=30 {
        app.apply_text_command(Command::Insert(format!("\n\nligne {i}")), false);
        let (t, m) = (boite(&app, "t"), montree(&app));
        for mur in murs {
            assert!(!se_recouvrent(t, mur), "frappe {i} : {t:?} sur {mur:?}");
            assert!(
                !se_recouvrent(m, mur),
                "frappe {i} : montrée {m:?} sur {mur:?}"
            );
        }
        let f = fenetre(&app);
        assert!(
            f.montre(f.lignes - 1),
            "frappe {i} : la ligne tapée est cachée, {f:?}"
        );
    }
    assert!(fenetre(&app).coupee(), "le cas n'est pas exercé");
    assert!(montree(&app).bottom() <= murs[1].top - ECART + 0.01);
    app
}

#[test]
fn bug_192_le_texte_tape_entre_quatre_murs_defile_sans_rien_recouvrir() {
    let app = tape_entre_quatre_murs();
    assert!(
        fenetre(&app).premiere > 0,
        "il a défilé pour montrer la ligne tapée"
    );
}

/// **La molette fait défiler le texte serré seulement s'il est choisi** : sous le pointeur mais
/// pas sélectionné, elle passe au canevas ; sélectionné, un cran le remonte de trois lignes.
#[test]
fn bug_192_la_molette_fait_defiler_seulement_le_texte_choisi() {
    let mut app = tape_entre_quatre_murs();
    app.commit_editing();
    app.store.selected_annotation_ids.clear();
    app.ui.noeud_survole = Some("t".into());
    let avant = fenetre(&app);
    assert!(avant.coupee() && avant.premiere >= 3, "{avant:?}");
    assert!(!app.molette_sur_un_texte_serre(cran(1.0)), "pas choisi");
    assert_eq!(fenetre(&app), avant);
    app.store.selected_annotation_ids.push("t".into());
    assert!(app.molette_sur_un_texte_serre(cran(1.0)), "choisi");
    assert_eq!(fenetre(&app).premiere, avant.premiere - 3);
    app.ui.noeud_survole = None;
    assert!(
        !app.molette_sur_un_texte_serre(cran(1.0)),
        "pas sous le pointeur"
    );
}

/// **L'étiquette touchée défile d'une page dans son sens** — au doigt comme à la souris ; le
/// texte, ailleurs, ne la prend pas.
#[test]
fn bug_192_l_etiquette_touchee_defile_d_une_page() {
    let mut app = tape_entre_quatre_murs();
    app.commit_editing();
    let ann = (app
        .store
        .project
        .annotation(&app.store.project.active_board_id, "t"))
    .expect("le texte")
    .clone();
    let t = boite(&app, "t");
    let centre = |cote: Cote, app: &GlucoseApp| {
        let layout = app.renderer.mise_en_place(&ann, None).expect("un texte");
        let (_, _, (x, y, l, h)) = (etiquettes(&layout).into_iter())
            .find(|(c, _, _)| *c == cote)
            .expect("l'étiquette de ce côté");
        (
            t.left + f64::from(x + l / 2.0),
            t.top + f64::from(y + h / 2.0),
        )
    };
    let avant = fenetre(&app);
    assert!(app.toucher_l_etiquette("t", centre(Cote::Haut, &app)));
    let apres = fenetre(&app);
    assert_eq!(
        apres.premiere,
        avant.premiere.saturating_sub(avant.visibles)
    );
    assert!(app.toucher_l_etiquette("t", centre(Cote::Bas, &app)));
    assert_eq!(fenetre(&app).premiere, apres.premiere + apres.visibles);
    let dedans = (t.left + 40.0, t.top + 30.0);
    assert!(
        !app.toucher_l_etiquette("t", dedans),
        "le texte n'est pas une étiquette"
    );
}

/// **Le clic vise la ligne que le texte montre** : dans un texte défilé, la première ligne de sa
/// fenêtre est sous le haut de sa boîte, et c'est elle que le clic prend.
#[test]
fn bug_192_le_clic_vise_la_ligne_montree() {
    let app = tape_entre_quatre_murs();
    let f = fenetre(&app);
    let t = boite(&app, "t");
    let ann = (app
        .store
        .project
        .annotation(&app.store.project.active_board_id, "t"))
    .expect("le texte");
    let layout = (app
        .renderer
        .mise_en_place(ann, app.editing_session.as_ref()))
    .expect("un texte");
    let haut = f64::from(layout.pad_y + layout.line_height / 2.0);
    let ecran = app
        .store
        .viewport()
        .vers_l_ecran((t.left + 30.0, t.top + haut));
    let octet = app.offset_under(ecran).expect("dans le texte");
    let (mise_en_page, _) = app.editing_layout().expect("en saisie");
    let rang = crate::renderer::richtext::hit::line_of_offset(&mise_en_page, octet);
    assert_eq!(rang, f.premiere, "{f:?}");
}

/// **Un texte long dans une boîte basse** (🐞 201, fiche 440) : un document de Tauri, une IA, une
/// machine aux polices plus larges. Il se dessine plus haut que sa boîte enregistrée.
fn long_dans_une_boite_basse() -> (GlucoseApp, Rect) {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    let corps: Vec<String> = (1..=20).map(|i| format!("ligne {i}")).collect();
    // Sa boîte enregistrée dans une case de l'index (y < 0), ce qu'il montre dans la suivante :
    // l'index ne le rend pas au point du clic. La vue le montre (son haut à 150 px de l'écran).
    app.store.add_annotation(
        &board,
        text_card("t", 30.0, -150.0, 240.0, &corps.join("\n\n")),
    );
    if let Some(b) = app.store.active_board_mut() {
        (b.viewport.x, b.viewport.y, b.viewport.scale) = (0.0, 300.0, 1.0);
    }
    app.renderer.sync_spatial_index(&app.store);
    let t = boite(&app, "t");
    assert!(t.bottom() < 0.0, "le cas n'est pas exercé");
    assert!(
        montree(&app).bottom() > t.bottom() + 200.0,
        "le cas n'est pas exercé"
    );
    (app, t)
}

/// Un clic de la main, au point `(wx, wy)` du monde, par le chemin de la souris.
fn cliquer_au_monde(app: &mut GlucoseApp, (wx, wy): (f64, f64)) {
    app.mouse_pos = app.store.viewport().vers_l_ecran((wx, wy));
    app.handle_mouse_down(winit::event::MouseButton::Left, 1440.0, 900.0);
    app.handle_mouse_up(winit::event::MouseButton::Left);
}

#[test]
fn bug_201_le_clic_sous_la_boite_enregistree_prend_le_texte_montre() {
    let (mut app, t) = long_dans_une_boite_basse();
    let point = (t.left + 40.0, t.bottom() + 150.0);
    let pris = app.pick_candidate_at(point.0, point.1).map(|c| c.id);
    assert_eq!(pris.as_deref(), Some("t"), "le texte se voit à ce point");
    cliquer_au_monde(&mut app, point);
    assert!(app.store.selected_annotation_ids.iter().any(|id| id == "t"));
}

#[test]
fn bug_201_un_mur_pose_apres_coup_l_etiquette_du_bas_defile() {
    let (mut app, t) = long_dans_une_boite_basse();
    poser_le_mur(&mut app, "bas", (0.0, t.bottom() + 200.0, 400.0, 100.0));
    app.renderer.sync_spatial_index(&app.store);
    let ann = (app
        .store
        .project
        .annotation(&app.store.project.active_board_id, "t"))
    .expect("le texte")
    .clone();
    let layout = app.renderer.mise_en_place(&ann, None).expect("un texte");
    let (_, _, (x, y, l, h)) = (etiquettes(&layout).into_iter())
        .find(|(c, _, _)| *c == Cote::Bas)
        .expect("l'étiquette du bas");
    let point = (
        t.left + f64::from(x + l / 2.0),
        t.top + f64::from(y + h / 2.0),
    );
    assert!(
        point.1 > t.bottom(),
        "l'étiquette est hors de la boîte enregistrée"
    );
    let avant = fenetre(&app);
    cliquer_au_monde(&mut app, point);
    assert_eq!(fenetre(&app).premiere, avant.premiere + avant.visibles);
}

#[test]
fn bug_201_les_poignees_se_touchent_au_bord_montre() {
    let (mut app, _) = long_dans_une_boite_basse();
    app.store.select_annotation("t".into(), false);
    let m = montree(&app);
    let pris = app
        .pick_candidate_at(m.right(), m.bottom())
        .expect("un candidat");
    assert_eq!(pris.id, "t");
    assert!(
        pris.kind.est_une_prise(),
        "la poignée du coin montré : {pris:?}"
    );
}

#[test]
fn bug_201_le_cadre_prend_le_texte_la_ou_il_se_montre() {
    let (mut app, t) = long_dans_une_boite_basse();
    let vp = app.store.viewport();
    let (x1, y1) = vp.vers_l_ecran((t.left - 20.0, t.bottom() + 100.0));
    let (x2, y2) = vp.vers_l_ecran((t.left + 60.0, t.bottom() + 180.0));
    app.selection_box = Some((x1, y1, x2, y2));
    app.finish_selection_box();
    assert!(app.store.selected_annotation_ids.iter().any(|id| id == "t"));
}

/// Ce que le rendu dit des nœuds au dessin et au clic des flèches.
fn noeuds(app: &GlucoseApp) -> crate::renderer::arrow::NoeudsDuRendu<'_> {
    crate::renderer::arrow::NoeudsDuRendu {
        board: app.store.active_board().expect("un tableau"),
        index: Some(&app.renderer.spatial_hash),
        typographie: &app.renderer.typography,
        math: &app.renderer.math,
        contournement: Some(app.renderer.contournement()),
        vues: &[],
    }
}

/// Une flèche venue d'en dessous vise le texte : elle s'arrête au bas qu'on voit, sans en faire le tour.
#[test]
fn bug_201_la_fleche_s_arrete_au_bord_montre() {
    let (mut app, t) = long_dans_une_boite_basse();
    let board = app.store.project.active_board_id.clone();
    let x = t.left + 60.0;
    let mut f = Annotation::arrow("f", x, t.bottom() + 1500.0, x, t.top);
    if let Annotation::Arrow { target_id, .. } = &mut f {
        *target_id = Some("t".into());
    }
    app.store.add_annotation(&board, f.clone());
    app.renderer.sync_spatial_index(&app.store);
    let chemin = glucose_core::arrow::path_with(&f, noeuds(&app)).expect("un chemin");
    let (bout, bas) = (chemin[chemin.len() - 1], montree(&app).bottom());
    assert!((bout.1 - bas).abs() < 20.0, "bout {bout:?}, bas {bas}");
    assert_eq!(
        chemin.len(),
        2,
        "sa cible n'est pas un obstacle : {chemin:?}"
    );
}

/// Un passage qui a défilé hors de la boîte se vise au bord par lequel il est sorti ; défilé, là où il est.
#[test]
fn bug_201_la_fleche_suit_le_passage_qui_defile() {
    use glucose_core::arrow::Noeuds;
    let (mut app, t) = long_dans_une_boite_basse();
    poser_le_mur(&mut app, "bas", (0.0, t.bottom() + 200.0, 400.0, 100.0));
    app.renderer.sync_spatial_index(&app.store);
    let ann = (app.store.active_board())
        .and_then(|b| b.annotation("t").cloned())
        .expect("le texte");
    let texte = ann.own_text().expect("ses mots").to_string();
    let debut = texte.find("ligne 20").expect("la dernière ligne");
    let ancre = glucose_core::text_anchors::create_anchor(&texte, debut, debut + 8);
    let ancres = [ancre.expect("une ancre")];
    let vise = |app: &GlucoseApp| {
        (noeuds(app).hauteur_du_passage("t", &ancres)).expect("la hauteur du passage")
    };
    let layout = app.renderer.mise_en_place(&ann, None).expect("un texte");
    let (haut, ligne) = (f64::from(layout.pad_y), f64::from(layout.line_height));
    let f = fenetre(&app);
    assert!(f.coupee(), "le cas n'est pas exercé");
    let bas = haut + f.visibles as f64 * ligne;
    assert!((vise(&app) - bas).abs() < 0.1, "{} et {bas}", vise(&app));
    (app.renderer.defilement).montrer("t", f, f.defilee(f.lignes as isize));
    assert!((vise(&app) - (bas - ligne / 2.0)).abs() < 0.1);
}

/// Une flèche qui passe sous la boîte enregistrée d'un texte, à travers ce qu'il montre, en fait le tour.
#[test]
fn bug_201_la_fleche_contourne_ce_qu_un_texte_montre() {
    let (mut app, t) = long_dans_une_boite_basse();
    let board = app.store.project.active_board_id.clone();
    let bas = t.bottom() + 200.0;
    let f = Annotation::arrow("f", t.left - 300.0, t.top - 20.0, t.right() + 300.0, bas);
    app.store.add_annotation(&board, f.clone());
    app.renderer.sync_spatial_index(&app.store);
    let chemin = glucose_core::arrow::path_with(&f, noeuds(&app)).expect("un chemin");
    assert!(chemin.len() > 2, "elle va droit à travers : {chemin:?}");
    let zone = Rect::new(t.left, t.top, t.width, t.height);
    let mut obstacles = Vec::new();
    glucose_core::arrow::Noeuds::obstacles(&noeuds(&app), zone, &mut obstacles);
    assert_eq!(obstacles, [montree(&app)], "l'obstacle est ce qu'on voit");
}

/// La hauteur retenue s'oublie avec le document : un texte raccourci se montre plus court.
#[test]
fn bug_201_la_hauteur_retenue_suit_le_document() {
    use glucose_core::arrow::Noeuds;
    let (mut app, t) = long_dans_une_boite_basse();
    let lue = |app: &GlucoseApp| noeuds(app).boite("t").expect("sa boîte");
    assert_eq!(lue(&app), montree(&app));
    let board = app.store.project.active_board_id.clone();
    app.store.update_annotation(&board, "t", |a| {
        if let Annotation::Text { text, .. } = a {
            *text = "court".into();
        }
    });
    app.renderer.sync_spatial_index(&app.store);
    assert_eq!(lue(&app), montree(&app));
    assert!(lue(&app).bottom() < t.bottom() + 20.0, "une ligne tient");
}
