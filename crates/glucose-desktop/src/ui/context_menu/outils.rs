//! **« Tous les outils »** (fiche 708) : ce que l'interface neuve a retiré de l'écran. Rien n'y est recopié : il lit la liste de la
//! barre ([`les_boutons`]), un bouton ajouté demain y paraît seul.

use super::entrees::Entree;
use super::MenuAction;
use crate::typography::Typography;
use crate::ui::boutons::les_boutons;
use crate::ui::UiState;
use std::borrow::Cow;

/// **« Tous les outils »** : les boutons de l'ancienne barre, par leur nom, un ✓ sur ce qui est allumé.
pub(super) fn entrees_des_outils(ui: &UiState, typo: &Typography) -> Vec<Entree> {
    let entree = |(rang, b): (usize, crate::ui::TopbarButtonDef)| {
        let nom = match b.active {
            true => Cow::Owned(format!("✓ {}", b.nom)),
            false => Cow::Borrowed(b.nom),
        };
        Some((MenuAction::Bouton(rang), nom, ""))
    };
    les_boutons(ui, typo)
        .into_iter()
        .enumerate()
        .map(entree)
        .collect()
}
