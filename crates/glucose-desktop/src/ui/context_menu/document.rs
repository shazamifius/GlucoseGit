//! **Le menu du nom du document** (fiche 708) : ce que l'interface neuve a retiré de l'écran, à deux touchers. Rien n'y est
//! recopié : « Tous les outils » lit la liste de la barre ([`les_boutons`]), un bouton ajouté demain y paraît seul.

use super::entrees::{entrees_de_la_liste, Entree};
use super::MenuAction;
use crate::typography::Typography;
use crate::ui::boutons::les_boutons;
use crate::ui::UiState;
use glucose_core::store::Store;
use std::borrow::Cow;

/// Ses entrées ; celles que la loi dit sans objet se retirent ensuite, comme dans les autres menus.
pub(super) fn entrees_du_document(store: &Store, ui: &UiState) -> Vec<Entree> {
    let dire = |a: MenuAction, l: &'static str| Some((a, Cow::Borrowed(l), ""));
    let mut defs = Vec::new();
    if ui.neuve_etroite() {
        if let Some(ligne) = ui.mise_a_jour.as_ref().filter(|l| l.touchable()) {
            defs.push(Some((MenuAction::MiseAJour, Cow::Owned(ligne.texte()), "")));
            defs.push(None);
        }
    }
    let plusieurs = store.onglets().nth(1).is_some();
    if plusieurs {
        defs.extend(entrees_de_la_liste(store));
        defs.push(None);
    }
    defs.push(dire(MenuAction::NouvelOnglet, "Nouveau tableau"));
    defs.push(dire(MenuAction::RenommerOnglet, "Renommer ce tableau"));
    if plusieurs {
        defs.push(dire(MenuAction::SupprimerOnglet, "Supprimer ce tableau"));
    }
    defs.extend([
        None,
        dire(MenuAction::NouveauDocument, "Nouveau document"),
        dire(MenuAction::OuvrirUnDocument, "Ouvrir un document…"),
        dire(MenuAction::Enregistrer, "Enregistrer"),
        dire(MenuAction::EnregistrerSous, "Enregistrer sous…"),
        dire(MenuAction::Exporter, "Exporter…"),
        None,
        dire(MenuAction::Passe, "Time Machine"),
        dire(MenuAction::Outils, "Tous les outils…"),
        dire(MenuAction::Palette, "Toutes les commandes…"),
        None,
        dire(MenuAction::Reglages, "Réglages…"),
        dire(MenuAction::InterfaceNeuve, "Revenir à l'ancienne interface"),
    ]);
    defs
}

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
