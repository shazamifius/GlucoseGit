//! **Rassembler ce qui arrive ensemble** : des nœuds qu'on vient de poser entrent dans une membrane neuve, à leur nom, et
//! s'y rangent en colonnes. Ce qui était déjà là ne bouge pas : c'est la membrane, à sa taille finale, qui prend la place
//! libre la plus proche.
//!
//! Ce n'est pas [`Store::grouper`], qui entoure des nœuds là où ils sont et adopte ce que son cadre couvre : posés à
//! l'instant, les uns sur les autres, ceux-ci couvriraient les nœuds de l'utilisateur et les emporteraient.

use super::agents::Maison;
use super::membranes::Accueil;
use super::Store;
use crate::membrane_space::MembershipChange;
use crate::types::{Annotation, Id};

impl Store {
    /// **Met ces nœuds dans une membrane neuve qui porte ce titre**, à la place libre la plus proche du
    /// premier, et les range en colonnes, dans
    /// l'ordre où l'œil les lit. Elle naît dans la membrane du premier, qui grandit. Rend son identifiant, ou rien si le
    /// premier n'a pas de boîte. Le geste est à l'appelant.
    pub fn rassembler(
        &mut self,
        board_id: &str,
        ids: &[Id],
        titre: &str,
        proportion: f64,
    ) -> Option<Id> {
        let premier = ids.first()?;
        let boite = self.boite_d_un_noeud(board_id, premier).ok()?;
        let parent =
            super::grouper::membrane_de(self.board(board_id)?, premier).map(str::to_string);
        let cadre = Self::cadre_autour(boite);
        let id = self.generate_id("membrane");
        let mut membrane =
            Annotation::membrane(&id, cadre.left, cadre.top, cadre.width, cadre.height);
        if let Annotation::Membrane { text, .. } = &mut membrane {
            *text = Some(titre.to_string());
        }
        membrane.set_membrane_id(parent.clone());
        // Le cadre vient de la place vraie du premier : il est déjà dans son espace (🐞 341).
        self.faire_naitre_l_annotation(board_id, membrane, Accueil::Dit);
        let changements: Vec<MembershipChange> = ids
            .iter()
            .map(|n| MembershipChange {
                id: n.clone(),
                membrane_id: Some(id.clone()),
            })
            .collect();
        self.poser_les_appartenances(board_id, &changements);
        let maison = parent.as_deref().map_or(Maison::Aucune, Maison::Dite);
        let boite = self.disposer_a_une_place_libre(board_id, &id, maison, proportion);
        if let Some((parent, boite)) = parent.zip(boite) {
            self.faire_grandir(board_id, &parent, boite);
        }
        Some(id)
    }
}

#[cfg(test)]
mod tests;
