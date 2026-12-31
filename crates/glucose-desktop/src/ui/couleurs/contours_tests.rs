//! CONTOUR-1 dans la barre : quand il s'y montre, ce qui s'allume, et que rien ne s'y chevauche.

use super::*;
use crate::ui::couleurs::{layout_barre_de_couleur, BarreDeCouleur};
use crate::ui::visible::Visible;
use glucose_core::types::Annotation;

/// Deux textes et une membrane ; ceux de `choisis` le sont.
fn tableau(choisis: &[&str]) -> Store {
    let mut store = Store::new("contours");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, Annotation::text("a", 0.0, 0.0, "un"));
    store.add_annotation(&board, Annotation::text("b", 900.0, 0.0, "deux"));
    store.add_annotation(&board, Annotation::membrane("m", 0.0, 900.0, 300.0, 200.0));
    store.set_selected_annotation_ids(choisis.iter().map(|s| (*s).to_string()).collect());
    store
}

fn barre(store: &Store, ecran: (f32, f32), k: f32) -> BarreDeCouleur {
    layout_barre_de_couleur(store, &Typography::new(), Visible::nu(ecran), k).expect("la barre")
}

fn allumes(store: &Store) -> Vec<Entourage> {
    let contours = barre(store, (1440.0, 900.0), 1.0).contours;
    let cases = contours.expect("un texte est choisi").cases;
    (cases.iter().filter(|c| c.allume))
        .map(|c| c.voulu)
        .collect()
}

#[test]
fn contour_709_il_ne_se_montre_que_pour_un_texte() {
    let de = |ids: &[&str]| barre(&tableau(ids), (1440.0, 900.0), 1.0).contours;
    assert!(de(&["m"]).is_none());
    assert_eq!(de(&["a", "m"]).expect("un texte").cases.len(), 5);
}

/// Allumé quand tous l'ont ; « Halo » allumé propose de l'éteindre ; tous nus, il n'y est plus.
#[test]
fn contour_709_ce_que_tous_ont_s_allume() {
    let mut store = tableau(&["a"]);
    let rond = Entourage::Contour(Contour::Rond);
    assert_eq!(
        allumes(&store),
        [Entourage::Halo(false)],
        "personne n'a choisi"
    );
    store.entourer_la_selection(rond);
    assert_eq!(allumes(&store), [rond, Entourage::Halo(false)]);
    store.entourer_la_selection(Entourage::Contour(Contour::Carre));
    store.entourer_la_selection(Entourage::Halo(false));
    assert_eq!(allumes(&store), [Entourage::Contour(Contour::Carre)]);
    store.set_selected_annotation_ids(vec!["a".into(), "b".into()]);
    let communs = allumes(&store);
    assert!(
        communs.is_empty(),
        "l'un est carré, l'autre sans choix : {communs:?}"
    );
    store.entourer_la_selection(Entourage::Contour(Contour::Nu));
    let cases = barre(&store, (1440.0, 900.0), 1.0)
        .contours
        .expect("deux textes")
        .cases;
    assert_eq!(cases.len(), 4, "nus, ils n'ont pas de halo à régler");
}

/// **Du vieux téléphone au bureau**, chaque case dans la barre, et aucune sur une autre.
#[test]
fn contour_709_chaque_case_a_sa_place() {
    let store = tableau(&["a"]);
    for (points, k) in [
        (320.0, 2.0),
        (360.0, 2.75),
        (393.0, 2.75),
        (640.0, 1.0),
        (1920.0, 1.25),
    ] {
        let b = barre(&store, (points * k, 900.0 * k), k);
        let contours = b.contours.expect("un texte");
        let couleurs = b.cases.iter().map(|c| c.rect);
        let toutes: Vec<_> = couleurs
            .chain(contours.cases.iter().map(|c| c.rect))
            .collect();
        for (i, &(x, y, w, h)) in toutes.iter().enumerate() {
            let (bx, by, bw, bh) = b.rect;
            assert!(x >= bx && y >= by && x + w <= bx + bw + 0.01 && y + h <= by + bh + 0.01);
            for &(ax, ay, aw, ah) in &toutes[..i] {
                let croisees = x < ax + aw && ax < x + w && y < ay + ah && ay < y + h;
                assert!(!croisees, "à {points} points : {i}");
            }
        }
    }
}
