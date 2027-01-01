//! **L'interface neuve** (fiche 708) : la feuille d'abord. Six mots en bas ([`rangee`]), deux coins en haut ([`coins`]) ; tout
//! le reste derrière le nom du document, qui ouvre son menu.
//!
//! Elle vit à côté de l'ancienne, derrière un réglage (`app/interface_reglage.rs`), et tient en une idée : **la barre a une
//! troisième place**. En haut, sur le côté quand elle ne tient plus ([`super::rail`]), ou en bas. Tout ce qui se mesure sur
//! elle suit alors par deux nombres : la hauteur du bandeau ([`UiState::header_height`]) et ce que le bas de l'écran cache
//! ([`UiState::sous`]). Éteinte, `UiState::neuve` est vide et rien d'ici ne se lit.
//!
//! **La mesure dit « étroite », pas un « mode téléphone »** : la plaque du bas et un bord de chaque côté tiennent, ou non.

pub mod choix;
pub mod coins;
mod dessin;
pub mod panneau;
pub(super) mod panneau_dessin;
pub mod rangee;

use super::UiState;
use crate::typography::Typography;
use glucose_core::store::Store;

/// La hauteur du bandeau étroit, en points : la cible d'un doigt.
pub const HAUT_ETROIT: f32 = crate::theme::CIBLE_DU_DOIGT;
/// Sous cette hauteur, en points, la plaque large prendrait plus du cinquième de l'écran : un téléphone couché.
const HAUTEUR_LARGE: f32 = 500.0;

/// Un rectangle, `(x, y, largeur, hauteur)`, en pixels de la fenêtre.
pub type Boite = (f32, f32, f32, f32);

/// **L'interface neuve, allumée.**
#[derive(Default)]
pub struct Neuve {
    /// La place manque pour la plaque large : la rangée prend tout le bas, le haut n'a plus d'onglets.
    pub etroite: bool,
    /// Le nom du document, et s'il y a quelque chose à défaire (`suivre_l_interface_neuve`).
    pub nom: String,
    /// Le tableau qu'on regarde, s'il y en a plusieurs et qu'aucun onglet ne le dit : étroite.
    pub tableau: Option<String>,
    /// Où il est rangé, en une phrase.
    pub lieu: String,
    pub defaire: bool,
    /// Quelque chose vient d'être défait, et se refait encore : « Rétablir » se montre.
    pub refaire: bool,
    /// Ce qui est choisi se copie : un dossier seul, pas encore.
    pub copiable: bool,
    /// Combien de réponses l'attendent (`app/non_lus.rs`).
    pub reponses: usize,
    /// Quelque chose est choisi : ses gestes ont leur ligne ([`choix`]).
    pub choisi: bool,
    /// Les couleurs et les contours sont ouverts, au-dessus de la rangée ; et ce qu'ils y prennent, ouverts.
    pub couleurs: bool,
    pub tiroir: choix::Tiroir,
    /// Ce que dit « Partager », s'il est ouvert : seule l'application le sait. Et ce qui vient d'y avoir lieu.
    pub partager: Option<panneau::Dit>,
    pub note: Option<String>,
    /// La case de la rangée que la souris survole.
    pub survol: Option<usize>,
    cache: Option<dessin::RangeeCache>,
}

/// **Où est la barre** : en bas (la neuve), sinon en haut ou sur le côté, comme le rail en décide.
pub fn decider(ui: &mut UiState, typo: &Typography, store: &Store, (l, h): (f32, f32)) {
    let s = ui.scale();
    let Some(neuve) = &mut ui.neuve else {
        return super::rail::decider(ui, typo, store, l);
    };
    neuve.etroite = l < (rangee::LARGE.0 + 2.0 * super::minimap::BORD) * s || h < HAUTEUR_LARGE * s;
    // Le passé se regarde, et l'éditeur d'ancres a sa fenêtre : aucun geste à offrir.
    neuve.choisi = store.compte_de_la_selection() > 0 && !ui.au_passe && ui.ancrage.is_none();
    ui.rail = Default::default();
    let tiroir = choix::tiroir(store, ui, typo);
    if let Some(neuve) = &mut ui.neuve {
        neuve.tiroir = tiroir;
        neuve.couleurs &= tiroir != choix::Tiroir::default();
    }
}

pub(super) fn dans((x, y, w, h): Boite, px: f32, py: f32) -> bool {
    px >= x && px < x + w && py >= y && py < y + h
}

impl UiState {
    /// L'interface neuve est-elle allumée, et étroite ?
    pub fn neuve_etroite(&self) -> bool {
        self.neuve.as_ref().is_some_and(|n| n.etroite)
    }

    /// **La barre n'est pas en haut** : sur le côté, ou en bas.
    pub fn la_barre_est_ailleurs(&self) -> bool {
        self.rail.actif || self.neuve.is_some()
    }

    /// **Tient la rangée à jour**, et la donne à poser.
    pub(super) fn tenir_la_neuve(
        &mut self,
        store: &Store,
        kit: (&Typography, &crate::theme::Theme),
        ecran: (f32, f32),
    ) -> Option<super::chrome::Morceau<'_>> {
        dessin::tenir(self, store, kit, ecran)
    }
}

#[cfg(test)]
mod tests;
