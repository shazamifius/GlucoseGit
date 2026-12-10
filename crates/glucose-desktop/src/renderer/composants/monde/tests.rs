//! 🐞 53 : ce que la tuile relève, à l'échelle 1 et en unités locales, **est** ce que l'ancien chemin
//! relevait à l'écran — une fois multiplié par l'échelle et décalé : `écran = local × échelle +
//! (origine × échelle + vue)`. Sans la carte graphique : les nombres seuls.

use super::*;
use crate::renderer::Renderer;
use glucose_core::types::Viewport;

const TEXTE: &str = "Un texte assez long pour courir sur plusieurs lignes, dont une **grasse**, \
et un second paragraphe.\n\n- une puce\n- une autre puce\n\nFin.";

fn carte() -> Contenu {
    Contenu::Carte {
        origine: (3_217.0, 2_411.0),
        taille: (260.0, 120.0),
        corps: TEXTE.to_string(),
        teinte: (96, 165, 250),
        fond: crate::renderer::card::papier(&Renderer::new().kit().theme.clone()),
        eclaires: None,
        edition: None,
    }
}

/// Les arrondis d'un relevé : leurs cinq nombres, et leur couleur.
fn arrondis(ps: &[Primitive]) -> Vec<([f32; 5], [f32; 4])> {
    ps.iter()
        .filter_map(|p| match &p.genre {
            Genre::Arrondi { forme, .. } => Some((
                [
                    forme.gauche,
                    forme.haut,
                    forme.droite,
                    forme.bas,
                    forme.rayon,
                ],
                p.couleur,
            )),
            _ => None,
        })
        .collect()
}

fn releve_a(ctx: Pass<'_>, contenu: &Contenu, ecran: (f32, f32)) -> Vec<Primitive> {
    let mut releve = Releve::nouveau(ecran);
    carte_en_gris(&ctx, contenu.carte().expect("une carte"), &mut releve);
    releve.primitives
}

/// L'ancien chemin : la vue de l'écran, à l'échelle `e`.
fn ancien(kit: PaintKit<'_>, vp: Viewport, contenu: &Contenu) -> Vec<Primitive> {
    let echelle = WorldScale::new(vp.scale, 1.0);
    let ctx = Pass {
        vp,
        scale: echelle,
        clip: Clip::nouveau((1.0e7, 1.0e7), -1.0e7, echelle),
        ..passe_locale(kit, (0.0, 0.0))
    };
    releve_a(ctx, contenu, (1.0e7, 1.0e7))
}

/// **La tuile × l'échelle = l'ancien chemin**, à plusieurs échelles du gris et loin de l'origine, à
/// un quart de pixel près (mesuré : 0,19 au plus, sur le cadre de la carte, que l'ancien chemin
/// cale sur la grille des pixels).
#[test]
fn test_53_la_tuile_a_l_echelle_est_le_releve_a_l_ecran() {
    let contenu = carte();
    let origine = (3_000.0, 2_000.0);
    let renderer = Renderer::new();
    let kit = renderer.kit();
    let local = arrondis(&releve_a(
        passe_locale(kit, origine),
        &contenu,
        (SANS_BORNE, SANS_BORNE),
    ));
    assert!(
        local.len() > 3,
        "le témoin doit porter des formes : {}",
        local.len()
    );
    for e in [0.03, 0.08, 0.15, 0.3] {
        let vue = (20.5, 10.25);
        let ancien = arrondis(&ancien(
            kit,
            Viewport {
                scale: e,
                x: vue.0,
                y: vue.1,
            },
            &contenu,
        ));
        assert_eq!(ancien.len(), local.len(), "à {e} : même nombre de formes");
        let (dx, dy) = (origine.0 * e + vue.0, origine.1 * e + vue.1);
        for (i, ((l, cl), (a, ca))) in local.iter().zip(&ancien).enumerate() {
            let attendu = [
                (f64::from(l[0]) * e + dx) as f32,
                (f64::from(l[1]) * e + dy) as f32,
                (f64::from(l[2]) * e + dx) as f32,
                (f64::from(l[3]) * e + dy) as f32,
                (f64::from(l[4]) * e) as f32,
            ];
            for k in 0..5 {
                assert!(
                    (attendu[k] - a[k]).abs() <= 0.25,
                    "à {e}, forme {i}, champ {k} : tuile {} contre ancien {}",
                    attendu[k],
                    a[k]
                );
            }
            assert_eq!(cl, ca, "à {e}, forme {i} : la couleur");
        }
    }
}
