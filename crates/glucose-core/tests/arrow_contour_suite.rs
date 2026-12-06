//! Les liens d'un nœud, et la boîte d'un bout qui n'est pas un obstacle (gardes du singe,
//! cargo-mutants : `touche_un_lien` n'était gardée que par le menu du bureau).

use glucose_core::arrow::{
    at, distance_to_with, handle_at, handles, label_anchor_in, morceaux_in, node_rect, path_in,
    path_with, touche_un_lien, ArrowHandle, Extremite, HandleKind, Noeuds,
};
use glucose_core::geometry::Rect;
use glucose_core::types::{Annotation, Board, Point2D};

fn carte(id: &str, x: f64, y: f64, w: f64, h: f64) -> Annotation {
    let mut c = Annotation::text(id, x, y, "x");
    if let Annotation::Text { width, height, .. } = &mut c {
        *width = Some(w);
        *height = Some(h);
    }
    c
}

fn fleche(id: &str, de: Option<&str>, vers: Option<&str>) -> Annotation {
    let mut f = Annotation::arrow(id, 0.0, 0.0, 10.0, 0.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut f
    {
        *source_id = de.map(str::to_string);
        *target_id = vers.map(str::to_string);
    }
    f
}

/// Un plateau qui connaît ses obstacles : ce que le bureau donne au tracé.
struct AvecObstacles<'a>(&'a Board);

impl Noeuds for AvecObstacles<'_> {
    fn boite(&self, id: &str) -> Option<Rect> {
        node_rect(self.0, id)
    }
    fn obstacles(&self, zone: Rect, sortie: &mut Vec<Rect>) {
        for a in &self.0.annotations {
            if let Annotation::Text { .. } = a {
                if let Some(r) = a.rect().filter(|r| r.overlaps(zone)) {
                    sortie.push(r);
                }
            }
        }
    }
}

fn plateau(notes: Vec<Annotation>) -> Board {
    let mut b = Board::new("b", "plateau");
    b.annotations = notes;
    b
}

#[test]
fn test_un_noeud_touche_un_lien_s_il_est_une_fleche_ou_l_un_de_ses_bouts() {
    let b = plateau(vec![
        carte("a", 0.0, 0.0, 10.0, 10.0),
        carte("b", 50.0, 0.0, 10.0, 10.0),
        carte("c", 99.0, 0.0, 10.0, 10.0),
        fleche("f", Some("a"), Some("b")),
    ]);
    assert!(touche_un_lien(&b, "a"), "la source");
    assert!(touche_un_lien(&b, "b"), "la cible");
    assert!(touche_un_lien(&b, "f"), "la flèche elle-même");
    assert!(!touche_un_lien(&b, "c"), "un nœud sans lien");
    assert!(!touche_un_lien(&b, "absent"));
    assert!(!touche_un_lien(&plateau(vec![]), "a"));
    // Un seul bout accroché suffit, et chacun compte pour lui-même.
    let source = plateau(vec![fleche("g", Some("a"), None)]);
    assert!(touche_un_lien(&source, "a") && !touche_un_lien(&source, "b"));
    let cible = plateau(vec![fleche("g", None, Some("b"))]);
    assert!(touche_un_lien(&cible, "b") && !touche_un_lien(&cible, "a"));
}

/// Une flèche de `A` à `B` ; un obstacle posé tout près du bord de `A`, hors de sa boîte : elle
/// doit le contourner. Si la boîte de `A` était mal calculée (plus large qu'elle n'est), il
/// passerait pour un contenu de `A`, et la flèche irait droit au travers.
#[test]
fn test_la_boite_d_un_bout_est_celle_du_noeud_et_pas_plus_large() {
    // Vers la droite : A occupe x 50 → 150 ; l'obstacle, x 170 → 230, est sur le trajet.
    let droite = plateau(vec![
        carte("a", 50.0, 0.0, 100.0, 100.0),
        carte("b", 500.0, 0.0, 100.0, 100.0),
        carte("o", 170.0, 20.0, 60.0, 60.0),
        fleche("f", Some("a"), Some("b")),
    ]);
    let chemin = path_with(&droite.annotations[3], AvecObstacles(&droite)).expect("un chemin");
    assert!(
        chemin.iter().any(|p| (p.1 - 50.0).abs() > 1.0),
        "elle doit contourner : {chemin:?}"
    );
    // Vers le bas : A occupe y 50 → 150 ; l'obstacle, y 170 → 230, est sur le trajet.
    let bas = plateau(vec![
        carte("a", 0.0, 50.0, 100.0, 100.0),
        carte("b", 0.0, 500.0, 100.0, 100.0),
        carte("o", 20.0, 170.0, 60.0, 60.0),
        fleche("f", Some("a"), Some("b")),
    ]);
    let chemin = path_with(&bas.annotations[3], AvecObstacles(&bas)).expect("un chemin");
    assert!(
        chemin.iter().any(|p| (p.0 - 50.0).abs() > 1.0),
        "elle doit contourner : {chemin:?}"
    );
}

/// Ce qu'un bout contient n'est pas un obstacle : un bloc tout entier dans la boîte de `A`
/// ne fait pas détourner la flèche qui en part.
#[test]
fn test_ce_que_contient_un_bout_ne_detourne_pas_la_fleche() {
    let droite = plateau(vec![
        carte("a", 50.0, 0.0, 100.0, 100.0),
        carte("b", 500.0, 0.0, 100.0, 100.0),
        carte("o", 90.0, 30.0, 40.0, 40.0),
        fleche("f", Some("a"), Some("b")),
    ]);
    let chemin = path_with(&droite.annotations[3], AvecObstacles(&droite)).expect("un chemin");
    assert!(
        chemin.iter().all(|p| (p.1 - 50.0).abs() < 1.0),
        "droit : {chemin:?}"
    );
    let bas = plateau(vec![
        carte("a", 0.0, 50.0, 100.0, 100.0),
        carte("b", 0.0, 500.0, 100.0, 100.0),
        carte("o", 30.0, 90.0, 40.0, 40.0),
        fleche("f", Some("a"), Some("b")),
    ]);
    let chemin = path_with(&bas.annotations[3], AvecObstacles(&bas)).expect("un chemin");
    assert!(
        chemin.iter().all(|p| (p.0 - 50.0).abs() < 1.0),
        "droit : {chemin:?}"
    );
}

// ── Les poignées, la visée et l'étiquette d'une flèche libre ─────────────────

fn libre(de: (f64, f64), par: &[(f64, f64)], vers: (f64, f64)) -> Annotation {
    let mut f = Annotation::arrow("f", de.0, de.1, vers.0, vers.1);
    if let Annotation::Arrow { waypoints, .. } = &mut f {
        *waypoints = par.iter().map(|&(x, y)| Point2D { x, y }).collect();
    }
    f
}

fn aucun(_: &str) -> Option<Rect> {
    None
}

#[test]
fn test_les_poignees_d_une_fleche_pliee_sont_ses_milieux_ses_coudes_et_ses_bouts() {
    let f = libre((0.0, 0.0), &[(100.0, 100.0)], (200.0, 0.0));
    let h = |kind, at| ArrowHandle { kind, at };
    assert_eq!(
        handles(&f, aucun),
        vec![
            h(HandleKind::Midpoint(0), (50.0, 50.0)),
            h(HandleKind::Midpoint(1), (150.0, 50.0)),
            h(HandleKind::Bend(0), (100.0, 100.0)),
            h(HandleKind::Extremite(Extremite::Depart), (0.0, 0.0)),
            h(HandleKind::Extremite(Extremite::Arrivee), (200.0, 0.0)),
        ]
    );
    assert!(handles(&carte("c", 0.0, 0.0, 1.0, 1.0), aucun).is_empty());
}

#[test]
fn test_ce_qu_un_bout_contient_loin_de_son_centre_ne_detourne_pas_non_plus() {
    // Le contenu posé sur le chemin, entre le centre du bout et son bord : la boîte du bout
    // doit avoir sa vraie hauteur pour le reconnaître.
    let bas = plateau(vec![
        carte("a", 0.0, 50.0, 100.0, 100.0),
        carte("b", 0.0, 500.0, 100.0, 100.0),
        carte("o", 30.0, 120.0, 40.0, 25.0),
        fleche("f", Some("a"), Some("b")),
    ]);
    let chemin = path_with(&bas.annotations[3], AvecObstacles(&bas)).expect("un chemin");
    assert!(
        chemin.iter().all(|p| (p.0 - 50.0).abs() < 1.0),
        "droit : {chemin:?}"
    );
}

#[test]
fn test_la_poignee_saisie_est_la_plus_proche_a_portee_de_l_ecran() {
    let f = libre((0.0, 0.0), &[(100.0, 100.0)], (200.0, 0.0));
    let kind = |p, scale| handle_at(&f, aucun, p, scale).map(|h| h.kind);
    assert_eq!(
        kind((104.0, 97.0), 1.0),
        Some(HandleKind::Bend(0)),
        "dans les deux sens"
    );
    assert_eq!(kind((96.0, 103.0), 1.0), Some(HandleKind::Bend(0)));
    assert_eq!(
        kind((1.0, 1.0), 1.0),
        Some(HandleKind::Extremite(Extremite::Depart))
    );
    assert_eq!(kind((50.0, 50.0), 1.0), Some(HandleKind::Midpoint(0)));
    assert_eq!(kind((300.0, 300.0), 1.0), None, "trop loin");
    assert_eq!(kind((100.0, 130.0), 1.0), None, "trop bas");
    // La portée est de 16 pixels d'écran : 10 unités tiennent à l'échelle 1, pas à l'échelle 2.
    assert_eq!(kind((110.0, 100.0), 1.0), Some(HandleKind::Bend(0)));
    assert_eq!(kind((110.0, 100.0), 2.0), None);
    assert_eq!(kind((100.0, 110.0), 0.5), Some(HandleKind::Bend(0)));
}

#[test]
fn test_la_bande_de_visee_garde_son_epaisseur_ecran() {
    let f = libre((0.0, 0.0), &[], (100.0, 0.0));
    let touchee = |p: (f64, f64), scale| at(std::slice::from_ref(&f), aucun, p, scale).is_some();
    // La bande est de 24 pixels : 12 de part et d'autre.
    assert!(touchee((50.0, 10.0), 1.0));
    assert!(!touchee((50.0, 30.0), 1.0), "au-delà de la demi-bande");
    assert!(
        !touchee((50.0, 10.0), 2.0),
        "à l'échelle 2, la demi-bande vaut 6 unités"
    );
    assert!(
        touchee((50.0, 20.0), 0.5),
        "à l'échelle 0,5, elle en vaut 24"
    );
}

#[test]
fn test_la_distance_a_une_fleche_se_mesure_sur_son_trace() {
    let droite = libre((0.0, 0.0), &[], (100.0, 0.0));
    let d = distance_to_with(&droite, aucun, (50.0, 30.0), 0.25).expect("une distance");
    assert!((d - 30.0).abs() < 1e-9);
    let pliee = libre((0.0, 0.0), &[(100.0, 100.0)], (200.0, 0.0));
    let d = distance_to_with(&pliee, aucun, (100.0, 0.0), 0.25).expect("une distance");
    assert!((d - 5000.0_f64.sqrt()).abs() < 1e-9, "{d}");
    assert!(distance_to_with(&carte("c", 0.0, 0.0, 1.0, 1.0), aucun, (0.0, 0.0), 0.25).is_none());
}

#[test]
fn test_l_etiquette_se_pose_au_milieu_du_troncon_median() {
    let b = plateau(vec![]);
    let droite = libre((0.0, 0.0), &[], (200.0, 100.0));
    assert_eq!(label_anchor_in(&droite, &b), Some((100.0, 50.0)));
    // Quatre points, trois tronçons : le médian est le deuxième.
    let pliee = libre((0.0, 0.0), &[(100.0, 100.0), (200.0, 100.0)], (300.0, 0.0));
    assert_eq!(label_anchor_in(&pliee, &b), Some((150.0, 100.0)));
    assert_eq!(morceaux_in(&pliee, &b).map(|m| m.len()), Some(3));
    assert_eq!(
        path_in(&pliee, &b),
        Some(vec![
            (0.0, 0.0),
            (100.0, 100.0),
            (200.0, 100.0),
            (300.0, 0.0)
        ])
    );
}
