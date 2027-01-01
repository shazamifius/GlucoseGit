//! **Le monde : ±2²³ px, et rien ne s'en échappe en silence** (fiche 409).

use super::*;
use crate::store::Store;
use crate::types::{Annotation, BoardImage, Point2D, Viewport};

/// Un document qui sort du monde de toutes les façons qu'un fichier peut porter.
fn hors_du_monde() -> Store {
    let mut store = Store::new("hors du monde");
    let b = store.project.active_board_id.clone();
    store.add_image(&b, BoardImage::new("loin", 0.0, 1e20, 10.0, 10.0));
    store.add_image(&b, BoardImage::new("nan", f64::NAN, 0.0, f64::NAN, -3.0));
    // Saine, au centre que le passage par le coin arrondirait : elle ne bouge pas d'un bit.
    store.add_image(&b, BoardImage::new("saine", 0.1, 1.0 / 3.0, 0.7, 0.3));
    let tableau = &mut store.project.boards[0];
    tableau
        .annotations
        .push(Annotation::membrane("bulle", 0.0, 0.0, 1e30, -500.0));
    let mut fleche = Annotation::arrow("fleche", 0.0, 0.0, 10.0, 10.0);
    if let Annotation::Arrow { waypoints, .. } = &mut fleche {
        waypoints.push(Point2D { x: 0.0, y: -1e15 });
    }
    tableau.annotations.push(fleche);
    tableau
        .annotations
        .push(Annotation::text("sain", 100.0, 100.0, "là"));
    store
}

fn dans_le_monde(r: Rect) -> bool {
    r.left >= -MONDE && r.top >= -MONDE && r.right() <= MONDE && r.bottom() <= MONDE
}

#[test]
fn test_409_un_document_hors_du_monde_y_revient_et_le_dit() {
    let mut store = hors_du_monde();
    let ramenes = store.project.ramener_au_monde();
    let ids: Vec<&str> = ramenes.iter().map(Ramene::id).collect();
    assert_eq!(
        ids,
        ["loin", "nan", "bulle", "fleche"],
        "le sain n'y est pas"
    );
    let loin = (ramenes.iter())
        .map(|r| match r {
            Ramene::Monde { loin, .. } => *loin,
            _ => 0.0,
        })
        .fold(0.0, f64::max);
    assert_eq!(
        loin,
        f64::INFINITY,
        "ce qui n'était pas un nombre est le plus loin"
    );
    let b = &store.project.boards[0];
    for i in &b.images {
        assert!(dans_le_monde(i.rect()), "{}", i.id);
        assert!(i.x.is_finite() && i.y.is_finite(), "{}", i.id);
        assert!(i.width >= GRAIN && i.height >= GRAIN, "{}", i.id);
    }
    for a in &b.annotations {
        assert!(dans_le_monde(a.bounds()), "{}", a.id());
    }
    // Une hauteur négative est la même boîte décrite depuis son autre coin.
    let bulle = b.annotations[0].bounds();
    assert_eq!((bulle.top, bulle.height), (-500.0, 500.0));
    assert_eq!((bulle.left, bulle.width), (-MONDE, TAILLE_MAX));
    let phrase = phrase_du_monde(&ramenes).expect("il le dit");
    assert!(
        phrase.starts_with("4 blocs") && phrase.contains("8388608"),
        "{phrase}"
    );
}

#[test]
fn test_409_ramener_est_idempotent_et_ne_touche_pas_un_document_du_monde() {
    let mut store = hors_du_monde();
    store.project.ramener_au_monde();
    // Par l'écriture de débogage : la taille d'origine de l'image « nan » reste `NaN`, qui ne
    // s'égale jamais lui-même — ce n'est pas une boîte du monde.
    let une_fois = format!("{:?}", store.project);
    assert!(store.project.ramener_au_monde().is_empty());
    assert_eq!(format!("{:?}", store.project), une_fois, "au bit près");
    assert!(phrase_du_monde(&[]).is_none(), "rien à dire");
}

#[test]
fn test_409_l_adoption_ramene_et_laisse_ce_qu_elle_a_ramene_a_la_porte() {
    let projet = hors_du_monde().project;
    let mut store = Store::new("ici");
    store.load_project(projet);
    assert_eq!(store.ramenes_au_monde.len(), 4);
}

#[test]
fn test_409_un_deplacement_s_arrete_au_bord_et_se_defait_exactement() {
    let r = Rect::new(MONDE - 100.0, 0.0, 50.0, 50.0);
    assert_eq!(borner_le_deplacement(r, (1e20, 3.0)), (50.0, 3.0));
    assert_eq!(borner_le_deplacement(r, (-10.0, f64::NAN)), (-10.0, 0.0));
    // Déjà dehors : il ne s'en éloigne pas, il peut revenir.
    let dehors = Rect::new(2.0 * MONDE, 0.0, 10.0, 10.0);
    assert_eq!(borner_le_deplacement(dehors, (5.0, 0.0)), (0.0, 0.0));
    assert_eq!(borner_le_deplacement(dehors, (-5.0, 0.0)), (-5.0, 0.0));
}

#[test]
fn test_409_la_vue_s_arrete_au_bord() {
    for scale in [Viewport::MIN_SCALE, 1.0, Viewport::MAX_SCALE] {
        let vue = Viewport {
            x: -1e30,
            y: 1e30,
            scale,
        }
        .normalized();
        let (x, y) = vue.vers_le_monde((0.0, 0.0));
        assert!(x.abs() <= MONDE && y.abs() <= MONDE, "{scale} : {x}, {y}");
    }
}

#[test]
fn test_409_une_ia_recoit_la_regle_dans_le_refus() {
    let refus = hors_du_monde_refus();
    assert!(refus.contains("8388608"), "{refus}");
    assert!(super::hors_du_monde("x", MONDE).is_none());
    for t in [-500.0, 0.0, f64::NAN, f64::INFINITY, 1e30] {
        let refus = taille_impossible("hauteur", t).expect("refusée");
        assert!(refus.contains("hauteur"), "{refus}");
    }
    assert!(taille_impossible("largeur", 400.0).is_none());
    assert!(taille_impossible("largeur", GRAIN).is_none());
}

fn hors_du_monde_refus() -> String {
    super::hors_du_monde("y", 1e20).expect("refusée")
}

#[test]
fn test_409_le_monde_est_celui_de_l_arene() {
    assert_eq!(MONDE, 8_388_608.0);
    assert_eq!(GRAIN, crate::fixed::Fx::from_raw(1).to_f64());
}

/// **🐞 188 : une épaisseur qu'aucun geste ne pose est ramenée, et dite avec ses mots** — la plus
/// épaisse du réglage (5), la plus fine (1) ; ce qui n'est pas un nombre devient l'épaisseur par
/// défaut ; une épaisseur du réglage ne change pas d'un bit ; ramener deux fois ne change rien.
#[test]
fn bug_188_l_epaisseur_d_une_fleche_est_celle_qu_un_geste_pose() {
    use crate::arrow::aspect::{EPAISSEUR, EPAISSEURS};
    let mut store = Store::new("épaisseurs");
    let tableau = &mut store.project.boards[0];
    for (id, e) in [
        ("enorme", 1e12),
        ("fine", 0.01),
        ("nan", f64::NAN),
        ("trois", 3.0),
    ] {
        tableau.annotations.push(fleche(id, e));
    }
    let ramenes = store.project.ramener_au_monde();
    let ids: Vec<&str> = ramenes.iter().map(Ramene::id).collect();
    assert_eq!(
        ids,
        ["enorme", "fine", "nan"],
        "l'épaisseur du réglage n'y est pas"
    );
    assert!(
        (ramenes.iter()).all(|r| matches!(r, Ramene::Epaisseur { .. })),
        "une épaisseur n'est pas un nœud hors du monde"
    );
    let lues: Vec<f64> = (store.project.boards[0].annotations.iter())
        .filter_map(|a| match a {
            Annotation::Arrow { stroke_width, .. } => *stroke_width,
            _ => None,
        })
        .collect();
    assert_eq!(lues, [EPAISSEURS[3].0, EPAISSEURS[0].0, EPAISSEUR, 3.0]);
    assert_eq!(
        phrase_du_monde(&ramenes).as_deref(),
        Some(
            "3 flèches avaient une épaisseur qu'aucun geste ne pose : elles sont dessinées \
             entre 1 et 5. Le fichier les garde telles quelles tant que tu ne les changes pas."
        )
    );
    assert!(store.project.ramener_au_monde().is_empty(), "idempotent");
}

/// **🐞 188 : la phrase exacte** — une flèche, un nombre qui
/// n'en est pas un ; et le monde garde sa phrase, à côté.
#[test]
fn bug_188_l_epaisseur_ramenee_se_dit_avec_ses_mots() {
    let dire = |e: f64| {
        let mut store = Store::new("une");
        store.project.boards[0].annotations.push(fleche("f", e));
        phrase_du_monde(&store.project.ramener_au_monde()).expect("il le dit")
    };
    assert_eq!(
        dire(1e12),
        "Une flèche avait une épaisseur de 10¹², qu'aucun geste ne pose : elle est dessinée à 5. \
         Le fichier la garde telle quelle tant que tu ne la changes pas."
    );
    assert_eq!(
        dire(2.5e-7),
        "Une flèche avait une épaisseur de 2,5 × 10⁻⁷, qu'aucun geste ne pose : elle est \
         dessinée à 1. Le fichier la garde telle quelle tant que tu ne la changes pas."
    );
    assert_eq!(
        dire(f64::NAN),
        "Une flèche avait une épaisseur qui n'est pas un nombre : elle est dessinée à 2. Le \
         fichier la garde telle quelle tant que tu ne la changes pas."
    );
    let mut store = hors_du_monde();
    store.project.boards[0]
        .annotations
        .push(fleche("epaisse", 7.5));
    let phrase = phrase_du_monde(&store.project.ramener_au_monde()).expect("il le dit");
    assert!(
        phrase
            .starts_with("4 blocs hors du monde de Glucose (±8388608 px) ou de taille impossible")
            && phrase.ends_with(
                " ; Une flèche avait une épaisseur de 7,5, qu'aucun geste ne pose : elle est \
                 dessinée à 5. Le fichier la garde telle quelle tant que tu ne la changes pas."
            ),
        "{phrase}"
    );
}

/// Une flèche de cette épaisseur.
fn fleche(id: &str, e: f64) -> Annotation {
    let mut f = Annotation::arrow(id, 0.0, 0.0, 10.0, 10.0);
    if let Annotation::Arrow { stroke_width, .. } = &mut f {
        *stroke_width = Some(e);
    }
    f
}

/// **🐞 188 : le réglage n'écrit que ce qu'un fichier peut porter** — la même borne.
#[test]
fn bug_188_le_reglage_borne_l_epaisseur() {
    use crate::store::Reglage;
    let mut store = Store::new("réglage");
    let b = store.project.active_board_id.clone();
    store.add_annotation(&b, Annotation::arrow("f", 0.0, 0.0, 10.0, 10.0));
    let f = ["f".to_string()];
    store.regler_les_fleches(&b, &f, Reglage::Epaisseur(1e12));
    let lue = (store.project.boards[0].annotations.iter()).find_map(|a| match a {
        Annotation::Arrow { stroke_width, .. } => *stroke_width,
        _ => None,
    });
    assert_eq!(lue, Some(5.0));
}

/// **Une photo tournée ou agrandie contre le bord du monde y reste, coins compris** : la réouverture n'a
/// plus rien à ramener, et un `Ctrl+Z` la rend où elle était. Plus grande que le monde une fois penchée,
/// elle s'y centre. Loin du bord, tourner ne la déplace pas d'un bit.
#[test]
fn test_une_photo_tournee_tient_dans_le_monde_coins_compris() {
    let penche = std::f64::consts::FRAC_PI_4;
    let mut s = Store::new("P");
    let bid = s.project.active_board_id.clone();
    let bord = MONDE - 100.0;
    s.add_image(&bid, BoardImage::new("coin", bord, -bord, 200.0, 200.0));
    s.add_image(&bid, BoardImage::new("loin", 0.1, 0.2, 200.0, 100.0));
    s.add_image(
        &bid,
        BoardImage::new("geante", 0.0, 0.0, TAILLE_MAX, TAILLE_MAX),
    );
    let photo = |s: &Store, id: &str| s.image(&bid, id).expect("la photo").clone();
    let avant = photo(&s, "coin");

    for id in ["coin", "loin", "geante"] {
        s.update_image(&bid, id, |i| i.rotation = penche);
    }
    let coin = photo(&s, "coin");
    assert!(dans_le_monde(coin.bounds()), "{:?}", coin.bounds());
    assert!(
        bord - coin.x < 42.0,
        "elle glisse de ce qu'il faut : {}",
        coin.x
    );
    let loin = photo(&s, "loin");
    assert_eq!((loin.x, loin.y), pas::vecteur((0.1, 0.2)));
    assert_eq!(photo(&s, "geante").x, 0.0);

    let large = crate::smart_align::AlignRect::new(bord, 0.0, 400.0, 200.0);
    assert!(s.set_image_rect(&bid, "coin", large));
    assert!(dans_le_monde(photo(&s, "coin").bounds()), "agrandie");
    assert!(
        s.project.clone().ramener_au_monde().is_empty(),
        "la réouverture n'a rien à faire"
    );
    for _ in 0..4 {
        assert!(s.undo());
    }
    assert_eq!(photo(&s, "coin"), avant);

    // Un fichier d'avant cette règle : la photo y est penchée, les coins dehors.
    let mut vieux = s.project.clone();
    vieux.boards[0].images[0].rotation = penche;
    assert_eq!(vieux.ramener_au_monde().len(), 1, "elle se dit");
    assert!(dans_le_monde(vieux.boards[0].images[0].bounds()));
    assert!(vieux.ramener_au_monde().is_empty(), "une fois suffit");
}
