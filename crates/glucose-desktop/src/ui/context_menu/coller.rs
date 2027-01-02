//! **« Coller », au-dessus du menu du vide** (fiche 744) : sur un téléphone, on tient le doigt dans le vide pour coller. Le menu s'ouvrait bien,
//! et « Coller » y était la septième ligne : personne ne l'y voyait.
//!
//! **Les autres lignes ne bougent jamais** : on les touche de mémoire, et l'on collerait. « Coller » se pose donc au-dessus d'elles, et sa place lui
//! est gardée même quand il n'y a rien à coller, ce qui ne laisse voir aucun vide : le menu commence plus bas, voilà tout.
//!
//! Là où le système ne dit pas ce qui est copié sans qu'on le lise (X11, macOS), il reste à sa place d'avant.

use super::{garde, ContextMenu, MenuAction, MenuRow};
use crate::ui::onglets::MenuDesOnglets;
use crate::ui::UiState;
use glucose_core::store::Store;

/// Se montre-t-il en tête de ce menu ? `None` : ce n'est pas celui du vide, ou l'on ne sait pas s'il y a de quoi coller.
pub(super) fn en_tete(store: &Store, ui: &UiState, menu: Option<&MenuDesOnglets>) -> Option<bool> {
    let du_vide = menu.is_none()
        && store.fenetre_des_liens().is_none()
        && store.compte_de_la_selection() == 0
        && garde(store, ui, MenuAction::Paste);
    ui.a_coller.filter(|_| du_vide)
}

/// Le pose sur toute la largeur, un filet dessous. Le menu grandit vers le haut.
pub(super) fn poser_au_dessus(
    menu: &mut ContextMenu,
    shortcut: String,
    (pad, rangee, filet): (f32, f32, f32),
) {
    let (x, y, largeur, hauteur) = menu.rect;
    let haut = y - rangee - filet;
    menu.rect = (x, haut, largeur, hauteur + rangee + filet);
    let (gauche, dedans) = (x + pad, largeur - pad * 2.0);
    let ligne = MenuRow::Item {
        action: MenuAction::Paste,
        label: "Coller".into(),
        shortcut,
        rect: (gauche, haut + pad, dedans, rangee),
    };
    let dessous = MenuRow::Separator {
        y: haut + pad + rangee + filet / 2.0,
        x: gauche,
        largeur: dedans,
    };
    menu.rows.splice(0..0, [ligne, dessous]);
}

#[cfg(test)]
mod tests;
