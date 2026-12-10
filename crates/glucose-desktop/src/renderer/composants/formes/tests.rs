//! 🐞 84 : **aucun texte ne reste sans rien**, à aucune image — ni sa texture, ni les barres qui
//! tiennent sa place. Un nombre, pas une durée : une carte graphique simulée qui ne téléverse que
//! trois textures neuves par image, devant un zoom, l'entrée d'un vol vers le focus et le retour
//! d'un onglet.

use super::*;
use crate::renderer::{Regard, Renderer};
use glucose_core::types::Viewport;
use std::collections::HashSet;

/// Trois textures neuves par image : moins que ce qu'un vol fait entrer à l'écran.
const BUDGET: usize = 3;

/// **La carte graphique, simulée** comme `SceneGpu` la tient : ce qui a servi à une image reste
/// à la suivante (`fermer`), le reste s'oublie ; `posees`, les noms posés à la dernière image.
#[derive(Default)]
struct Carte {
    tenues: HashSet<String>,
    posees: HashSet<u64>,
}

impl Carte {
    /// Une image : téléverse au plus [`BUDGET`] textures demandées, pose ce qu'elle tient, et
    /// rend le nombre de textes restés sans rien (`demandes` : le nom et « a ses barres »).
    fn une_image(&mut self, demandes: &[(String, bool)]) -> (usize, usize) {
        let mut neuves = 0;
        for (nom, _) in demandes {
            if neuves < BUDGET && self.tenues.insert(nom.clone()) {
                neuves += 1;
            }
        }
        let servies: HashSet<String> = demandes.iter().map(|(n, _)| n.clone()).collect();
        self.tenues.retain(|n| servies.contains(n));
        self.posees = demandes
            .iter()
            .filter(|(n, _)| self.tenues.contains(n))
            .map(|(n, _)| crate::present::scene_gpu::empreinte_du_nom(n))
            .collect();
        let sans_rien = demandes
            .iter()
            .filter(|(n, barres)| !self.tenues.contains(n) && !barres)
            .count();
        let tenues_par_les_barres = demandes
            .iter()
            .filter(|(n, barres)| !self.tenues.contains(n) && *barres)
            .count();
        (sans_rien, tenues_par_les_barres)
    }

    /// Le retour d'un onglet, l'application revenue au premier plan : tout est à refaire
    /// (`SceneGpu::rendre`).
    fn vider(&mut self) {
        self.tenues.clear();
        self.posees.clear();
    }
}

/// Deux grilles de 48 textes : celle du zoom, et celle, loin, où le vol entre.
fn textes() -> Vec<(String, f64, f64)> {
    let mut v = Vec::new();
    for (grille, dx) in [("a", 0.0), ("b", 6000.0)] {
        for i in 0..8 {
            for j in 0..6 {
                let (x, y) = (dx + f64::from(i) * 300.0, f64::from(j) * 100.0);
                v.push((format!("carte:{grille}{i}-{j}"), x, y));
            }
        }
    }
    v
}

/// Ce que le rendu demande à cette vue : chaque texte qui a une texture, et s'il a ses barres.
fn demandes(vp: Viewport, posees: &HashSet<u64>) -> Vec<(String, bool)> {
    let renderer = Renderer::new();
    let kit = renderer.kit();
    let regime = Regime::de((vp, 1.0), Regard::immobile(), (1920, 1080), 0.0);
    let mut v = Vec::new();
    for (nom, x, y) in textes() {
        let corps = "Un texte de quelques mots, sur deux lignes peut-être.";
        let Some(mut p) = regime.carte(
            kit,
            &nom,
            (x, y, 240.0, 60.0),
            (corps, (96, 165, 250)),
            (None, None),
        ) else {
            continue;
        };
        regime.tenir_la_place(&mut p, kit, Some(posees));
        if let Some(posee) = &p.posee {
            v.push((posee.identite.clone(), !p.formes.is_empty()));
        }
    }
    v
}

/// La vue qui centre ce point du monde à cette échelle, sur un écran de 1920 × 1080.
fn vue(cx: f64, cy: f64, scale: f64) -> Viewport {
    Viewport {
        scale,
        x: 960.0 - cx * scale,
        y: 540.0 - cy * scale,
    }
}

/// 🐞 84 : un zoom de 0,25 à 1,6, un vol vers l'autre grille, le retour d'un onglet — zéro texte
/// sans rien à chaque image, alors que le budget force des barres à tenir la place.
#[test]
fn test_84_aucun_texte_ne_reste_sans_rien() {
    let mut vues: Vec<(Viewport, bool)> = Vec::new();
    for k in 0..=24 {
        let s = 0.25 * (1.6_f64 / 0.25).powf(f64::from(k) / 24.0);
        vues.push((vue(1100.0, 280.0, s), false));
    }
    for k in 1..=12 {
        let cx = 1100.0 + 6000.0 * f64::from(k) / 12.0;
        vues.push((vue(cx, 280.0, 1.0), false));
    }
    vues.push((vue(7100.0, 280.0, 1.0), true));
    for _ in 0..8 {
        vues.push((vue(7100.0, 280.0, 1.0), false));
    }

    let mut carte = Carte::default();
    let mut par_les_barres = 0;
    for (n, (vp, retour)) in vues.into_iter().enumerate() {
        if retour {
            carte.vider();
        }
        let demandes = demandes(vp, &carte.posees);
        let (sans_rien, barres) = carte.une_image(&demandes);
        assert_eq!(
            sans_rien, 0,
            "image {n} (échelle {:.2}) : {sans_rien} textes sans texture ni barres",
            vp.scale
        );
        par_les_barres += barres;
    }
    assert!(
        par_les_barres > 20,
        "le budget doit forcer les barres à tenir la place : {par_les_barres}"
    );
}
