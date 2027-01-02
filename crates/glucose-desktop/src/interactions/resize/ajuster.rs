//! **TEXT-FIT-1 et TEXT-FIT-2 à l'ouverture d'un document** : chaque carte de texte prend la
//! hauteur de son texte, et celle qui grandit pousse sa membrane. Une normalisation de chargement,
//! hors du journal — sorti de `resize.rs`, qui passait les 600 lignes (fiche 124).

use crate::app::GlucoseApp;
use crate::renderer::Renderer;
use glucose_core::types::Annotation;

impl GlucoseApp {
    /// TEXT-FIT-1 à l'ouverture d'un document : chaque carte de texte reçoit la hauteur de
    /// son texte. C'est une normalisation de chargement, pas une action de l'utilisateur —
    /// elle n'entre pas dans la pile d'undo, que `load_project` vient de vider. Rend si l'une a changé.
    pub fn fit_all_text_cards(&mut self) -> bool {
        ajuster_les_cartes(&mut self.store.project.boards, &self.renderer)
    }
}

/// **Mesure chaque carte de texte de ces tableaux** : sa hauteur écrite est un plancher, la
/// mesure l'élève si le texte en demande plus — et une carte qui grandit pousse sa membrane
/// (TEXT-FIT-2). Hors journal : c'est ce que fait un document qu'on lit, avant qu'il ne devienne
/// un geste (BOARDS-2) ou le document courant.
///
/// **Chaque mesure est retenue** ([`crate::renderer::card::MisesEnPage::besoin`], 🐞 206) : le
/// premier ordre d'un agent et la première copie de secours redemandent celle de tous les textes, et
/// la refaisaient sur le fil de l'interface.
///
/// Rend si une carte a changé : sa largeur absente, sa hauteur. Une membrane ne grandit que derrière un texte qui grandit.
pub(crate) fn ajuster_les_cartes(
    boards: &mut [glucose_core::types::Board],
    renderer: &Renderer,
) -> bool {
    use glucose_core::store::pousser::{hauteur_montree, murs_du_tableau, pousser_dans_le_tableau};
    let polices = (&renderer.typography, &renderer.math);
    let mut change = false;
    for board in boards {
        let mut grandies = Vec::new();
        // Les murs du dessin (🐞 202) : sans eux, la carte rouverte traversait la photo verrouillée
        // que la frappe et le dessin respectaient.
        let murs = murs_du_tableau(board);
        for ann in &mut board.annotations {
            let Annotation::Text {
                id,
                x,
                y,
                width,
                height,
                text,
                ..
            } = ann
            else {
                continue;
            };
            let w = width.unwrap_or(glucose_core::types::DEFAULT_TEXT_CARD_WIDTH);
            change |= width.is_none();
            *width = Some(w);
            // Au chargement aussi, la hauteur écrite dans le fichier est un plancher :
            // écraser détruirait à l'ouverture ce que l'utilisateur avait tiré en fermant.
            let fit = renderer.mises_en_page.besoin(polices, id, text, w);
            let ecrite = *height;
            // Jusqu'au premier mur sous lui, sans bouger (🐞 202, fiche 441) : ce qui dépasse
            // défile, comme le dessin le montre (192 A). La boîte que lit une IA est celle que
            // l'humain voit.
            let boite = glucose_core::geometry::Rect::new(*x, *y, w, ecrite.unwrap_or(0.0));
            let montree = hauteur_montree(boite, fit, &murs);
            change |= ecrite != Some(montree);
            *height = Some(montree);
            // Une hauteur écrite que le texte dépasse : une mise en page neuve l'a fait grandir.
            if ecrite.is_some_and(|h| montree > h) {
                grandies.push((id.clone(), *y + montree));
            }
        }
        for (id, bas) in grandies {
            pousser_dans_le_tableau(board, &id, bas);
        }
    }
    change
}

#[cfg(test)]
mod tests;
