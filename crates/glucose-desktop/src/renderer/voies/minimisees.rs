//! **Les membranes minimisées, sur la voie graphique** (fiche 278, tranche 3) : ce que chaque
//! sous-vue ajoute à ce que la carte pose — les mêmes récoltes que la scène, dans sa vue, mises
//! par-dessus les siennes, chacune à son rang (les lueurs avec les lueurs, les photos avec les
//! photos, les cartes avec les cartes).

use super::{lueurs_a_poser, premier_rang, Confie, Renderer};
use crate::params::{SceneOverlay, ViewPass};
use crate::renderer::arrow::{Contournement, Main};
use crate::renderer::cadrage::Regard;
use crate::renderer::composants::Regime;
use crate::renderer::reduites::SousVue;
use crate::renderer::{scene, PaintKit};
use glucose_core::store::Store;

impl Renderer {
    /// Ajoute à `confie` ce que portent les membranes minimisées de l'image.
    pub(super) fn confier_les_minimisees(
        &mut self,
        confie: &mut Confie,
        store: &Store,
        (taille, header_h, densite): ((u32, u32), f32, f32),
        (overlay, regard): (SceneOverlay<'_>, Regard),
    ) {
        if self.reduites.sous_vues.is_empty() {
            return;
        }
        let sous_vues = std::mem::take(&mut self.reduites.sous_vues);
        let ecran = (taille.0 as f32, taille.1 as f32);
        let edition = overlay.editing;
        let vues = self.vues_en_glissade(store);
        for sv in &sous_vues {
            // La passe de la scène, prêtée à cette sous-vue : sa vue, ses rangs, son cadre.
            let boites = (self.boite_vivante.as_ref(), self.reduites.carte());
            let contour = Contournement::de(&self.itineraires, &self.suivi_du_geste, boites);
            let scene = ViewPass {
                board: self.cible(store),
                vp: sv.vp,
                visibles: &[],
                vues: &vues,
                index: &self.spatial_hash,
                contournement: Some(contour),
                header_h,
                densite,
            };
            let pass = crate::renderer::reduites::passe_de(scene, sv);
            let kit = PaintKit {
                typography: &self.typography,
                math: &self.math,
                mises_en_page: &self.mises_en_page,
                tints: &self.domain_tints,
                theme: &self.theme,
                sens: &self.sens_des_textes,
            };
            let lueurs = lueurs_a_poser(
                (store, kit),
                (pass, overlay.designees, edition),
                (ecran, false),
            );
            confie.lueurs.extend(lueurs);
            let theme = (store, &self.theme);
            scene::membranes::ajouter_les_formes_des_membranes(
                &mut confie.membranes,
                theme,
                pass,
                taille,
            );
            confie.zones.extend(premier_rang((store, kit), pass, ecran));
            let main = Main::de(&overlay);
            let typo = (&self.typography, &self.math);
            let fleches = (store, pass, main);
            let fleches =
                super::super::arrow::fleches_a_poser(&self.sens_des_textes, fleches, typo, ecran);
            confie.fleches.extend(fleches);
            // Le repos d'un mouvement se compose de la même réduction : ses textures servent encore.
            let regard = regard_de_la_sous_vue(sv, regard);
            let regime = Regime::de((sv.vp, densite), regard, taille, header_h)
                .avec_le_theme(kit.theme.empreinte());
            let photos = super::recolte::recolter_les_photos(
                (&regime, kit),
                (&mut self.magasin, &mut self.carte),
                (&sv.vp, &sv.rangs, store, pass.board),
            );
            let cartes = super::recolte::composants_de_texte(
                (&regime, overlay.eclairages),
                kit,
                (store, pass, edition),
                false,
            );
            confie.absorber(photos, cartes);
            let titres = scene::membranes::titres_par_la_carte(
                (kit, &regime),
                (store, edition),
                pass,
                taille,
            );
            confie.confier_les_titres(titres);
        }
        self.reduites.sous_vues = sous_vues;
    }
}

/// **Le regard d'une sous-vue** : le repos du mouvement composé de sa réduction ; et tant que son
/// échelle s'anime, ses textures restent celles de son départ (le mouvement est l'animation).
fn regard_de_la_sous_vue(sv: &SousVue, regard: Regard) -> Regard {
    match sv.repos {
        Some(repos) => Regard {
            en_mouvement: true,
            repos: Some(repos),
            ..regard
        },
        None => Regard {
            repos: regard.repos.map(|r| sv.composer(&r)),
            ..regard
        },
    }
}
