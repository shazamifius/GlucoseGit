//! **La loi des essais s'écrit deux fois** : le processeur et la carte graphique rendent la même image.

use super::*;
use crate::essais::grain::{Grain, Sorte};
use crate::essais::teinte::Teinte;
use crate::present::banc_gpu;
use crate::renderer::essais::grain::Reglage;
use crate::renderer::essais::{peindre, Fenetre, Loi};
use glucose_core::membrane_forme::Arrondi;
use tiny_skia::Pixmap;

const TAILLE: (u32, u32) = (640, 420);
const FOND: f32 = 13.0 / 255.0;

fn autour(loi: Loi, unite: f32, choix: Grain) -> Lumiere {
    Lumiere {
        carte: Arrondi::nouveau(210.3, 170.7, 244.0 * unite, 52.0 * unite, 32.0 * unite),
        unite,
        grain: Reglage::pour(choix, unite),
        fond: [FOND; 3],
        loi,
    }
}

fn les_lois(unite: f32, choix: Grain) -> [Lumiere; 3] {
    let coins = [
        [1.0, 0.05, 0.3, 1.0],
        [0.2, 0.5, 1.0, 0.8],
        [0.0, 0.9, 0.6, 0.2],
        [0.6, 0.3, 1.0, 1.0],
    ];
    [
        autour(
            Loi::Fenetre(Box::new(Fenetre::derriere((244.0, 52.0)))),
            unite,
            choix,
        ),
        autour(Loi::Tube(coins), unite, choix),
        autour(
            Loi::Trace {
                force: 0.8,
                flou: 40.0,
            },
            unite,
            choix,
        ),
    ]
}

fn par_la_carte(lumieres: &[Lumiere]) -> Option<Pixmap> {
    let (peripherique, file) = banc_gpu::carte()?;
    let mut passe = EssaisGpu::nouveaux(banc_gpu::FORMAT);
    let ecran = (TAILLE.0 as f32, TAILLE.1 as f32);
    passe.preparer((&peripherique, &file), ecran, lumieres);
    let cible = banc_gpu::cible(&peripherique, TAILLE);
    let vue = cible.create_view(&Default::default());
    let mut encodeur = peripherique.create_command_encoder(&Default::default());
    let f = f64::from(lumieres[0].fond[0]);
    let fond = wgpu::Color {
        r: f,
        g: f,
        b: f,
        a: 1.0,
    };
    banc_gpu::passe(&mut encodeur, &vue, fond, |p| {
        passe.poser_les_traces(p);
        passe.poser(p);
    });
    file.submit(Some(encodeur.finish()));
    banc_gpu::relire(&peripherique, &file, &cible, TAILLE)
}

fn par_le_processeur(lumieres: &[Lumiere]) -> Pixmap {
    let mut p = Pixmap::new(TAILLE.0, TAILLE.1).expect("un pixmap");
    let f = (lumieres[0].fond[0] * 255.0).round() as u8;
    p.fill(tiny_skia::Color::from_rgba8(f, f, f, 255));
    peindre(&mut p.as_mut(), lumieres, None);
    p
}

/// Les mêmes pixels des deux côtés, grain compris, à trois niveaux près ; et la lumière est là.
#[test]
fn essais_715_les_deux_voies_rendent_la_meme_image() {
    let grains = Sorte::TOUTES.into_iter().map(|sorte| Grain {
        sorte,
        ..Default::default()
    });
    for (unite, choix) in [1.0, 0.37, 1.6, 2.9].into_iter().zip(grains) {
        for lumiere in les_lois(unite, choix) {
            let lumieres = [lumiere];
            let processeur = par_le_processeur(&lumieres);
            let vifs = processeur.pixels().iter().filter(|p| p.red() > 60);
            assert!(vifs.count() > 500, "elle éclaire");
            let Some(carte) = par_la_carte(&lumieres) else {
                return banc_gpu::sans_carte();
            };
            let hors = banc_gpu::canaux_hors_tolerance(&processeur, &carte, 3);
            assert_eq!(hors, 0, "à {unite}, {:?}", lumieres[0].loi);
        }
    }
}

/// **La fenêtre d'une seule couleur** : les mêmes pixels des deux côtés, et ce ne sont pas ceux du prisme.
#[test]
fn essais_731_les_deux_voies_s_accordent_sur_la_couleur() {
    let grain = Grain::default();
    let [prisme, ..] = les_lois(1.6, grain).map(|l| par_le_processeur(&[l]));
    for teinte in [Teinte::Une, Teinte::Blanche] {
        let fenetre = Fenetre::derriere((244.0, 52.0)).de_teinte(teinte, || Some((255, 13, 75)));
        let lumieres = [autour(Loi::Fenetre(Box::new(fenetre)), 1.6, grain)];
        let processeur = par_le_processeur(&lumieres);
        let autres = banc_gpu::canaux_hors_tolerance(&processeur, &prisme, 20);
        assert!(autres > 5000, "{teinte:?} ressemble au prisme : {autres}");
        let Some(carte) = par_la_carte(&lumieres) else {
            return banc_gpu::sans_carte();
        };
        let hors = banc_gpu::canaux_hors_tolerance(&processeur, &carte, 3);
        assert_eq!(hors, 0, "{teinte:?}");
    }
}

/// **La trace, sur une feuille claire aussi** : les mêmes pixels des deux côtés.
#[test]
fn essais_726_les_deux_voies_s_accordent_sur_le_papier_clair() {
    let [_, _, mut trace] = les_lois(1.6, Grain::default());
    trace.fond = [240.0 / 255.0; 3];
    let lumieres = [trace];
    let processeur = par_le_processeur(&lumieres);
    let Some(carte) = par_la_carte(&lumieres) else {
        return banc_gpu::sans_carte();
    };
    let hors = banc_gpu::canaux_hors_tolerance(&processeur, &carte, 3);
    assert_eq!(hors, 0);
    let retenus = processeur.pixels().iter().filter(|p| p.red() < 220);
    assert!(retenus.count() > 500, "elle se voit");
}

/// **Rien d'allumé, rien ne naît** : ni nuanceur, ni tampon.
#[test]
fn essais_715_eteints_ils_ne_coutent_rien() {
    let Some(cible) = banc_gpu::carte() else {
        return banc_gpu::sans_carte();
    };
    let mut passe = EssaisGpu::nouveaux(banc_gpu::FORMAT);
    passe.preparer((&cible.0, &cible.1), (640.0, 420.0), &[]);
    assert!(passe.outils.is_none());
}
