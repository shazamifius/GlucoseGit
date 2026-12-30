//! **Les puces où Vulkan peut figer l'appareil entier** (🐞 483) : Glucose y dessine par OpenGL.
//!
//! Le 30/12, un téléphone à puce PowerVR BXM-8-256 s'est figé pendant qu'on s'y servait de Glucose : l'écran noir, et vingt
//! secondes sur le bouton pour le rallumer. Au moins la quatrième fois. La même puce fait cela à d'autres programmes par Vulkan
//! (<https://github.com/mamcjr/BOTWRecompAndroid/issues/796>). Aucun `Result` ne remonte d'un pilote qui arrête l'appareil, et
//! [`super::echelle`] n'écarte que ce qui tombe à l'ouverture : il faut le savoir avant.
//!
//! La liste n'est pas la nôtre, c'est celle de Flutter, qui dessine sur des milliards de téléphones : `IsKnownBadDriver` y refuse
//! Vulkan aux PowerVR d'avant la série CXT, « first good vulkan drivers »
//! (<https://github.com/flutter/flutter/blob/fe752d58051084fbe760ec6b26dfbed8ad0b910c/engine/src/flutter/impeller/renderer/backend/vulkan/driver_info_vk.cc>).
//! Une série qu'elle ne nomme pas est refusée aussi, comme chez elle.

use super::echelle::choix;
use std::sync::atomic::{AtomicBool, Ordering};

/// Imagination, qui fait les PowerVR : son numéro PCI, que Vulkan donne et que `wgpu` rend aussi par OpenGL.
const IMAGINATION: u32 = 0x1010;

/// Les séries de PowerVR où Flutter garde Vulkan.
const BONNES: [&str; 2] = ["CXT", "DXT"];

/// La variable d'instrument : le nom d'une puce d'Imagination, pour éprouver son chemin sans l'avoir. Comme `GLUCOSE_TOMBER`, un
/// instrument et non un choix de production.
const PUCE: &str = "GLUCOSE_PUCE";

/// La carte de cet appareil est l'une d'elles.
static FRAGILE: AtomicBool = AtomicBool::new(false);

/// **Vulkan peut-il figer l'appareil, sur cette puce ?**
fn fragile(fabricant: u32, nom: &str) -> bool {
    fabricant == IMAGINATION && !BONNES.iter().any(|serie| nom.contains(serie))
}

/// **Pourquoi ce moteur ne s'ouvre pas sur cette puce**, s'il ne faut pas : à demander avant d'ouvrir la carte. Il s'ouvre quand
/// l'utilisateur l'a demandé, la fenêtre des réglages lui ayant dit le risque.
pub fn refus(info: &wgpu::AdapterInfo) -> Option<String> {
    let jouee = std::env::var(PUCE).ok();
    let (fabricant, nom) = match &jouee {
        Some(nom) => (IMAGINATION, nom.as_str()),
        None => (info.vendor, info.name.as_str()),
    };
    if !fragile(fabricant, nom) {
        return None;
    }
    FRAGILE.store(true, Ordering::Relaxed);
    let demande = choix::actuel().devant() == Some("vulkan");
    (info.backend == wgpu::Backend::Vulkan && !demande)
        .then(|| format!("sur la puce {nom}, il peut figer l'appareil entier"))
}

/// Cet appareil a-t-il l'une de ces puces ? Se sait une fois la carte ouverte.
pub fn ici() -> bool {
    FRAGILE.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le nom que Vulkan donne à chaque série, et ce que Flutter en fait.
    #[test]
    fn bug_483_vulkan_est_refuse_aux_powervr_d_avant_la_serie_cxt() {
        for (nom, attendu) in [
            ("PowerVR Rogue GE8320", true),
            ("PowerVR Rogue GM9446", true),
            ("PowerVR A-Series AXM-8-256", true),
            ("PowerVR B-Series BXE-4-32", true),
            ("PowerVR B-Series BXM-8-256", true),
            ("PowerVR B-Series BXS-64-4", true),
            ("PowerVR B-Series BXT-48-1536", true),
            ("PowerVR C-Series CXT-48-1536", false),
            ("PowerVR D-Series DXT-48-1536", false),
        ] {
            assert_eq!(fragile(IMAGINATION, nom), attendu, "{nom}");
        }
        assert!(!fragile(0x13B5, "Mali-G57 MC2"));
        assert!(!fragile(0x5143, "Adreno (TM) 740"));
        assert!(!fragile(0x10DE, "NVIDIA GeForce RTX 4070 SUPER"));
    }
}
