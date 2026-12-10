//! **Le monde dans un tampon qui dure** : ce que la carte rend d'une tuile — formes locales, caméra
//! en uniforme — est ce qu'elle rendait des mêmes formes cuites à l'écran ; ne dépend pas de la
//! distance à l'origine du monde ; et un défilement n'écrit plus une forme.

use super::*;
use crate::present::banc_gpu;
use crate::present::formes_gpu::{Formes, Genre, Suite, Tranche, PARTOUT};
use crate::present::monde_gpu::Vue;
use glucose_core::membrane_forme::Arrondi;
use std::sync::Arc;
use tiny_skia::Pixmap;

const TAILLE: (u32, u32) = (320, 200);

fn barre(forme: Arrondi, couleur: [f32; 4]) -> Primitive {
    Primitive {
        genre: Genre::Arrondi { forme, demi: 0.0 },
        couleur,
        rogne: PARTOUT,
    }
}

/// Une tuile de quelques barres et d'une brume, en unités locales à son origine.
fn la_tuile(rang: u32, origine: (f64, f64), version: u64) -> Tuile {
    let primitives = vec![
        barre(
            Arrondi::nouveau(0.0, 0.0, 900.0, 520.0, 40.0),
            [0.05, 0.05, 0.06, 1.0],
        ),
        barre(
            Arrondi::nouveau(60.0, 70.0, 640.0, 14.0, 0.0),
            [0.4, 0.4, 0.4, 0.6],
        ),
        barre(
            Arrondi::nouveau(60.0, 120.0, 410.0, 14.0, 0.0),
            [0.4, 0.4, 0.4, 0.5],
        ),
        barre(
            Arrondi::nouveau(60.0, 170.0, 520.0, 14.0, 0.0),
            [0.7, 0.7, 0.2, 0.4],
        ),
        barre(
            Arrondi::nouveau(700.0, 300.0, 30.0, 30.0, 15.0),
            [0.3, 0.8, 0.8, 0.7],
        ),
    ];
    // Un nœud par tuile, dans l'ordre des tuiles : l'ordre du tableau.
    let cles = Arc::new(vec![rang; primitives.len()]);
    Tuile {
        rang,
        origine,
        version,
        elements: Arc::new(primitives),
        cles,
    }
}

/// Ce que la carte rend de ces images de formes, dans l'ordre : la dernière est relue.
fn rendre(images: &[(Option<&Formes>, Option<&Monde>)]) -> Option<Pixmap> {
    let (peripherique, file) = banc_gpu::carte()?;
    let mut passe_formes = FormesGpu::nouvelles(&peripherique, banc_gpu::FORMAT);
    let ecran = (TAILLE.0 as f32, TAILLE.1 as f32);
    let cible = banc_gpu::cible(&peripherique, TAILLE);
    let vue = cible.create_view(&Default::default());
    let mut image = None;
    for (formes, monde) in images {
        let vide = Formes::default();
        passe_formes.preparer((&peripherique, &file), ecran, formes.unwrap_or(&vide));
        if let Some(m) = monde {
            passe_formes.preparer_le_monde((&peripherique, &file), m);
        }
        let mut encodeur = peripherique.create_command_encoder(&Default::default());
        banc_gpu::passe(&mut encodeur, &vue, wgpu::Color::BLACK, |p| {
            if let Some(f) = formes {
                for s in 0..f.suites.len() {
                    passe_formes.poser(p, s);
                }
            }
            passe_formes.poser_le_monde(p);
        });
        file.submit(Some(encodeur.finish()));
        image = banc_gpu::relire(&peripherique, &file, &cible, TAILLE);
    }
    image
}

/// Les mêmes primitives, cuites à l'écran : échelle `e`, coin de la tuile en `(x, y)`.
fn cuites(tuile: &Tuile, e: f32, (x, y): (f32, f32)) -> Formes {
    let primitives: Vec<Primitive> = tuile
        .elements
        .iter()
        .map(|p| {
            let Genre::Arrondi { forme, demi } = &p.genre else {
                unreachable!()
            };
            let f = Arrondi::nouveau(
                x + forme.gauche * e,
                y + forme.haut * e,
                (forme.droite - forme.gauche) * e,
                (forme.bas - forme.haut) * e,
                forme.rayon * e,
            );
            Primitive {
                genre: Genre::Arrondi {
                    forme: f,
                    demi: *demi * e,
                },
                ..p.clone()
            }
        })
        .collect();
    let n = primitives.len();
    Formes {
        primitives,
        suites: vec![Suite {
            tranche: Tranche::Cartes,
            avant: 0,
            primitives: 0..n,
            tient_la_place: false,
        }],
    }
}

fn monde(echelle: f64, decalage: (f64, f64), tuiles: Vec<Tuile>) -> Monde {
    Monde {
        vue: Vue { echelle, decalage },
        tuiles,
    }
}

/// **La tuile rendue par la carte est la tuile cuite à l'écran** : mêmes pixels, à un niveau près
/// (les arrondis des deux chemins diffèrent ; aucune borne n'est choisie).
#[test]
fn test_le_monde_rendu_est_le_monde_cuit() {
    let (e, origine, vue) = (0.2, (3000.0, 2000.0), (-500.0, -350.0));
    let tuile = la_tuile(0, origine, 1);
    let m = monde(e, vue, vec![tuile.clone()]);
    let coin = (
        (origine.0 * e + vue.0) as f32,
        (origine.1 * e + vue.1) as f32,
    );
    let cuit = cuites(&tuile, e as f32, coin);
    let (Some(a), Some(b)) = (rendre(&[(None, Some(&m))]), rendre(&[(Some(&cuit), None)])) else {
        banc_gpu::sans_carte();
        return;
    };
    let pire = banc_gpu::pire_ecart(&a, &b);
    assert!(pire <= 1, "le monde s'écarte du cuit de {pire} niveaux");
    assert!(
        a.pixels().iter().any(|p| p.red() > 20),
        "la tuile ne montre rien"
    );
}

/// **La distance à l'origine du monde ne pèse plus** : la même tuile à 0 et à 10⁶ unités, la caméra
/// à son côté, au zoom maximal — l'image est la même au bit près (mêmes nombres locaux, même
/// décalage).
#[test]
fn test_la_distance_a_l_origine_ne_change_pas_un_bit() {
    let e = 8.0;
    let vue_pres = |origine: (f64, f64)| {
        // La caméra regarde le coin de la tuile : son décalage écran est le même.
        monde(
            e,
            (-origine.0 * e + 20.0, -origine.1 * e + 30.0),
            vec![la_tuile(0, origine, 1)],
        )
    };
    let (m0, m1) = (vue_pres((0.0, 0.0)), vue_pres((1.0e6, -1.0e6)));
    let (Some(a), Some(b)) = (rendre(&[(None, Some(&m0))]), rendre(&[(None, Some(&m1))])) else {
        banc_gpu::sans_carte();
        return;
    };
    assert_eq!(
        banc_gpu::pire_ecart(&a, &b),
        0,
        "la distance change l'image"
    );
}

/// **Un défilement n'écrit plus une forme** : la tuile garde ses instances ; seule la table change
/// — et l'image suit la caméra.
#[test]
fn test_un_defilement_n_ecrit_pas_les_formes() {
    let Some((peripherique, file)) = banc_gpu::carte() else {
        banc_gpu::sans_carte();
        return;
    };
    let mut f = FormesGpu::nouvelles(&peripherique, banc_gpu::FORMAT);
    let tuile = la_tuile(0, (0.0, 0.0), 7);
    f.preparer((&peripherique, &file), (320.0, 200.0), &Formes::default());
    f.preparer_le_monde(
        (&peripherique, &file),
        &monde(0.3, (10.0, 10.0), vec![tuile.clone()]),
    );
    let reference = f.monde.reserve.etat();
    let ecrites = f.monde.reserve.ecrites();
    for k in 1..20 {
        let d = f64::from(k) * 1.7;
        f.preparer_le_monde(
            (&peripherique, &file),
            &monde(0.3, (10.0 - d, 10.0 + d), vec![tuile.clone()]),
        );
        assert_eq!(
            f.monde.reserve.etat(),
            reference,
            "un défilement a écrit des formes"
        );
        assert_eq!(
            f.monde.reserve.ecrites(),
            ecrites,
            "un défilement a récrit une tuile sur la carte"
        );
    }
    // Une version nouvelle les réécrit.
    let neuve = Tuile {
        version: 8,
        ..tuile
    };
    f.preparer_le_monde(
        (&peripherique, &file),
        &monde(0.3, (10.0, 10.0), vec![neuve]),
    );
    assert_eq!(
        f.monde.reserve.etat().1[&0].0,
        8,
        "une tuile changée n'a pas été réécrite"
    );
}

/// Une tuile d'une seule barre, au même endroit que sa voisine, et le rang de son nœud.
fn la_barre(rang: u32, noeud: u32, couleur: [f32; 4]) -> Tuile {
    Tuile {
        rang,
        origine: (0.0, 0.0),
        version: 1,
        elements: Arc::new(vec![barre(
            Arrondi::nouveau(40.0, 40.0, 120.0, 80.0, 0.0),
            couleur,
        )]),
        cles: Arc::new(vec![noeud]),
    }
}

/// **L'ordre de dessin est celui du tableau, quel que soit l'ordre des tuiles** (fiche 305) : deux
/// barres translucides qui se recouvrent, dans deux tuiles ; la première tuile porte le nœud le
/// plus tardif. La carte rend ce que le chemin de l'écran rend, les mêmes barres dans l'ordre du
/// tableau — et l'ordre inverse donne une autre image (l'épreuve n'est pas aveugle).
#[test]
fn test_305_le_monde_se_dessine_dans_l_ordre_du_tableau() {
    let (vert, rouge) = ([0.0, 0.5, 0.0, 0.5], [0.5, 0.0, 0.0, 0.5]);
    // Le tableau : vert d'abord (nœud 0), rouge ensuite (nœud 1) ; les tuiles : rouge en premier.
    let m = monde(
        1.0,
        (0.0, 0.0),
        vec![la_barre(0, 1, rouge), la_barre(1, 0, vert)],
    );
    let a_l_envers = monde(
        1.0,
        (0.0, 0.0),
        vec![la_barre(0, 0, rouge), la_barre(1, 1, vert)],
    );
    let ordonnees = |couleurs: [[f32; 4]; 2]| {
        let primitives: Vec<Primitive> = couleurs
            .iter()
            .map(|c| barre(Arrondi::nouveau(40.0, 40.0, 120.0, 80.0, 0.0), *c))
            .collect();
        Formes {
            primitives,
            suites: vec![Suite {
                tranche: Tranche::Cartes,
                avant: 0,
                primitives: 0..2,
                tient_la_place: false,
            }],
        }
    };
    let (vert_puis_rouge, rouge_puis_vert) = (ordonnees([vert, rouge]), ordonnees([rouge, vert]));
    let (Some(a), Some(b), Some(c), Some(d)) = (
        rendre(&[(None, Some(&m))]),
        rendre(&[(Some(&vert_puis_rouge), None)]),
        rendre(&[(None, Some(&a_l_envers))]),
        rendre(&[(Some(&rouge_puis_vert), None)]),
    ) else {
        banc_gpu::sans_carte();
        return;
    };
    assert!(
        banc_gpu::pire_ecart(&a, &b) <= 1,
        "le monde n'est pas dans l'ordre du tableau"
    );
    assert!(
        banc_gpu::pire_ecart(&c, &d) <= 1,
        "l'ordre inverse se tient aussi"
    );
    assert!(
        banc_gpu::pire_ecart(&a, &c) > 10,
        "les deux ordres donnent la même image : l'épreuve est aveugle"
    );
}
