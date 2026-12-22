//! La minimap lisible (🐞 67, fiche 297) : chaque nœud y laisse sa marque, les membranes leur
//! couleur.

use super::*;
use crate::renderer::sens::SensDesTextes;
use glucose_core::types::Annotation;
use tiny_skia::Pixmap;

fn tableau(n: usize) -> Store {
    let mut store = Store::new("test");
    let board = store.project.boards.first_mut().expect("tableau");
    let mut m = Annotation::membrane("m", 0.0, 0.0, 14_000.0, 10_000.0);
    if let Annotation::Membrane { color, .. } = &mut m {
        *color = Some("#3b82f6".into());
    }
    board.annotations.push(m);
    for i in 0..n {
        let (x, y) = (
            500.0 + (i % 6) as f64 * 2_200.0,
            500.0 + (i / 6) as f64 * 2_200.0,
        );
        board
            .annotations
            .push(Annotation::text(format!("t{i}"), x, y, "un texte"));
    }
    store
}

fn dessinee(store: &Store, theme: &Theme) -> (Pixmap, MinimapBounds) {
    dessinee_avec(store, (theme, &SensDesTextes::default()))
}

/// **Le fond de la carte, seul** (ce que `dessine_fond` peint, et que le cache garde) : le cadre de
/// la vue, posé par-dessus à l'écran, éclaircit ce qu'il couvre — il n'est pas la couleur d'un nœud.
/// Les bornes rendues sont celles de la vignette (son coin en 0, 0).
fn dessinee_avec(store: &Store, kit: (&Theme, &SensDesTextes)) -> (Pixmap, MinimapBounds) {
    let mut cache = None;
    let vue = (1.0, Visible::nu((1_440.0, 900.0)));
    let mb = tenir_la_minimap(store, kit, (1_440.0, 900.0), vue, &mut cache).expect("minimap");
    let cache = cache.expect("le fond dessiné");
    // Le cadre, puis le contenu par-dessus : la vue est dans le document, il se pose tel quel.
    let mut fond = (*cache.cadre).clone();
    let melange = glucose_core::report::Melange::Composer;
    crate::composition::poser(&mut fond.as_mut(), &cache.contenu, (0.0, 0.0), melange);
    let mb = MinimapBounds {
        mm_x: 0.0,
        mm_y: 0.0,
        ..mb
    };
    (fond, mb)
}

/// N textes donnent N marques claires, et la membrane garde sa couleur autour d'elles.
#[test]
fn minimap_1_n_noeuds_donnent_n_marques_et_la_membrane_sa_couleur() {
    let theme = Theme::dark();
    let n = 18;
    let store = tableau(n);
    let (pixmap, mb) = dessinee(&store, &theme);
    let board = store.active_board().expect("tableau");
    let clair = |x: f32, y: f32| voit(&pixmap, (x, y), gris());
    let marques = board
        .annotations
        .iter()
        .filter(|a| matches!(a, Annotation::Text { .. }))
        .filter(|a| {
            let (x, y, w, h) =
                fond::place_dans_la_carte(&Cadrage::de(&mb), a.rect().expect("boîte"), 6.0, 3.0);
            clair(x + w / 2.0, y + h / 2.0)
        })
        .count();
    assert_eq!(marques, n, "chaque texte laisse sa marque grise");
    // Un point de la membrane sans texte : sa teinte bleue, pas un gris.
    let (x, y, ..) = fond::place_dans_la_carte(
        &Cadrage::de(&mb),
        glucose_core::geometry::Rect::new(13_000.0, 9_000.0, 10.0, 10.0),
        6.0,
        3.0,
    );
    let p = pixmap.pixel(x as u32, y as u32).expect("dans le pixmap");
    assert!(
        p.blue() as i32 - p.red() as i32 > 25,
        "la membrane doit garder sa couleur : {:?}",
        (p.red(), p.green(), p.blue())
    );
}

/// **Fiche 299 (décision du chef du 10/12) : la carte suit la place réduite** — un texte d'une minimisée
/// y laisse sa marque là où l'œil le voit, dans la boîte de sa membrane, pas à sa place vraie.
#[test]
fn minimap_2_un_noeud_reduit_laisse_sa_marque_dans_sa_minimisee() {
    use glucose_core::types::MembraneMode;
    let mut store = Store::new("test");
    let board = store.project.boards.first_mut().expect("tableau");
    let mut m = Annotation::membrane("m", 100.0, 100.0, 400.0, 400.0);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Minimized;
    }
    board.annotations.push(m);
    let mut t = Annotation::text("t", 3_000.0, 3_000.0, "loin");
    t.set_membrane_id(Some("m".into()));
    board.annotations.push(t);
    let theme = Theme::dark();
    let (pixmap, mb) = dessinee(&store, &theme);
    let board = store.active_board().expect("tableau");
    let vraie = board
        .annotations
        .iter()
        .find(|a| a.id() == "t")
        .and_then(Annotation::rect)
        .expect("boîte");
    let carte = glucose_core::membrane_reduite::carte_des_reductions(board, None);
    let vue = crate::renderer::reduites::boite_dessinee(carte.as_ref(), "t", vraie);
    assert!(vue.right() < 600.0, "dessiné dans sa minimisée : {vue:?}");
    let (x, y, w, h) = fond::place_dans_la_carte(&Cadrage::de(&mb), vue, 6.0, 3.0);
    assert!(
        voit(&pixmap, (x + w / 2.0, y + h / 2.0), gris()),
        "sa marque là où il se voit"
    );
}

/// **🐞 229 — la carte voit d'où l'on regarde** : entré dans la minimisée, son texte a sa marque à sa
/// place vraie, comme à l'écran ; ressorti, dans sa boîte. Le document n'a pas changé entre les deux.
#[test]
fn bug_229_entre_dans_une_minimisee_la_carte_la_montre_en_grand() {
    entrer_montre_en_grand(false);
}

/// La même, dans un tableau plus grand que ce que la membrane porte : y entrer n'en change pas les bornes, donc pas le
/// cadrage, et la carte se redessine quand même.
#[test]
fn bug_229_la_carte_se_redessine_meme_a_cadrage_egal() {
    entrer_montre_en_grand(true);
}

fn entrer_montre_en_grand(plus_grand: bool) {
    let mut store = Store::new("test");
    let board = store.project.boards.first_mut().expect("tableau");
    let mut m = Annotation::membrane("m", 100.0, 100.0, 400.0, 400.0);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = glucose_core::types::MembraneMode::Minimized;
    }
    board.annotations.push(m);
    let mut t = Annotation::text("t", 3_000.0, 3_000.0, "loin");
    t.set_membrane_id(Some("m".into()));
    let vraie = t.rect().expect("boîte");
    board.annotations.push(t);
    if plus_grand {
        let bords = [("nord-ouest", -500.0), ("sud-est", 6_000.0)];
        let bords = bords.map(|(id, x)| Annotation::text(id, x, x, "un bord"));
        board.annotations.extend(bords);
    }
    let (theme, sens) = (Theme::dark(), SensDesTextes::default());
    let vue = (1.0, Visible::nu((1_440.0, 900.0)));
    let mut cache = None;
    let mut marque = |store: &Store| {
        // Deux images : le cadrage posé, la vignette se redessine.
        let mut poser =
            || tenir_la_minimap(store, (&theme, &sens), (1_440.0, 900.0), vue, &mut cache);
        poser();
        let mb = poser().expect("minimap");
        let contenu = &cache.as_ref().expect("le fond dessiné").contenu;
        let (x, y, w, h) = fond::place_dans_la_carte(&Cadrage::de(&mb), vraie, 6.0, 3.0);
        contenu
            .pixel((x + w / 2.0) as u32, (y + h / 2.0) as u32)
            .is_some_and(|p| p.alpha() > 0 && p.red().abs_diff(gris().0) <= 2)
    };
    assert!(!marque(&store), "du dehors, rien à sa place vraie");
    store.focus = Some("m".into());
    assert!(marque(&store), "du dedans, sa marque est à sa place vraie");
    store.focus = None;
    assert!(!marque(&store), "ressorti, elle n'y est plus");
}

/// Le gris d'un texte dont l'IA ne dit rien.
fn gris() -> (u8, u8, u8) {
    SensDesTextes::default().gris()
}

/// Ce pixel de la carte a-t-il cette couleur ? À deux niveaux près : l'arrondi de la composition.
fn voit(pixmap: &Pixmap, (x, y): (f32, f32), (r, g, b): (u8, u8, u8)) -> bool {
    let p = pixmap.pixel(x as u32, y as u32).expect("dans le pixmap");
    let pres = |a: u8, b: u8| a.abs_diff(b) <= 2;
    pres(p.red(), r) && pres(p.green(), g) && pres(p.blue(), b)
}

/// **🐞 114 — les textes de la carte ne sont plus blancs** : un texte prend la couleur de son halo
/// — la sienne s'il en a une, sinon celle de sa famille, sinon le gris d'un texte seul ; une note,
/// son papier.
#[test]
fn bug_114_un_texte_prend_sur_la_carte_la_couleur_de_son_halo() {
    let mut store = Store::new("test");
    let board = store.project.boards.first_mut().expect("tableau");
    for (i, id) in ["rouge", "famille", "seul", "note"].into_iter().enumerate() {
        let (x, y) = ((i % 2) as f64 * 4_000.0, (i / 2) as f64 * 3_000.0);
        board.annotations.push(if id == "note" {
            Annotation::sticky(id, x, y, "une note")
        } else {
            Annotation::text(id, x, y, "un texte")
        });
    }
    if let Some(Annotation::Text { color, .. }) = board.annotations.first_mut() {
        *color = Some("#ff0d4b".into());
    }
    let avis = |famille: Option<usize>, surete| crate::parente::AvisDUnNoeud {
        famille,
        teinte: famille.map(|_| 2.0),
        surete,
        parent: None,
    };
    let avis = [("famille", avis(Some(0), 1.0)), ("seul", avis(None, 0.0))]
        .map(|(id, a)| (id.to_string(), a))
        .into();
    let sens = SensDesTextes::avec_l_avis(&board.id, avis);
    let theme = Theme::dark();
    let (pixmap, mb) = dessinee_avec(&store, (&theme, &sens));
    let board = store.active_board().expect("tableau");
    let vue = |id: &str| {
        let a = board.annotations.iter().find(|a| a.id() == id).expect(id);
        let (x, y, w, h) =
            fond::place_dans_la_carte(&Cadrage::de(&mb), a.rect().expect("boîte"), 6.0, 3.0);
        (x + w / 2.0, y + h / 2.0, a)
    };
    let est = |id: &str, couleur| {
        let (x, y, _) = vue(id);
        voit(&pixmap, (x, y), couleur)
    };
    assert!(est("rouge", (0xff, 0x0d, 0x4b)), "sa couleur");
    let teinte = sens.teinte(vue("famille").2);
    assert_ne!(teinte, gris(), "une famille sûre n'est pas grise");
    assert!(est("famille", teinte), "la teinte de sa famille");
    assert!(est("seul", gris()), "le gris d'un texte seul");
    let jaune = theme.sticky_yellow_bg.to_color_u8();
    let jaune = (jaune.red(), jaune.green(), jaune.blue());
    assert!(est("note", jaune), "le papier d'une note");
}

/// **La carte suit les couleurs des textes** (🐞 114) : un avis qui change une teinte refait le
/// fond ; le même avis, reposé, ne le refait pas.
#[test]
fn bug_114_un_avis_neuf_refait_la_carte_le_meme_non() {
    let store = tableau(3);
    let theme = Theme::dark();
    let tableau = store.active_board().expect("tableau").id.clone();
    let avis = |teinte: f64| -> crate::parente::Avis {
        ["t0", "t1", "t2"]
            .map(|id| {
                let a = crate::parente::AvisDUnNoeud {
                    famille: Some(0),
                    teinte: Some(teinte),
                    surete: 1.0,
                    parent: None,
                };
                (id.to_string(), a)
            })
            .into()
    };
    let mut sens = SensDesTextes::avec_l_avis(&tableau, avis(0.0));
    let mut cache = None;
    let mut tenir = |sens: &SensDesTextes| {
        let mise = (1.0, Visible::nu((1_440.0, 900.0)));
        tenir_la_minimap(&store, (&theme, sens), (1_440.0, 900.0), mise, &mut cache);
        cache.as_ref().map_or(0, |c| c.dessins)
    };
    assert_eq!(tenir(&sens), 1);
    sens.poser(&avis(0.0));
    assert_eq!(tenir(&sens), 1, "le même avis ne refait rien");
    sens.poser(&avis(3.0));
    assert_eq!(tenir(&sens), 2, "une teinte qui change refait la carte");
}

/// Son téléphone (le moto g54) : 1080 × 2400 pixels à 2,75.
const TELEPHONE: (f32, f32) = (1_080.0, 2_400.0);
const ECHELLE_TELEPHONE: f32 = 2.75;

/// Une image au téléphone, la vue au zoom `zoom`, centrée sur le milieu du document : la carte, et
/// le nombre de dessins de son fond.
fn une_image(
    store: &mut Store,
    zoom: f64,
    cache: &mut Option<MinimapCache>,
) -> (MinimapBounds, u64) {
    let (cx, cy) = (f64::from(TELEPHONE.0) / 2.0, f64::from(TELEPHONE.1) / 2.0);
    let vp = &mut store.project.boards[0].viewport;
    (vp.scale, vp.x, vp.y) = (zoom, cx - 7_000.0 * zoom, cy - 5_000.0 * zoom);
    let (theme, sens) = (Theme::dark(), SensDesTextes::default());
    let mise = (ECHELLE_TELEPHONE, Visible::nu(TELEPHONE));
    let mb = tenir_la_minimap(store, (&theme, &sens), TELEPHONE, mise, cache).expect("la carte");
    (mb, cache.as_ref().map_or(0, |c| c.dessins))
}

/// **Un zoom au doigt** : `pas` images, chacune multipliant le zoom par `facteur`, après une image
/// de repos au zoom `depart`. Rend chaque image de mouvement, avec le cadrage de son dessin.
fn zoomer(
    store: &mut Store,
    (depart, facteur, pas): (f64, f64, usize),
    cache: &mut Option<MinimapCache>,
) -> Vec<(MinimapBounds, u64, Cadrage)> {
    une_image(store, depart, cache);
    let (mut zoom, mut images) = (depart, Vec::new());
    for _ in 0..pas {
        zoom *= facteur;
        let (mb, dessins) = une_image(store, zoom, cache);
        let c = *cache.as_ref().expect("le fond").cadrage();
        images.push((mb, dessins, c));
    }
    images
}

/// **🐞 113 : un dézoom ne refait pas la carte ; le repos la refait nette.** Au téléphone, chaque
/// pas de zoom qui faisait déborder la vue du document redessinait tout le fond — un dessin par
/// nœud, à chaque image. En mouvement, la carte étire son dessin ; à l'image d'arrêt (la même vue
/// deux fois), elle se redessine une fois, au cadrage d'aujourd'hui : pixel pour pixel.
#[test]
fn bug_113_un_dezoom_au_telephone_ne_refait_pas_la_carte() {
    let mut store = tableau(12);
    let mut cache = None;
    let images = zoomer(&mut store, (0.5, 0.97, 60), &mut cache);
    let (premiere, derniere) = (&images[0].0, &images[images.len() - 1].0);
    assert!(
        derniere.scale < premiere.scale / 2.0,
        "l'épreuve doit faire déborder la vue du document : {} puis {}",
        premiere.scale,
        derniere.scale
    );
    let dessins: Vec<u64> = images.iter().map(|(_, d, _)| *d).collect();
    assert!(
        dessins.iter().all(|d| *d == 1),
        "un seul dessin : {dessins:?}"
    );
    assert!(cache.as_ref().is_some_and(MinimapCache::etire), "étirée");
    let zoom = store.project.boards[0].viewport.scale;
    let (mb, dessins) = une_image(&mut store, zoom, &mut cache);
    assert_eq!(dessins, 2, "l'image d'arrêt redessine la carte");
    let c = cache.as_ref().expect("le fond");
    assert!(!c.etire(), "nette");
    assert_eq!(
        pose_du_contenu(&mb, c.cadrage(), ECHELLE_TELEPHONE),
        (1.0, (0.0, 0.0))
    );
}

/// **🐞 113 : le contenu étiré tombe sous le rectangle de la vue, reste dans la carte, et
/// glisse.** Un point du monde doit tomber au même endroit par la pose du contenu et par le
/// cadrage où se place le rectangle de la vue ([`cadre_de_la_vue`]), au centième de pixel près —
/// en dézoomant comme en zoomant depuis une vue qui déborde (le contenu s'agrandit alors). Et d'un
/// pas au suivant (×0,999, un pincement lent), aucun nœud ne bouge de plus d'un pixel : il glisse,
/// sans l'arrondi qui le faisait sauter.
#[test]
fn bug_113_le_contenu_etire_tombe_sous_la_vue_et_glisse() {
    let s = ECHELLE_TELEPHONE;
    let pad = 6.0 * s;
    let points = [(0.0, 0.0), (14_000.0, 10_000.0), (5_100.0, 2_700.0)];
    for geste in [(0.5, 0.999, 1_400), (0.02, 1.001, 1_400)] {
        let (mut store, mut cache) = (tableau(12), None);
        let mut avant: Option<Vec<(f32, f32)>> = None;
        for (mb, _, c) in zoomer(&mut store, geste, &mut cache) {
            let (k, (ox, oy)) = pose_du_contenu(&mb, &c, s);
            let ici: Vec<(f32, f32)> = points
                .iter()
                .map(|&(x, y)| {
                    let tampon = |p: f64, min: f64| pad + (p - min) as f32 * c.scale;
                    let pose = (ox + k * tampon(x, c.min_x), oy + k * tampon(y, c.min_y));
                    let vue = (
                        pad + (x - mb.min_x) as f32 * mb.scale,
                        pad + (y - mb.min_y) as f32 * mb.scale,
                    );
                    let ecart = (pose.0 - vue.0).abs().max((pose.1 - vue.1).abs());
                    assert!(ecart < 0.01, "{ecart} px entre le contenu et la vue");
                    assert!(
                        pose.0 >= 0.0 && pose.0 <= mb.mm_w && pose.1 <= mb.mm_h,
                        "hors carte"
                    );
                    pose
                })
                .collect();
            if let Some(avant) = &avant {
                for (a, b) in avant.iter().zip(&ici) {
                    let saut = (a.0 - b.0).abs().max((a.1 - b.1).abs());
                    assert!(saut <= 1.0, "un nœud saute de {saut} px en un pas");
                }
            }
            avant = Some(ici);
        }
    }
}

/// **🐞 123 : un clic sur la carte vise ce qu'elle montre.** La carte place un point avec une seule
/// échelle pour les deux axes ; le clic étirait chaque axe sur toute la vignette. Sur un document
/// plus large que haut, l'axe horizontal a du jeu : le clic visait à côté, d'un dixième du
/// document.
#[test]
fn bug_123_un_clic_sur_la_carte_vise_le_point_dessine() {
    let store = tableau(12);
    let (ecran, vue) = ((1_440.0, 900.0), (1.0, Visible::nu((1_440.0, 900.0))));
    let mb = layout_minimap(&store, ecran.0, ecran.1, vue.0, vue.1).expect("la carte");
    for &(x, y) in &[(13_000.0, 9_000.0), (1_000.0, 500.0), (7_000.0, 5_000.0)] {
        let px = mb.mm_x + 6.0 + (x - mb.min_x) as f32 * mb.scale;
        let py = mb.mm_y + 6.0 + (y - mb.min_y) as f32 * mb.scale;
        let (wx, wy) = point_minimap(&store, px, py, ecran, vue).expect("sur la carte");
        let un_pixel = 1.0 / f64::from(mb.scale);
        assert!(
            (wx - x).abs() < un_pixel && (wy - y).abs() < un_pixel,
            "le clic sur ({x}, {y}) vise ({wx:.0}, {wy:.0})"
        );
    }
}

/// **🐞 184 — une lettre tapée renouvelle un tampon de la minicarte au plus, et aucun si sa
/// vignette n'a pas changé d'un pixel** (fiche 415). Au téléphone virtuel, chaque lettre qui
/// élargissait un texte refaisait ses deux textures, le cadre et le contenu. Le compte, et non
/// l'horloge : ce qui part à la carte graphique sans avoir changé est un défaut sur toute machine.
/// Le geste de la fiche 413 : un texte à sa largeur libre, zoom ×6, la ligne suivie.
#[test]
fn bug_184_une_lettre_ne_redessine_la_minicarte_qu_une_fois() {
    let mut app = crate::app::GlucoseApp::new();
    app.ui.current_toast = None;
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    app.store
        .add_annotation(&board, Annotation::text("carte", 0.0, 0.0, "bonjour"));
    app.rendre_la_largeur_libre("carte");
    let vue = glucose_core::types::Viewport {
        x: 0.0,
        y: 0.0,
        scale: 6.0,
    };
    app.store.set_viewport(&board, vue);
    // Ce qui part à la carte graphique : la marque de chaque tampon (le cadre, le contenu), et
    // les pixels du contenu.
    let repos = |app: &mut crate::app::GlucoseApp| {
        for _ in 0..4 {
            let _ = app.une_image_par_la_carte((1_080, 2_400));
            let _ = app.prendre_la_salissure();
        }
        let (ui, s) = (&app.ui, app.ui.scale_factor);
        let mb = layout_minimap(
            &app.store,
            1_080.0,
            2_400.0,
            s,
            ui.ecran_visible((1_080.0, 2_400.0)),
        )
        .expect("la carte");
        let marques = super::morceaux(&ui.minimap_cache, &Theme::dark(), (&mb, s)).map(|m| {
            m.and_then(|m| match m {
                crate::ui::chrome::Morceau::Tampon { dessins, .. } => Some(dessins),
                _ => None,
            })
        });
        let c = ui.minimap_cache.as_ref().expect("la minicarte est là");
        (
            (marques[0], marques[1].unwrap_or(0)),
            c.contenu.data().to_vec(),
        )
    };
    app.start_text_edit("carte".into(), "bonjour".into());
    let (mut avant, mut pixels) = repos(&mut app);
    let (mut versions, mut renouveles) = (0, 0);
    for c in " ceci est une note qui grandit".chars() {
        let v = app.store.version;
        let commande = crate::interactions::text_edit::keys::Command::Insert(c.to_string());
        app.apply_text_command(commande, false);
        app.garder_la_ligne_en_vue();
        let (apres, neufs) = repos(&mut app);
        versions += usize::from(app.store.version != v);
        assert_eq!(apres.0, avant.0, "« {c} » : le cadre ne change pas");
        let contenu = apres.1 - avant.1;
        assert_eq!(
            contenu,
            u64::from(neufs != pixels),
            "« {c} » : {contenu} dessin(s)"
        );
        renouveles += contenu;
        (avant, pixels) = (apres, neufs);
    }
    // Le banc voit le défaut : le document avance à presque chaque lettre, la vignette moins.
    assert!(
        versions > 20,
        "le texte grandit à chaque lettre : {versions}"
    );
    assert!(renouveles > 0, "la vignette suit le texte");
}
