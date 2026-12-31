//! **Les passes que la carte pose autour des photos** — le fond, les lueurs, les zones, le
//! rectangle de la vue sur la minimap, les membranes, les flèches, le liseré —, nées,
//! préparées et rangées dans les cinq temps **en un seul endroit**.
//!
//! # Pourquoi elles vivent ensemble
//!
//! La présentation (`gpu::cinq_temps`) et le banc des épreuves (`banc_gpu`) les faisaient
//! naître et les préparaient chacun de son côté : deux copies de la même liste. Une passe
//! oubliée dans la présentation ne faisait donc tomber aucune épreuve — elles composaient par
//! le banc, qui l'avait. C'est la forme exacte des régressions de la fiche 21, *une passe qui
//! cesse d'être appelée*, et le cadre de la minimap (CHROME-1) l'a montrée en s'ajoutant aux
//! deux copies. Une seule définition : ce que les épreuves composent est ce que l'écran reçoit.

use super::{
    couches, essais_gpu, fleches_gpu, fond_gpu, formes_gpu, lisere_gpu, lueurs_gpu, lumiere_gpu,
    membranes_gpu, scene_gpu, zones_gpu,
};
use crate::renderer::Confie;

/// **Une image part d'une cible effacée, jamais de l'image d'avant.** Son fond couvre tout : recharger ne montrait rien. Mais
/// la carte d'un téléphone dessine carreau par carreau, et `Load` lui faisait relire toute l'image d'avant depuis la
/// mémoire, à chaque image (« Render Pass Optimisations », Imagination).
pub const SANS_RELIRE: wgpu::LoadOp<wgpu::Color> = wgpu::LoadOp::Clear(wgpu::Color::BLACK);

/// Les passes de la carte, hors photos et couches du processeur.
pub struct Passes {
    fond: fond_gpu::FondGpu,
    lueurs: lueurs_gpu::Lueurs,
    /// Les lumières des essais (fiche 715), juste après elles.
    essais: essais_gpu::EssaisGpu,
    /// La lumière de loin, qui prend la place des lueurs à mesure qu'on recule (fiche 675).
    lumiere: lumiere_gpu::LumiereGpu,
    /// Le corps des zones d'un gabarit (PRESET-1).
    zones: zones_gpu::Zones,
    /// Le rectangle de la vue sur la minimap, en filets (CHROME-1) : les mêmes rectangles unis
    /// que les zones, posés à un autre rang.
    cadre: zones_gpu::Zones,
    /// Les guides de l'aimant (fiche 280) : les mêmes rectangles unis, juste après la couche
    /// du dessus.
    guides: zones_gpu::Zones,
    membranes: membranes_gpu::Membranes,
    fleches: fleches_gpu::FlechesGpu,
    lisere: lisere_gpu::LisereGpu,
    /// Ce qui est plus grand que l'écran, dessiné en formes (fiche 73).
    formes: formes_gpu::FormesGpu,
}

impl Passes {
    pub fn nouvelles(peripherique: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        Self {
            fond: fond_gpu::FondGpu::nouveau(peripherique, format),
            lueurs: lueurs_gpu::Lueurs::nouvelles(peripherique, format),
            essais: essais_gpu::EssaisGpu::nouveaux(format),
            lumiere: lumiere_gpu::LumiereGpu::nouvelle(peripherique, format),
            zones: zones_gpu::Zones::nouvelles(peripherique, format),
            cadre: zones_gpu::Zones::nouvelles(peripherique, format),
            guides: zones_gpu::Zones::nouvelles(peripherique, format),
            membranes: membranes_gpu::Membranes::nouvelles(peripherique, format),
            fleches: fleches_gpu::FlechesGpu::nouvelles(peripherique, format),
            lisere: lisere_gpu::LisereGpu::nouveau(peripherique, format),
            formes: formes_gpu::FormesGpu::nouvelles(peripherique, format),
        }
    }

    /// **Écrit ce que cette image leur confie.** À faire avant d'ouvrir la passe.
    pub fn preparer(
        &mut self,
        (peripherique, file): (&wgpu::Device, &wgpu::Queue),
        ecran: (f32, f32),
        confie: &Confie,
    ) {
        self.fond
            .preparer(file, ecran, (confie.fond, &confie.points_effaces));
        let parole = (self.lumiere).preparer((peripherique, file), ecran, &confie.lumiere);
        self.lueurs.eteindre(parole);
        (self.lueurs).sous_la_lampe(confie.lumieres.iter().find_map(|l| l.lampe()));
        self.lueurs
            .preparer(peripherique, file, ecran, &confie.lueurs);
        self.essais
            .preparer((peripherique, file), ecran, &confie.lumieres);
        self.zones
            .preparer(peripherique, file, ecran, &confie.zones);
        self.cadre
            .preparer(peripherique, file, ecran, confie.chrome.cadre());
        self.guides
            .preparer(peripherique, file, ecran, &confie.guides);
        let regions = &confie.membranes;
        self.membranes.preparer(
            peripherique,
            file,
            ecran,
            (regions.sol(), regions.frontieres()),
        );
        self.fleches
            .preparer(peripherique, file, ecran, &confie.fleches);
        self.lisere.preparer(file, ecran, confie.lisere);
        self.formes
            .preparer((peripherique, file), ecran, &confie.formes);
        self.formes
            .preparer_le_monde((peripherique, file), &confie.monde);
        self.lueurs
            .preparer_le_monde((peripherique, file), ecran, &confie.monde_lueurs);
    }

    /// **Les cinq temps de cette image**, avec les photos et les couches du processeur, et les
    /// rangs où la pose des textures se coupe — tous lus sur ce qui a été confié.
    pub fn temps<'a>(
        &'a self,
        (couches, scene, retenues): (
            &'a couches::Couches,
            &'a scene_gpu::SceneGpu,
            &'a scene_gpu::Retenues,
        ),
        confie: &'a Confie,
    ) -> couches::Temps<'a> {
        couches::Temps {
            fond: &self.fond,
            lueurs: &self.lueurs,
            essais: &self.essais,
            lumiere: &self.lumiere,
            zones: &self.zones,
            cadre: &self.cadre,
            guides: &self.guides,
            membranes: &self.membranes,
            fleches: &self.fleches,
            lisere: &self.lisere,
            couches,
            scene,
            retenues,
            formes: &self.formes,
            suites: &confie.formes.suites,
            photos: confie.nombre_de_photos(),
            titres: confie.rangs_des_titres(),
            sous_le_dessus: confie.sous_le_dessus(),
            sous_le_cadre: confie.sous_le_cadre(),
        }
    }
}
