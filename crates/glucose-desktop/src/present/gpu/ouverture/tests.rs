//! Un moteur qui ne sait pas bâtir les dessins de Glucose laisse sa place.

use super::*;
use crate::present::banc_gpu;

/// Ce que toute carte refuse : un tampon qu'on lirait et écrirait à la fois depuis le processeur.
fn impossible(device: &wgpu::Device) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("impossible"),
        size: 16,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::MAP_WRITE,
        mapped_at_creation: false,
    })
}

#[test]
fn moteur_366_un_opengl_qui_ne_sait_pas_tout_dessiner_est_refuse() {
    let Some((device, _)) = banc_gpu::carte() else {
        return;
    };
    let gl = wgpu::Backend::Gl;
    let refus = sait_dessiner(gl, &device, || impossible(&device));
    assert!(refus.is_err(), "un dessin refusé, et le moteur gardé");
    // Les vrais dessins, eux, se bâtissent, et l'échec d'avant n'est pas resté.
    let vrais = || super::super::dessins(&device, wgpu::TextureFormat::Rgba8Unorm);
    assert!(sait_dessiner(gl, &device, vrais).is_ok());
}

/// Les autres moteurs le promettent : on ne bâtit pas deux fois à chaque ouverture.
#[test]
fn moteur_366_les_autres_moteurs_ne_batissent_rien_pour_voir() {
    let Some((device, _)) = banc_gpu::carte() else {
        return;
    };
    let mut bati = false;
    let verdict = sait_dessiner(wgpu::Backend::Vulkan, &device, || bati = true);
    assert!(verdict.is_ok() && !bati);
}
