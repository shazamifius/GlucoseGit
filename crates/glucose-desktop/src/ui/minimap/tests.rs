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
    let vue = (1.0, (0.0, 0.0));
    let mb = tenir_la_minimap(store, kit, (1_440.0, 900.0), vue, &mut cache).expect("minimap");
    let fond = cache.expect("le fond dessiné").pixmap;
    let mb = MinimapBounds {
        mm_x: 0.0,
        mm_y: 0.0,
        ..mb
    };
    ((*fond).clone(), mb)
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
            let (x, y, w, h) = place_dans_la_carte(&mb, a.rect().expect("boîte"), 6.0, 3.0);
            clair(x + w / 2.0, y + h / 2.0)
        })
        .count();
    assert_eq!(marques, n, "chaque texte laisse sa marque grise");
    // Un point de la membrane sans texte : sa teinte bleue, pas un gris.
    let (x, y, ..) = place_dans_la_carte(
        &mb,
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
    let (x, y, w, h) = place_dans_la_carte(&mb, vue, 6.0, 3.0);
    assert!(
        voit(&pixmap, (x + w / 2.0, y + h / 2.0), gris()),
        "sa marque là où il se voit"
    );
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
        let (x, y, w, h) = place_dans_la_carte(&mb, a.rect().expect("boîte"), 6.0, 3.0);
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
        let mise = (1.0, (0.0, 0.0));
        tenir_la_minimap(&store, (&theme, sens), (1_440.0, 900.0), mise, &mut cache);
        cache.as_ref().map_or(0, |c| c.dessins)
    };
    assert_eq!(tenir(&sens), 1);
    sens.poser(&avis(0.0));
    assert_eq!(tenir(&sens), 1, "le même avis ne refait rien");
    sens.poser(&avis(3.0));
    assert_eq!(tenir(&sens), 2, "une teinte qui change refait la carte");
}
