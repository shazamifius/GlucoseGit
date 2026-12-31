//! **Ce qui a changé repart, et rien d'autre** (fiche 724) : dans la feuille de « Chercher », une lettre la renvoyait entière.

use super::*;
use crate::present::envoi::Envoi;
use std::ops::Range;
use std::time::Duration;

const ECRAN: u32 = 64;
const LISTE: [Range<u32>; 2] = [10..12, 40..43];

/// Une image de bruit posée sur tout l'écran ; puis la suivante, qui dit ne différer que par [`LISTE`] de la clé `depuis`.
/// Rend les deux images, et ce que l'écran montre à la fin.
fn la_suivante(depuis: &str) -> Option<(Pixmap, Pixmap, Vec<u8>)> {
    let (peripherique, file) = carte()?;
    let mut envoi = Envoi::nouveau(&peripherique, &file);
    let mut scene = SceneGpu::nouvelle(&peripherique, wgpu::TextureFormat::Rgba8Unorm);
    // Une feuille est bien plus grande qu'une cellule de l'atlas.
    scene.sans_atlas = true;
    let ecran = (ECRAN as f32, ECRAN as f32);
    let (avant, apres) = (bruit(ECRAN, ECRAN, 1), bruit(ECRAN, ECRAN, 2));
    let source = |cle: &Cle| {
        Some(match cle.nom() {
            Some("feuille@1") => Pixels::Pretes(avant.as_ref()),
            _ => Pixels::Reprises {
                vue: apres.as_ref(),
                depuis: depuis.into(),
                lignes: &LISTE,
            },
        })
    };
    let mut montre = Vec::new();
    for cle in ["feuille@1", "feuille@2"] {
        let demande = [APoser {
            saisie: true,
            gabarit: None,
            repli: None,
            cle: cle.into(),
            identite: "feuille".into(),
            pose: pose_de(0.0, 0.0, ecran.0, ecran.1),
        }];
        scene.ouvrir();
        let temps = (&demande[..], &[][..], Duration::ZERO);
        scene.assurer(&peripherique, &mut envoi, temps, &source);
        assert!(scene.connait(&demande[0].identite, &demande[0].cle));
        let retenues = scene.preparer(&peripherique, &file, ecran, &demande);
        let carte = (&peripherique, &file);
        montre = dessiner_la_scene(carte, &mut envoi, (&scene, &retenues), ECRAN);
    }
    Some((avant, apres, montre))
}

/// Les lignes de l'écran qui viennent de l'image d'après ; les autres sont celles d'avant.
fn d_apres((avant, apres, montre): &(Pixmap, Pixmap, Vec<u8>)) -> Vec<u32> {
    let rang = ECRAN as usize * 4;
    let ecart = |image: &Pixmap, y: u32| {
        let debut = y as usize * rang;
        let paires = montre[debut..][..rang]
            .iter()
            .zip(&image.data()[debut..][..rang]);
        paires.map(|(a, b)| a.abs_diff(*b)).max()
    };
    (0..ECRAN)
        .filter(|y| {
            let neuve = ecart(apres, *y) <= Some(1);
            assert!(neuve || ecart(avant, *y) <= Some(1), "la ligne {y}");
            neuve
        })
        .collect()
}

#[test]
fn reprise_724_seules_les_lignes_changees_repartent() {
    let Some(images) = la_suivante("feuille@1") else {
        crate::present::banc_gpu::sans_carte();
        return;
    };
    let voulues: Vec<u32> = LISTE.into_iter().flatten().collect();
    assert_eq!(d_apres(&images), voulues);
}

/// La carte tient une image plus ancienne : ces lignes ne suffisent pas, tout repart.
#[test]
fn reprise_724_une_image_sautee_renvoie_tout() {
    let Some(images) = la_suivante("feuille@0") else {
        crate::present::banc_gpu::sans_carte();
        return;
    };
    assert_eq!(d_apres(&images).len(), ECRAN as usize);
}
