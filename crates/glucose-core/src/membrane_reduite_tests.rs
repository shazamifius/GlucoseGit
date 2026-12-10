//! La carte des réductions (fiche 278, tranche 3).

use super::*;
use crate::geometry::Rect;
use crate::membrane_space::MARGE_DE_MEMBRANE as P;
use crate::types::{Annotation, Board, MembraneMode};

fn membrane(id: &str, (x, y, w, h): (f64, f64, f64, f64), dans: Option<&str>) -> Annotation {
    let mut m = Annotation::membrane(id, x, y, w, h);
    m.set_membrane_id(dans.map(Into::into));
    m
}

fn minimisee(id: &str, boite: (f64, f64, f64, f64), dans: Option<&str>) -> Annotation {
    let mut m = membrane(id, boite, dans);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Minimized;
    }
    m
}

fn fleche(id: &str, de: &str, vers: &str) -> Annotation {
    let mut f = Annotation::arrow(id, 0.0, 0.0, 1.0, 1.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut f
    {
        *source_id = Some(de.into());
        *target_id = Some(vers.into());
    }
    f
}

fn texte_dans(id: &str, membrane: &str) -> Annotation {
    let mut t = Annotation::text(id, 10.0, 10.0, "eau");
    t.set_membrane_id(Some(membrane.into()));
    t
}

fn tableau(annotations: Vec<Annotation>) -> Board {
    Board {
        annotations,
        ..Board::default()
    }
}

/// Une minimisée de 100 × 100 utiles (plus sa marge tout autour) au point fixe (100, 100), dont le contenu s'étend sur
/// 400 × 200 : `k` = 1/4, l'axe le plus court.
fn une_minimisee() -> Board {
    tableau(vec![
        minimisee(
            "m",
            (100.0 - P, 100.0 - P, 100.0 + 2.0 * P, 100.0 + 2.0 * P),
            None,
        ),
        membrane("a", (100.0, 100.0, 400.0, 200.0), Some("m")),
        membrane("b", (300.0, 100.0, 100.0, 100.0), Some("m")),
        membrane("dehors", (900.0, 900.0, 50.0, 50.0), None),
        fleche("dedans", "a", "b"),
        fleche("sortante", "a", "dehors"),
    ])
}

#[test]
fn mode_3_sans_minimisee_rien_ne_se_calcule() {
    let b = tableau(vec![membrane("m", (0.0, 0.0, 100.0, 100.0), None)]);
    assert_eq!(carte_des_reductions(&b, None), None);
}

#[test]
fn mode_3_le_contenu_rapetisse_autour_du_coin_de_la_membrane() {
    let carte = carte_des_reductions(&une_minimisee(), None).expect("une réduction");
    let r = carte.de("a").expect("a est réduit");
    assert_eq!(r.membrane, "m");
    assert!((r.k - 0.25).abs() < 1e-12, "k = {}", r.k);
    // Le coin de la membrane ne bouge pas ; le bout du contenu tombe sur son bord.
    assert_eq!(r.vers_le_monde((100.0, 100.0)), (100.0, 100.0));
    assert_eq!(r.vers_le_monde((500.0, 300.0)), (200.0, 150.0));
    assert_eq!(r.depuis_le_monde((200.0, 150.0)), (500.0, 300.0));
    // La membrane elle-même, et ce qui est dehors, ne sont portés par aucune.
    assert!(carte.de("m").is_none() && carte.de("dehors").is_none());
    // Par rang : m, a, b, dehors, puis les deux flèches.
    let porte = |i: usize| carte.par_rang[i].is_some();
    assert_eq!(
        (0..6).map(porte).collect::<Vec<_>>(),
        [false, true, true, false, true, false]
    );
}

#[test]
fn mode_3_les_minimisees_imbriquees_composent_leurs_echelles() {
    let b = tableau(vec![
        minimisee("m", (-P, -P, 100.0 + 2.0 * P, 100.0 + 2.0 * P), None),
        minimisee("n", (-P, -P, 200.0 + 2.0 * P, 200.0 + 2.0 * P), Some("m")),
        membrane("x", (0.0, 0.0, 400.0, 400.0), Some("n")),
        membrane("y", (200.0, 200.0, 200.0, 200.0), Some("m")),
    ]);
    let carte = carte_des_reductions(&b, None).expect("deux réductions");
    assert_eq!(carte.reductions.len(), 2);
    // m porte n et y : son contenu va jusqu'à (400, 400), k = 1/4.
    let m = carte.de("n").expect("n est dans m");
    assert!((m.k - 0.25).abs() < 1e-12);
    // n porte x : 400 dans 200, k = 1/2 ; composé, 1/8.
    let n = carte.de("x").expect("x est dans n");
    assert!((n.k - 0.5).abs() < 1e-12 && (n.echelle - 0.125).abs() < 1e-12);
    assert_eq!(n.vers_le_monde((400.0, 400.0)), (50.0, 50.0));
    assert_eq!(n.englobante, Some(0));
    // n se voit au quart de sa taille, dans m.
    let (coin, quart) = (-P / 4.0, (200.0 + 2.0 * P) / 4.0);
    assert_eq!(n.boite, Rect::new(coin, coin, quart, quart));
}

#[test]
fn mode_3_une_fleche_suit_ses_deux_bouts() {
    let carte = carte_des_reductions(&une_minimisee(), None).expect("une réduction");
    assert!(carte.de("dedans").is_some(), "ses deux bouts sont dans m");
    assert!(
        carte.de("sortante").is_none(),
        "un bout dehors : la vue du tableau"
    );
}

#[test]
fn mode_3_en_focus_on_ne_s_apercoit_de_rien() {
    let b = une_minimisee();
    // La focalisée ne réduit rien ; la carte ne garde que son cadre vu de l'intérieur (fiche 313).
    let focalisee = carte_des_reductions(&b, Some("m")).expect("le cadre du focus");
    assert!(
        focalisee.reductions.is_empty() && focalisee.par_id.is_empty(),
        "la focalisée"
    );
    assert!(focalisee
        .cadre_du_focus
        .as_ref()
        .is_some_and(|(m, _)| m == "m"));
    assert_eq!(
        carte_des_reductions(&b, Some("a")),
        None,
        "une membrane de son contenu"
    );
    // Focalisée ailleurs, elle reste minimisée.
    assert!(carte_des_reductions(&b, Some("dehors")).is_some());
}

#[test]
fn mode_3_une_appartenance_qui_boucle_ne_reduit_rien() {
    let b = tableau(vec![
        minimisee("m", (0.0, 0.0, 100.0, 100.0), Some("n")),
        membrane("n", (0.0, 0.0, 400.0, 400.0), Some("m")),
        texte_dans("t", "m"),
    ]);
    let carte = carte_des_reductions(&b, None).expect("m est minimisée");
    assert!(carte.de("n").is_none() && carte.de("m").is_none());
    assert!(
        carte.de("t").is_none(),
        "un texte dans une boucle n'est à personne"
    );
}

#[test]
fn mode_3_une_boite_se_voit_depuis_chaque_cadre() {
    let carte = carte_des_reductions(&une_minimisee(), None).expect("une réduction");
    let b = Rect::new(300.0, 100.0, 100.0, 100.0);
    // Depuis le monde, b de m se voit au quart, depuis le coin de m.
    assert_eq!(
        carte.vue_depuis(None, "b", b),
        Rect::new(150.0, 100.0, 25.0, 25.0)
    );
    // Depuis m, elle est chez elle.
    assert_eq!(carte.vue_depuis(Some(0), "b", b), b);
    // Depuis m, « dehors » se voit quatre fois plus loin et quatre fois plus grand.
    let dehors = Rect::new(900.0, 900.0, 50.0, 50.0);
    assert_eq!(
        carte.vue_depuis(Some(0), "dehors", dehors),
        Rect::new(3300.0, 3300.0, 200.0, 200.0)
    );
}

/// Chaque nœud de `contenu`, dessiné, reste à la marge au moins des quatre bords de `boite` (hors
/// du focus), puis du cadre de la minimisée `m` vu de l'intérieur (en focus).
fn garde_la_marge(b: &Board, boite: Rect, contenu: &[(&str, Rect)]) {
    let loin = |c: Rect, r: Rect| {
        let cotes = [r.left - c.left, r.top - c.top, c.right() - r.right()];
        cotes.into_iter().fold(c.bottom() - r.bottom(), f64::min)
    };
    let hors = carte_des_reductions(b, None).expect("une réduction");
    let focus = carte_des_reductions(b, Some("m")).expect("le cadre du focus");
    let cadre = boite_dessinee(Some(&focus), "m", boite);
    for &(id, r) in contenu {
        let vu = boite_dessinee(Some(&hors), id, r);
        assert!(loin(boite, vu) >= P - 1e-9, "hors du focus, {id} : {vu:?}");
        let vu = boite_dessinee(Some(&focus), id, r);
        assert!(
            loin(cadre, vu) >= P - 1e-9,
            "en focus, {id} : {vu:?} dans {cadre:?}"
        );
    }
}

/// **La marge d'une minimisée tient des quatre côtés, dans et hors du focus** (le chef, 10/12
/// 18 h 19 et 18 h 37) : elle réduit autour de son coin intérieur ; un nœud posé à la marge ou plus
/// loin du bord y reste — que la largeur décide de l'échelle, ou la hauteur.
#[test]
fn mode_3_le_contenu_garde_la_marge_dans_et_hors_du_focus() {
    let large = Rect::new(100.0, 100.0, 400.0, 200.0);
    let petit = Rect::new(300.0, 100.0, 100.0, 100.0);
    let boite = Rect::new(100.0 - P, 100.0 - P, 100.0 + 2.0 * P, 100.0 + 2.0 * P);
    garde_la_marge(&une_minimisee(), boite, &[("a", large), ("b", petit)]);
    let haute = tableau(vec![
        minimisee("m", (0.0, 0.0, 100.0 + 2.0 * P, 100.0 + 2.0 * P), None),
        membrane("a", (P, P, 200.0, 400.0), Some("m")),
    ]);
    let boite = Rect::new(0.0, 0.0, 100.0 + 2.0 * P, 100.0 + 2.0 * P);
    garde_la_marge(&haute, boite, &[("a", Rect::new(P, P, 200.0, 400.0))]);
}
