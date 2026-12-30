//! **Une lueur creuse rend, au bit près, les pixels d'une lueur pleine** (fiches 653 et 703).
//!
//! La carte ne calcule plus la lueur sous son papier : elle dessine quatre rectangles autour d'un creux. L'épreuve des deux
//! voies n'y suffit pas, elle admet deux niveaux d'écart, et un filet mal couvert le long d'un bord en vaut parfois moins. Ici
//! la même carte dessine la même image deux fois, avec le creux puis sans lui, et les octets doivent être égaux.
//!
//! La seconde épreuve regarde la géométrie seule : un nuanceur témoin compte combien de fois chaque pixel est calculé.
//!
//! À rejouer par chaque moteur : `WGPU_BACKEND=vulkan`, puis `WGPU_BACKEND=gl`.

use super::*;
use crate::present::banc_gpu;
use crate::present::membranes_gpu::Membranes;
use crate::present::monde_gpu::{Tuile, Vue};
use crate::renderer::halo;
use glucose_core::membrane_forme::{Arrondi, Membrane};
use std::sync::Arc;
use tiny_skia::Pixmap;

const TAILLE: (u32, u32) = (512, 384);

/// Le nuanceur d'avant la fiche 653 : le creux est toujours vide, la lueur se calcule partout.
const PLEINE: (&str, &str) = (
    "creux(l.carte, l.reglage.w, 0.5, b)",
    "vec4<f32>(b.x, b.w, b.z, b.w)",
);

/// Le témoin : chaque passage sur un pixel le couvre à moitié de blanc. Un passage laisse 128, deux 191.
const TEMOIN: (&str, &str) = (
    "return vec4<f32>(l.couleur.rgb * a, a);",
    "return vec4<f32>(0.5);",
);

/// La lueur au repos d'un papier, à l'échelle `e` : celle que `halo_geometry` décrit.
fn lueur(papier: Arrondi, e: f32, teinte: (u8, u8, u8)) -> Lueur {
    let etale = halo::HALO_SPREAD * e;
    let boite = halo::HaloBox {
        left: papier.gauche - etale,
        top: papier.haut - etale,
        right: papier.droite + etale,
        bottom: papier.bas + etale,
        sigma: halo::HALO_BLUR / 2.0 * e,
        carte: Some(papier),
    };
    Lueur::de(boite, teinte, halo::HALO_ALPHA)
}

/// Une image : ses lueurs, à l'écran ou dans le monde vu par `vue`, puis ce qui se pose dessus.
struct Image {
    nom: &'static str,
    lueurs: Vec<Lueur>,
    vue: Option<Vue>,
    dessus: Vec<Membrane>,
}

fn image(nom: &'static str, papiers: &[Arrondi], e: f32) -> Image {
    let teintes = [(96, 165, 250), (250, 96, 96), (255, 255, 255)];
    let lueurs = (papiers.iter().zip(teintes.iter().cycle()))
        .map(|(papier, teinte)| lueur(*papier, e, *teinte))
        .collect();
    Image {
        nom,
        lueurs,
        vue: None,
        dessus: Vec::new(),
    }
}

/// Dessine l'image par la carte, sur ce fond, le nuanceur des lueurs récrit s'il le faut.
fn dessiner(image: &Image, fond: wgpu::Color, recrit: Option<(&str, &str)>) -> Option<Pixmap> {
    let (peripherique, file) = banc_gpu::carte()?;
    let nuanceur = recrit.map_or_else(
        || NUANCEUR.to_string(),
        |(avant, apres)| {
            assert_eq!(NUANCEUR.matches(avant).count(), 1, "introuvable : {avant}");
            NUANCEUR.replace(avant, apres)
        },
    );
    let mut lueurs = Lueurs::nouvelles(&peripherique, banc_gpu::FORMAT);
    let pipeline = |entree| {
        let d = &lueurs.disposition;
        Lueurs::pipeline(
            &peripherique,
            banc_gpu::FORMAT,
            d,
            (nuanceur.as_str(), entree),
        )
    };
    let (a_l_ecran, du_monde) = (pipeline("vs"), pipeline("vs_monde"));
    (lueurs.pipeline, lueurs.pipeline_monde) = (a_l_ecran, du_monde);

    let ecran = (TAILLE.0 as f32, TAILLE.1 as f32);
    let mut monde = Monde::default();
    if let Some(vue) = image.vue {
        monde.vue = vue;
        monde.tuiles.push(Tuile {
            rang: 0,
            origine: (0.0, 0.0),
            version: 1,
            elements: Arc::new(image.lueurs.clone()),
            cles: Arc::new((0..image.lueurs.len() as u32).collect()),
        });
        lueurs.preparer(&peripherique, &file, ecran, &[]);
        lueurs.preparer_le_monde((&peripherique, &file), ecran, &monde);
    } else {
        lueurs.preparer(&peripherique, &file, ecran, &image.lueurs);
    }
    let mut dessus = Membranes::nouvelles(&peripherique, banc_gpu::FORMAT);
    dessus.preparer(&peripherique, &file, ecran, (&image.dessus, &[]));

    let cible = banc_gpu::cible(&peripherique, TAILLE);
    let vue = cible.create_view(&Default::default());
    let mut encodeur = peripherique.create_command_encoder(&Default::default());
    banc_gpu::passe(&mut encodeur, &vue, fond, |p| {
        if image.vue.is_some() {
            lueurs.poser_le_monde(p);
        } else {
            lueurs.poser(p);
        }
        dessus.poser_le_sol(p);
    });
    file.submit(Some(encodeur.finish()));
    banc_gpu::relire(&peripherique, &file, &cible, TAILLE)
}

/// Les papiers qu'une image peut porter. Les bords tombent entre deux pixels, au tiers, à la moitié, ou juste dessus.
fn images() -> Vec<Image> {
    let papier = Arrondi::nouveau;
    let ordinaire = papier(120.3, 110.6, 240.0, 160.0, 32.0);
    let mut sous_des_choses = image("sous un papier translucide et une photo", &[ordinaire], 1.0);
    // Le papier à moitié transparent, sur la même forme, puis une photo opaque à cheval sur son bord.
    let photo = papier(300.2, 60.4, 140.0, 130.0, 0.0);
    sous_des_choses.dessus = vec![
        Membrane::plein(ordinaire, [0.12, 0.12, 0.14], 0.5),
        Membrane::plein(photo, [0.7, 0.5, 0.2], 1.0),
    ];
    let mut toutes = vec![
        image("ordinaire", &[ordinaire], 1.0),
        image(
            "coins droits",
            &[papier(120.3, 110.6, 240.0, 160.0, 0.0)],
            1.0,
        ),
        image(
            "au milieu d'un pixel",
            &[papier(120.5, 110.5, 240.0, 160.0, 0.0)],
            1.0,
        ),
        image(
            "sur la grille",
            &[papier(120.0, 110.0, 240.0, 160.0, 12.0)],
            1.0,
        ),
        image("tres petit", &[papier(200.3, 150.6, 3.2, 1.7, 0.4)], 0.02),
        image(
            "moins d'un pixel",
            &[papier(200.3, 150.6, 0.6, 0.4, 0.2)],
            0.01,
        ),
        image(
            "a moitie hors de l'ecran",
            &[papier(-200.4, -150.7, 520.0, 360.0, 32.0)],
            1.0,
        ),
        image(
            "trois qui se recouvrent",
            &[
                ordinaire,
                papier(200.7, 170.2, 220.0, 150.0, 32.0),
                papier(60.1, 200.9, 180.0, 90.0, 32.0),
            ],
            1.0,
        ),
        sous_des_choses,
    ];
    // Le monde : les bords passent à l'écran dans le nuanceur, de loin puis de près.
    for (nom, echelle, decalage) in [
        ("le monde, de loin", 0.37, (87.3, 61.7)),
        ("le monde, de pres", 2.75, (-240.6, -190.2)),
    ] {
        let papiers = [ordinaire, papier(200.7, 170.2, 220.0, 150.0, 0.0)];
        let mut du_monde = image(nom, &papiers, 1.0);
        du_monde.vue = Some(Vue { echelle, decalage });
        toutes.push(du_monde);
    }
    toutes
}

/// **Avec le creux ou sans lui, les mêmes octets** : aucun filet le long d'un papier, même d'un seul niveau.
#[test]
fn test_703_une_lueur_creuse_rend_les_memes_octets() {
    // Un fond de couleur : une lueur blanche, bleue ou rouge le change partout où elle se voit.
    let fond = wgpu::Color {
        r: 0.2,
        g: 0.35,
        b: 0.5,
        a: 1.0,
    };
    for image in images() {
        let Some(creuse) = dessiner(&image, fond, None) else {
            banc_gpu::sans_carte();
            return;
        };
        let pleine = dessiner(&image, fond, Some(PLEINE)).expect("la même carte");
        let faux = banc_gpu::canaux_hors_tolerance(&pleine, &creuse, 0);
        let pire = banc_gpu::pire_ecart(&pleine, &creuse);
        assert_eq!(faux, 0, "{} : {faux} canaux, {pire} niveaux", image.nom);
        // Deux images sans lueur seraient égales aussi.
        if !image.nom.contains("petit") && !image.nom.contains("moins") {
            let coin = pleine.pixel(TAILLE.0 - 1, TAILLE.1 - 1);
            let vus = pleine.pixels().iter().filter(|p| Some(**p) != coin).count();
            assert!(vus > 5_000, "{} : {vus} pixels de lueur", image.nom);
        }
    }
}

/// **Chaque pixel que la lueur peut toucher est calculé une fois, et le dessous du papier ne l'est pas.** Un pixel à moins
/// d'un demi du bord laisse passer un peu de lueur : s'il manquait, ce serait le filet noir.
#[test]
fn test_703_le_dessous_du_papier_ne_se_calcule_pas() {
    let seules = |i: &Image| i.vue.is_none() && i.dessus.is_empty() && i.lueurs.len() == 1;
    for image in images().iter().filter(|i| seules(i)) {
        let Some(vue) = dessiner(image, wgpu::Color::BLACK, Some(TEMOIN)) else {
            banc_gpu::sans_carte();
            return;
        };
        let l = image.lueurs[0];
        let [gauche, haut, droite, bas] = l.carte;
        let papier = Arrondi {
            gauche,
            haut,
            droite,
            bas,
            rayon: l.rayon,
        };
        let (mut dessous, mut epargnes) = (0, 0);
        for (rang, pixel) in vue.pixels().iter().enumerate() {
            let (x, y) = (rang as u32 % TAILLE.0, rang as u32 / TAILLE.0);
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            // Le bord de l'enveloppe peut tomber sur un centre de pixel : on reste un demi en deçà.
            let p = l.portee - 0.5;
            let touche = x > l.gauche - p && x < l.droite + p && y > l.haut - p && y < l.bas + p;
            if !touche {
                continue;
            }
            let (vu, d) = (pixel.red(), papier.distance(x, y));
            assert!(vu < 160, "{} : ({x}, {y}) calcule deux fois", image.nom);
            assert!(vu > 96 || d <= -0.5, "{} : filet en ({x}, {y})", image.nom);
            dessous += usize::from(d <= -0.5);
            epargnes += usize::from(vu == 0);
        }
        // Le creux est un rectangle : il laisse les coins ronds, et prend plus des trois quarts du reste.
        assert!(
            dessous < 100 || epargnes * 4 > dessous * 3,
            "{} : {epargnes} pixels epargnes sur {dessous} sous le papier",
            image.nom
        );
    }
}
