//! **Le monde dans un tampon qui dure** (🐞 53, fiche 301) : les formes d'un nœud écrites **une
//! fois**, en unités locales à l'origine de leur tuile, et la caméra en **uniforme**.
//!
//! Avant : chaque forme portait la caméra, cuite en pixels d'écran ; un pixel de défilement les
//! invalidait toutes, et 15 Mo repartaient vers la carte à chaque image. Ici, la tuile garde ses
//! primitives tant que ses nœuds ne changent pas ; ce qui change à chaque image est une ligne
//! par tuile — `(échelle, dx, dy)` — que le nuanceur applique (`a_l_ecran`, `formes.wgsl`).
//!
//! # La précision
//!
//! Chaque tuile a une **origine en f64** (le monde) ; ses formes sont en f32 **locales**, petits
//! nombres. Le décalage `origine × échelle + vue` se calcule en f64 par image, et ne devient f32
//! qu'une fois petit : la précision ne dépend plus de la distance à l'origine du monde.

use super::{champs_d_un_arrondi, liaison, octets_de, FormesGpu, Primitive};
use crate::present::monde_gpu::{Reserve, Table};

/// Les tuiles du monde que dessinent les formes : des arrondis, en unités locales.
pub type Monde = crate::present::monde_gpu::Monde<Primitive>;
/// Une tuile du monde des formes.
pub type Tuile = crate::present::monde_gpu::Tuile<Primitive>;

/// Ce que la carte garde du monde d'une image à l'autre.
pub(super) struct MondeGpu {
    reserve: Reserve,
    pub(super) table: Table,
    liaison: Option<wgpu::BindGroup>,
    /// Les tampons que la liaison lit ont changé : elle est à refaire.
    pub(super) a_refaire: bool,
}

impl MondeGpu {
    pub(super) fn nouveau(peripherique: &wgpu::Device) -> Self {
        Self {
            reserve: Reserve::nouvelle(
                peripherique,
                "monde: primitives",
                super::OCTETS_PRIMITIVE as u64,
            ),
            table: Table::nouvelle(peripherique, "monde: tuiles"),
            liaison: None,
            a_refaire: true,
        }
    }
}

impl FormesGpu {
    /// **Écrit le monde de cette image** : ce que la carte ne connaît pas, et la table des tuiles.
    /// À appeler après [`FormesGpu::preparer`], avant d'ouvrir la passe.
    pub fn preparer_le_monde(&mut self, cible: (&wgpu::Device, &wgpu::Queue), monde: &Monde) {
        let visibles = monde.visibles();
        let g = &mut self.monde;
        let mut refait = g.reserve.preparer(
            cible,
            &visibles,
            |i, dans| {
                let t = &monde.tuiles[i];
                let mut n = 0;
                for p in t.elements.iter() {
                    // Une tuile du monde ne porte que des arrondis : les courbes passent par l'atlas
                    // de l'écran, et n'ont pas de tuile.
                    if let super::Genre::Arrondi { forme, demi } = &p.genre {
                        let mut champs = [[0u32; 4]; 9];
                        champs[6][3] = t.rang + 1;
                        champs_d_un_arrondi(&mut champs, (forme, *demi));
                        octets_de(champs, p, dans);
                        n += 1;
                    }
                }
                n
            },
            |i| {
                let t = &monde.tuiles[i];
                (t.elements.iter().zip(t.cles.iter()))
                    .filter(|(p, _)| matches!(p.genre, super::Genre::Arrondi { .. }))
                    .map(|(_, c)| *c)
                    .collect()
            },
        );
        let table = g.table.ecrire(cible, monde.vue, monde.origines());
        if table {
            // La liaison de l'écran lit aussi cette table.
            let tampons = [&self.primitives, &self.courbes, &self.bandes];
            let table = &self.monde.table.tampon;
            let ecran = (&self.ecran, table, table);
            self.liaison = liaison(cible.0, &self.disposition, tampons, ecran);
        }
        refait |= table;
        let g = &mut self.monde;
        if refait || g.a_refaire || g.liaison.is_none() {
            g.liaison = Some(liaison(
                cible.0,
                &self.disposition,
                [&g.reserve.tampon, &self.courbes, &self.bandes],
                (&self.ecran, &g.table.tampon, &g.reserve.ordre),
            ));
            g.a_refaire = false;
        }
    }

    /// **Pose le monde** dans la passe en cours : une plage d'instances par tuile visible.
    pub fn poser_le_monde(&self, passe: &mut wgpu::RenderPass<'_>) {
        let g = &self.monde;
        let Some(liaison) = g.liaison.as_ref() else {
            return;
        };
        let n = g.reserve.a_dessiner();
        if n == 0 {
            return;
        }
        passe.set_pipeline(&self.pipeline_monde);
        passe.set_bind_group(0, liaison, &[]);
        passe.draw(0..6, 0..n);
    }
}

#[cfg(test)]
mod tests;
