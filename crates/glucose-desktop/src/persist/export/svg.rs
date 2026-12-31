//! **L'export en image vectorielle** (P5, fiche 69) : ce qu'on exporte — la sélection, sinon le
//! tableau, dans le cadre même de l'export en image (EXPORT-PNG-1) —, écrit en SVG par les
//! sœurs vectorielles des dessins ([`crate::renderer::svg`]). Les images portent leurs octets :
//! le fichier se suffit — ceux que leur cadre montre, d'origine ou réduits aux pixels qu'on
//! voit à 100 % ([`photos`]).
//!
//! **Sur le fil de l'export** (fiche 211), comme l'image : réduire une photo de téléphone prend
//! 150 ms (fiche 210 § 4), et l'export gelait la fenêtre le temps de toutes. Il dit son avancée
//! photo après photo, et s'arrête comme l'image (fiche 208) : la photo suivante ne trouve plus
//! personne, plus rien ne se réduit, et rien ne s'écrit.

use super::png::{lancer_le_travail, moteur, preparer, Avancee, EnCours, Peintre, Scene};
use super::Format;
use crate::app::GlucoseApp;
use crate::persist::objets::Objets;
use crate::persist::photo_cadree::telle_qu_on_la_voit;
use crate::persist::photo_discrete::{self, ce_qui_sort};
use crate::ui::UiState;
use glucose_core::types::BoardImage;
use std::path::PathBuf;
use std::sync::Arc;

/// **Le SVG de cette scène**, ses photos ainsi, sur le fil qui l'appelle : `avancee` dit
/// chaque photo écrite ; une erreur en retour l'arrête — plus aucune ne se lit ni ne se
/// réduit, et l'erreur revient au lieu du SVG. Le dessin fini, il le demande une fois de plus. `entieres` : avec ce que leurs fichiers disent de plus que l'image.
pub fn le_svg(
    scene: &Scene,
    (peintre, objets): (Peintre, &Objets),
    (photos, entieres): (Photos, bool),
    avancee: Avancee<'_>,
) -> std::io::Result<String> {
    let mut moteur = moteur(peintre);
    let mut ui = UiState::new();
    let (mut ecrites, mut arret) = (0, Ok(()));
    let mut octets = |img: &BoardImage| {
        arret.as_ref().ok()?;
        let lus = img
            .src
            .as_deref()
            .and_then(|cle| objets.lire_en_attendant(cle))?;
        let (lus, part) = telle_qu_on_la_voit(img, lus)?;
        let ecrits = match photos {
            Photos::ACent => photos::reduire(img, &lus).unwrap_or(lus),
            Photos::Originaux => lus,
        };
        ecrites += 1;
        arret = avancee(ecrites);
        Some((ce_qui_sort(ecrits, entieres)?, part))
    };
    let taille = (scene.largeur, scene.hauteur);
    let quoi = (&scene.store, &mut ui);
    let svg = moteur.rendre_en_svg(quoi, scene.vue, taille, &mut octets);
    // Une dernière fois avant d'écrire : un tableau sans photo n'avait jamais demandé si on l'attendait encore (🐞 486).
    arret.and_then(|()| avancee(ecrites))?;
    Ok(svg)
}

impl GlucoseApp {
    /// **Le SVG de ce qu'on exporte**, ses photos ainsi, ici même — `None` pour un tableau vide.
    /// L'export passe par [`Self::lancer_le_vectoriel`] ; ceci sert aux épreuves et aux aperçus.
    pub fn rendre_le_svg(&self, photos: Photos) -> Option<String> {
        let scene = preparer(self)?;
        let avec = (self.peintre_de_l_export(), &*self.disque.objets);
        le_svg(&scene, avec, (photos, self.entieres()), &mut |_| Ok(())).ok()
    }

    fn entieres(&self) -> bool {
        photo_discrete::entieres(&self.lancement.reglages)
    }

    /// **Écrit l'export vectoriel** — le SVG, ou la page qui le porte — de cette scène dans
    /// `chemin`, sur un fil à soi ; la boucle relève où il en est ([`Self::suivre_l_export`]),
    /// en photos écrites.
    pub(crate) fn lancer_le_vectoriel(
        &mut self,
        scene: Scene,
        (chemin, format): (PathBuf, Format),
        photos: Photos,
    ) {
        let total = scene.store.nombre_d_images() as u32;
        let page = (format == Format::Html).then(|| super::html::Gabarit::de(self, &scene));
        let avec = (self.peintre_de_l_export(), Arc::clone(&self.disque.objets));
        let (ici, entieres) = (chemin.clone(), self.entieres());
        let travail = move |avancee: Avancee<'_>| {
            let svg = le_svg(&scene, (avec.0, &avec.1), (photos, entieres), avancee)?;
            let texte = match page {
                Some(page) => page.porter(&svg),
                None => svg,
            };
            crate::persist::atomic::write_atomic(&ici, texte.as_bytes())
                .map_err(std::io::Error::other)?;
            Ok(texte.len() as u64)
        };
        let recu = lancer_le_travail(self.reveil_de_l_export(), travail);
        let resume = format.nom().to_string();
        self.attentes.export = Some(EnCours::new(recu, chemin, (total, resume)));
        self.dire_l_avancee(0, total);
    }
}

pub mod photos;
pub use photos::Photos;

#[cfg(test)]
mod tests;
