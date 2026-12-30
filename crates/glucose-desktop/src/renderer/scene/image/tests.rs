//! La traduction d'une image du document en calque geometrique (OCCLUSION-2).
//!
//! Le noyau decide de ce qui se voit ; ce module lui dit ce que sont les images. C'est ici que
//! les trois conditions d'opacite se **constatent**, et une erreur ici ferait disparaitre
//! quelque chose de l'ecran -- le pire defaut possible, parce qu'il se voit et qu'on ne sait
//! pas d'ou il vient.

use super::prevision::boite_ecran;
use super::*;
use glucose_core::types::{BoardImage, Viewport};
use tiny_skia::Pixmap;

fn vue() -> Viewport {
    Viewport {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    }
}

/// Une image centree en `(cx, cy)` de taille `(w, h)`, qui porte ce fichier.
fn image(id: &str, cx: f64, cy: f64, w: f64, h: f64, src: &str) -> BoardImage {
    let mut img = BoardImage::new(id, cx, cy, w, h);
    img.src = Some(src.to_string());
    img
}

/// Un magasin ou `src` est decode, opaque ou non selon `opaque`.
fn magasin_avec(src: &str, opaque: bool) -> Magasin {
    let mut magasin = Magasin::nouveau();
    let mut pixmap = Pixmap::new(64, 64).expect("une image");
    let alpha = if opaque { 255 } else { 128 };
    for bloc in pixmap.data_mut().as_chunks_mut::<4>().0 {
        bloc.copy_from_slice(&[10, 20, 30, alpha]);
    }
    magasin.cache.insert(
        src.to_string(),
        crate::renderer::magasin::Entree::pour_test(photo::Pyramide::nouvelle(pixmap)),
    );
    magasin
}

fn passe<'a>(rangs: &'a [u32], index: &'a glucose_core::quadtree::SpatialHash) -> ViewPass<'a> {
    ViewPass {
        board: None,
        vp: vue(),
        visibles: rangs,
        vues: &[],
        index,
        contournement: None,
        header_h: 0.0,
        densite: 1.0,
    }
}

#[test]
fn test_un_calque_dit_la_verite_sur_ce_qu_il_cache() {
    // Le desktop ne decide plus de l'occlusion -- le noyau s'en charge (OCCLUSION-2). Ce qui
    // reste ici est la TRADUCTION : une image du document devient un calque geometrique, et
    // c'est la que les trois conditions se constatent.
    let index = glucose_core::quadtree::SpatialHash::new(1000.0);
    let rangs: Vec<u32> = Vec::new();
    let pass = passe(&rangs, &index);

    let opaque = magasin_avec("photo.png", true);
    let img = image("a", 0.0, 0.0, 200.0, 100.0, "photo.png");
    assert!(
        calque_de(&img, &pass, &opaque, 1.0).opaque,
        "une image opaque, droite et decodee cache ce qu'il y a dessous"
    );

    // Tournee : sa boite n'est plus ce qu'elle couvre.
    let mut tournee = img.clone();
    tournee.rotation = 0.3;
    assert!(!calque_de(&tournee, &pass, &opaque, 1.0).opaque);

    // Translucide : le fond transparait a travers elle.
    let voile = magasin_avec("photo.png", false);
    assert!(!calque_de(&img, &pass, &voile, 1.0).opaque);

    // Pas encore decodee : elle se dessine comme un cadre, a travers lequel on voit le fond.
    // C'est le cas normal pendant un import (DECODE-1).
    assert!(!calque_de(&img, &pass, &Magasin::nouveau(), 1.0).opaque);
}

#[test]
fn test_la_boite_ecran_suit_la_vue() {
    let index = glucose_core::quadtree::SpatialHash::new(1000.0);
    let rangs: Vec<u32> = Vec::new();
    let pass = passe(&rangs, &index);
    // Une image centree a l'origine du monde, de 200 x 100 : son coin haut-gauche est en
    // (-100, -50), et la vue ne la deplace pas.
    let img = image("a", 0.0, 0.0, 200.0, 100.0, "photo.png");
    let (sx, sy, sw, sh) = boite_ecran(&img, &pass);
    assert_eq!((sx, sy), (-100.0, -50.0));
    assert_eq!((sw, sh), (200.0, 100.0));
}

/// L'encre la plus forte que le cadre a posée sur la rangée `y`, en rouge sur fond noir.
fn encre_du_cadre(boite: (f32, f32, f32, f32), y: u32) -> u8 {
    let mut pixmap = Pixmap::new(400, 400).expect("pixmap");
    pixmap.fill(tiny_skia::Color::BLACK);
    let mut cadres =
        ornement::Cadres::a_l_echelle(crate::renderer::scale::WorldScale::new(1.0, 1.0));
    let mut img = BoardImage::new("c", 0.0, 0.0, boite.2 as f64, boite.3 as f64);
    img.locked = false;
    cadres.ajouter(&img, boite);
    cadres.poser((&mut pixmap.as_mut(), None), &crate::theme::Theme::dark());
    (0..400)
        .map(|x| pixmap.data()[((y * 400 + x) * 4) as usize])
        .max()
        .unwrap_or(0)
}

/// **POIGNEE-1 — le cadre de sélection suit la place du nœud** : plein autour d'une photo, à
/// peine une trace autour d'une vignette de huit pixels — où il dessinait la grille blanche de
/// retour du 07/10, aussi forte que le cadre d'une grande photo.
#[test]
fn test_poignee_1_le_cadre_d_une_vignette_s_estompe() {
    // La rangée du bord haut du cadre : le débord au-dessus de la boîte.
    let grande = encre_du_cadre((100.0, 100.0, 200.0, 200.0), 97);
    let vignette = (96..100)
        .map(|y| encre_du_cadre((100.0, 100.0, 8.0, 8.0), y))
        .max()
        .unwrap();
    assert!(grande >= 200, "le cadre d'une grande photo : {grande}");
    assert!(
        vignette < grande / 4,
        "le cadre d'une vignette de 8 px garde {vignette} d'encre contre {grande}"
    );
}

/// **Q18 — le libellé d'un cadre gris se tait s'il n'y tient pas** : il déborderait sur le canevas,
/// ou la texture le couperait au milieu d'un mot.
#[test]
fn q18_le_libelle_se_tait_s_il_ne_tient_pas_dans_son_cadre() {
    let (typo, theme) = (
        crate::typography::Typography::new(),
        crate::theme::Theme::dark(),
    );
    let texte = "La photo d'Aigle Émeraude, hors ligne";
    let (largeur, _) = typo.measure_text(texte, 12.0, crate::typography::Face::Regular);
    let dans = |taille: (f32, f32)| {
        let libelle = ornement::libelle(&typo, &theme, ((0.0, 0.0), taille), texte);
        libelle.map(|(at, _)| at)
    };
    assert_eq!(
        dans((largeur + 20.0, 40.0)),
        Some((10.0, 14.0)),
        "il tient : il s'écrit"
    );
    assert_eq!(dans((largeur + 19.0, 40.0)), None, "trop étroit");
    assert_eq!(dans((largeur + 20.0, 21.0)), None, "trop bas");
}
