//! Les voisines, boîte par boîte (cargo-mutants) : quelles boîtes donnent leurs lignes, au seuil près
//! et à écart égal. Les épreuves de `tests/voisines_suite.rs` regardent ce que l'aimant en fait ;
//! celles-ci regardent qui a été retenu.
use super::*;

const SEUIL: f64 = 8.0;
/// Le rectangle tiré : (100, 100) à (200, 200), centre (150, 150).
const R: AlignRect = AlignRect {
    left: 100.0,
    top: 100.0,
    width: 100.0,
    height: 100.0,
};

fn b(left: f64, top: f64, width: f64, height: f64) -> AlignRect {
    AlignRect::new(left, top, width, height)
}

/// Les lignes que donne exactement ce groupe de boîtes.
fn lignes(boites: &[AlignRect]) -> Lignes {
    Lignes::des_boites(boites.iter().copied())
}

fn retenues(cibles: &[AlignRect]) -> (Vec<f64>, Vec<f64>) {
    let l = Lignes::des_voisines(R, cibles, SEUIL);
    (l.x, l.y)
}

fn attendu(boites: &[AlignRect]) -> (Vec<f64>, Vec<f64>) {
    let l = lignes(boites);
    (l.x, l.y)
}

/// **La colonne, au seuil près** : une boîte au-dessus dont l'étendue touche celle de `rect` à huit
/// unités ou moins est une voisine ; un demi-point de plus, non.
#[test]
fn la_colonne_s_arrete_au_seuil() {
    for dedans in [b(208.0, 0.0, 50.0, 50.0), b(42.0, 0.0, 50.0, 50.0)] {
        assert_eq!(retenues(&[dedans]), attendu(&[dedans]), "{dedans:?}");
    }
    for dehors in [b(208.5, 0.0, 50.0, 50.0), b(41.5, 0.0, 50.0, 50.0)] {
        assert_eq!(retenues(&[dehors]), attendu(&[]), "{dehors:?}");
    }
}

/// **La rangée, au seuil près** : de même pour les voisines de gauche.
#[test]
fn la_rangee_s_arrete_au_seuil() {
    for dedans in [b(0.0, 208.0, 50.0, 50.0), b(0.0, 42.0, 50.0, 50.0)] {
        assert_eq!(retenues(&[dedans]), attendu(&[dedans]), "{dedans:?}");
    }
    for dehors in [b(0.0, 208.5, 50.0, 50.0), b(0.0, 41.5, 50.0, 50.0)] {
        assert_eq!(retenues(&[dehors]), attendu(&[]), "{dehors:?}");
    }
}

/// **Loin de la colonne et de la rangée, ce n'est pas une voisine** : en haut à gauche, en haut à
/// droite, en bas à gauche, sans que l'un des deux bords suffise.
#[test]
fn une_boite_en_diagonale_n_est_pas_une_voisine() {
    for loin in [
        b(0.0, 0.0, 50.0, 50.0),
        b(300.0, 0.0, 50.0, 50.0),
        b(0.0, 300.0, 50.0, 50.0),
        b(300.0, 300.0, 50.0, 50.0),
    ] {
        assert_eq!(retenues(&[loin]), attendu(&[]), "{loin:?}");
    }
}

/// **À écart égal, la boîte la plus en face l'emporte** — et, à égalité parfaite, la première
/// rencontrée. Deux boîtes au-dessus, à même distance, centrées à 5 de part et d'autre.
#[test]
fn a_ecart_egal_la_premiere_rencontree_garde_sa_place() {
    let a = b(95.0, 0.0, 100.0, 50.0);
    let c = b(105.0, 0.0, 100.0, 50.0);
    assert_eq!(retenues(&[a, c]), attendu(&[a]));
    assert_eq!(retenues(&[c, a]), attendu(&[c]));
}

/// **La plus en face est celle dont le milieu est le plus près du milieu de `rect`** : la large,
/// décalée de 29, bat l'étroite, décalée de 44, quel que soit l'ordre ; et pareil pour les
/// voisines de gauche, sur l'autre axe.
#[test]
fn a_ecart_egal_la_plus_en_face_l_emporte() {
    let large = b(26.0, 0.0, 190.0, 50.0);
    let etroite = b(81.0, 0.0, 50.0, 50.0);
    assert_eq!(retenues(&[large, etroite]), attendu(&[large]));
    assert_eq!(retenues(&[etroite, large]), attendu(&[large]));
    let large = b(0.0, 26.0, 50.0, 190.0);
    let etroite = b(0.0, 81.0, 50.0, 50.0);
    assert_eq!(retenues(&[large, etroite]), attendu(&[large]));
    assert_eq!(retenues(&[etroite, large]), attendu(&[large]));
}

/// **Le milieu se calcule comme un milieu** : la boîte étroite à 15 du centre bat la large à 20,
/// sur chaque axe, quel que soit l'ordre.
#[test]
fn le_milieu_est_la_moitie_de_la_taille() {
    let (etroite, large) = (b(155.0, 0.0, 20.0, 50.0), b(120.0, 0.0, 100.0, 50.0));
    assert_eq!(retenues(&[etroite, large]), attendu(&[etroite]));
    assert_eq!(retenues(&[large, etroite]), attendu(&[etroite]));
    let (etroite, large) = (b(0.0, 155.0, 50.0, 20.0), b(0.0, 120.0, 50.0, 100.0));
    assert_eq!(retenues(&[etroite, large]), attendu(&[etroite]));
    assert_eq!(retenues(&[large, etroite]), attendu(&[etroite]));
}

/// **Une boîte qui recouvre `rect` n'est pas sa voisine** de ce côté : elle le mord de 50, bien
/// au-delà du seuil. À 5 de recouvrement, en revanche, elle l'est encore, des quatre côtés.
#[test]
fn le_recouvrement_se_tolere_jusqu_au_seuil() {
    for mord in [
        b(100.0, 50.0, 100.0, 100.0),
        b(100.0, 150.0, 100.0, 100.0),
        b(50.0, 100.0, 100.0, 100.0),
        b(150.0, 100.0, 100.0, 100.0),
    ] {
        assert_eq!(retenues(&[mord]), attendu(&[]), "{mord:?}");
    }
    for effleure in [
        b(100.0, 0.0, 100.0, 105.0),
        b(100.0, 195.0, 100.0, 100.0),
        b(0.0, 100.0, 105.0, 100.0),
        b(195.0, 100.0, 100.0, 100.0),
    ] {
        assert_eq!(retenues(&[effleure]), attendu(&[effleure]), "{effleure:?}");
    }
}

/// **La plus proche, de chaque côté** : en dessous comme à droite, la voisine à 10 bat celle à 50.
#[test]
fn la_plus_proche_l_emporte_de_chaque_cote() {
    let (pres, loin) = (b(100.0, 210.0, 100.0, 50.0), b(100.0, 250.0, 100.0, 50.0));
    assert_eq!(retenues(&[loin, pres]), attendu(&[pres]));
    let (pres, loin) = (b(210.0, 100.0, 50.0, 100.0), b(250.0, 100.0, 50.0, 100.0));
    assert_eq!(retenues(&[loin, pres]), attendu(&[pres]));
}

/// **Entourer, c'est contenir `rect` au seuil près** : à huit unités de chaque bord, oui ; à
/// huit et demie, non.
#[test]
fn entourer_se_mesure_au_seuil_sur_chaque_bord() {
    let dedans = b(108.0, 108.0, 84.0, 84.0);
    assert_eq!(retenues(&[dedans]), attendu(&[dedans]));
    for dehors in [
        b(108.5, 108.0, 84.0, 84.0),
        b(108.0, 108.5, 84.0, 84.0),
        b(108.0, 108.0, 83.5, 84.0),
        b(108.0, 108.0, 84.0, 83.5),
    ] {
        assert_eq!(retenues(&[dehors]), attendu(&[]), "{dehors:?}");
    }
    // Un grand cadre qui l'entoure, plus à droite que le seuil : il l'entoure quand même.
    let cadre = b(0.0, 0.0, 300.0, 300.0);
    assert_eq!(retenues(&[cadre]), attendu(&[cadre]));
}

/// **De deux boîtes qui l'entourent, la plus petite — par la surface**, pas par la somme ni le
/// rapport des côtés : la longue et mince (168 000) bat la carrée (250 000).
#[test]
fn la_plus_petite_surface_entoure_au_plus_pres() {
    let mince = b(90.0, 108.0, 2000.0, 84.0);
    let carree = b(0.0, 0.0, 500.0, 500.0);
    assert_eq!(retenues(&[carree, mince]), attendu(&[mince]));
    assert_eq!(retenues(&[mince, carree]), attendu(&[mince]));
}

/// **Le milieu départage aussi en dessous et à droite** (le même écart, de l'autre côté) : la plus près du centre peut avoir le plus grand milieu.
#[test]
fn le_milieu_departage_aussi_dessous_et_droite() {
    let (etroite, large) = (b(150.0, 210.0, 20.0, 50.0), b(50.0, 210.0, 100.0, 50.0));
    assert_eq!(retenues(&[etroite, large]), attendu(&[etroite]));
    assert_eq!(retenues(&[large, etroite]), attendu(&[etroite]));
    let (etroite, large) = (b(210.0, 150.0, 50.0, 20.0), b(210.0, 50.0, 50.0, 100.0));
    assert_eq!(retenues(&[etroite, large]), attendu(&[etroite]));
    assert_eq!(retenues(&[large, etroite]), attendu(&[etroite]));
}
