//! Ce que garantissent la vignette et l'étoile d'une ligne : leur place, leur cible, leur dessin.

use super::super::{dessiner, placer, reponse_sous, Precision, Question};
use super::*;
use crate::typography::Typography;

/// Un téléphone : 360 × 800 points à 200 %.
const TELEPHONE: (f32, f32) = (720.0, 1600.0);

/// La liste d'un seul document, puis « Annuler ».
fn liste(tuile: Tuile) -> Question {
    let precision = Precision {
        texte: "il y a 2 j".into(),
        introuvable: false,
        eclats: Vec::new(),
        rails: Vec::new(),
        groupe: None,
        dessous: false,
        tuile: Some(tuile),
    };
    Question {
        choix: vec![
            ("Carnet".into(), Reponse::Choix(0)),
            ("Annuler".into(), Reponse::Annuler),
        ],
        precisions: vec![(Reponse::Choix(0), precision)],
        ..Default::default()
    }
}

fn rouge() -> Image {
    let c = cote(2.0);
    let mut pixels = Pixmap::new(c, c).expect("une image");
    pixels.fill(Color::from_rgba8(220, 20, 20, 255));
    Image::nouvelle(pixels)
}

/// La liste dessinée sur ce téléphone, et la rangée de son document.
fn rendue(tuile: Tuile) -> (Pixmap, Rangee) {
    let (typo, theme) = (Typography::new(), Theme::default());
    let p = placer(&liste(tuile), &typo, TELEPHONE, 2.0);
    let mut pixmap = Pixmap::new(720, 1600).expect("un écran");
    dessiner(&mut pixmap.as_mut(), &p, (&typo, &theme), (-1.0, -1.0), 2.0);
    (pixmap, p.boutons[0].0)
}

/// **L'étoile est la cible d'un doigt**, 48 points de côté ; le reste de la ligne ouvre le document,
/// et une réponse sans étoile répond jusqu'à son bord.
#[test]
fn recents_3_l_etoile_est_la_cible_d_un_doigt() {
    let p = placer(&liste(Tuile::default()), &Typography::new(), TELEPHONE, 2.0);
    let (x, y, w, h) = p.boutons[0].0;
    assert!(h >= 96.0);
    let sous = |px: f32| reponse_sous(&p, px, y + h / 2.0);
    assert_eq!(sous(x + w - 1.0), Some(Reponse::Epingler(0)));
    assert_eq!(sous(x + w - 95.0), Some(Reponse::Epingler(0)));
    assert_eq!(sous(x + w - 97.0), Some(Reponse::Choix(0)));
    assert_eq!(sous(x + 20.0), Some(Reponse::Choix(0)), "la vignette aussi");
    let (x, y, w, h) = p.boutons[1].0;
    assert_eq!(
        reponse_sous(&p, x + w - 1.0, y + h / 2.0),
        Some(Reponse::Annuler)
    );
}

/// **La vignette se pose à gauche, et sans elle rien ne bouge** : hors de sa case, la ligne est la
/// même au pixel près.
#[test]
fn recents_3_sans_vignette_la_ligne_reste_alignee() {
    let (sans, rangee) = rendue(Tuile::default());
    let avec = Tuile {
        image: Some(rouge()),
        epinglee: false,
    };
    let (avec, _) = rendue(avec);
    let (x, y, cote, _) = case_de_l_image(rangee);
    let centre = |p: &Pixmap| {
        p.pixel((x + cote / 2.0) as u32, (y + cote / 2.0) as u32)
            .expect("dedans")
            .demultiply()
    };
    assert_eq!(centre(&avec).red(), 220, "la vignette se voit");
    assert_ne!(centre(&sans).red(), 220);
    let apres = (x + cote).ceil() as u32 + 1;
    let (haut, bas) = (rangee.1 as u32, (rangee.1 + rangee.3) as u32);
    for py in haut..bas {
        for px in apres..(rangee.0 + rangee.2) as u32 {
            assert_eq!(sans.pixel(px, py), avec.pixel(px, py), "({px}, {py})");
        }
    }
}

/// **L'étoile dit si le document est épinglé** : pleine, ou au trait.
#[test]
fn recents_3_l_etoile_pleine_dit_l_epingle() {
    let coeur = |epinglee| {
        let (p, rangee) = rendue(Tuile {
            image: None,
            epinglee,
        });
        let (x, y, w, h) = case_de_l_etoile(rangee);
        p.pixel((x + w / 2.0) as u32, (y + h / 2.0) as u32)
    };
    assert_ne!(coeur(true), coeur(false));
}

/// Le texte tient entre la vignette et l'étoile, sa marge gardée de chaque côté.
#[test]
fn recents_3_le_texte_tient_entre_les_deux() {
    let rangee = (32.0, 0.0, 656.0, 96.0);
    let marge = 40.0;
    let (x, _, w, _) = reserver(rangee, Some(&Tuile::default()), marge);
    let (ix, _, cote, _) = case_de_l_image(rangee);
    assert!(x + marge > ix + cote, "après la vignette");
    let etoile = case_de_l_etoile(rangee).0;
    assert!((x + w - marge - etoile).abs() < 0.01, "avant l'étoile");
    assert_eq!(reserver(rangee, None, marge), rangee);
}
