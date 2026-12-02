//! **L'IMAGE SUIVANTE, L'IMAGE PRÉCÉDENTE** (fiche 232 ; le « focus » suivant et précédent de
//! PureRef) : dans l'ordre d'ajout — celui que le tiroir Ordonner appelle « Ordre d'ajout », lu
//! dans l'identifiant —, l'image qui vient après celle qu'on regarde. Au bout, on repart de
//! l'autre bout : une série se feuillette sans fin.
//!
//! **Celle qu'on regarde** : l'unique image choisie ; quand plusieurs le sont, la dernière dans
//! cet ordre pour « suivante », la première pour « précédente » (on sort de la série par le bon
//! côté) ; quand aucune ne l'est, on entre dans la série par son premier (« suivante ») ou son
//! dernier (« précédente ») bout. Une image verrouillée se feuillette aussi : on la regarde.

use super::ids::numeric_suffix;
use super::Store;

/// **Le sens du feuilletage.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Voisine {
    Suivante,
    Precedente,
}

impl Store {
    /// Les images de ce tableau dans l'ordre d'ajout : l'identifiant numéroté d'abord, par son
    /// numéro ; sans numéro, après, dans l'ordre du document.
    fn images_par_ajout(&self, tableau: &str) -> Vec<&str> {
        let Some(board) = self.project.boards.iter().find(|b| b.id == tableau) else {
            return Vec::new();
        };
        let mut ids: Vec<&str> = board.images.iter().map(|i| i.id.as_str()).collect();
        ids.sort_by_key(|id| numeric_suffix(id).map_or((1, 0), |n| (0, n)));
        ids
    }

    /// **L'image voisine** de celle qu'on regarde, ou `None` quand le tableau n'en porte pas
    /// (ou une seule, déjà choisie : rien ne changerait).
    pub fn image_voisine(&self, tableau: &str, vers: Voisine) -> Option<String> {
        let serie = self.images_par_ajout(tableau);
        let rang = |id: &str| serie.iter().position(|s| *s == id);
        let choisies = self.selected_image_ids.iter().filter_map(|id| rang(id));
        let n = serie.len();
        let cible = match vers {
            Voisine::Suivante => choisies.max().map_or(0, |r| (r + 1) % n.max(1)),
            Voisine::Precedente => choisies
                .min()
                .map_or(n.wrapping_sub(1), |r| (r + n - 1) % n),
        };
        let id = serie.get(cible)?;
        let deja_seule = self.selected_image_ids.len() == 1
            && self.selected_image_ids[0] == *id
            && self.selected_annotation_ids.is_empty()
            && self.selected_folder_ids.is_empty();
        (!deja_seule).then(|| (*id).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::BoardImage;

    fn store_de(ids: &[&str]) -> (Store, String) {
        let mut store = Store::new("voisine");
        let board = store.project.active_board_id.clone();
        for id in ids {
            store.add_image(&board, BoardImage::new(*id, 0.0, 0.0, 10.0, 10.0));
        }
        store.clear_selection();
        (store, board)
    }

    #[test]
    fn la_suivante_suit_le_numero_pas_la_pile() {
        let (mut s, b) = store_de(&["img-10", "img-2", "img-7"]);
        s.select_image("img-2".into(), false);
        assert_eq!(
            s.image_voisine(&b, Voisine::Suivante).as_deref(),
            Some("img-7")
        );
        assert_eq!(
            s.image_voisine(&b, Voisine::Precedente).as_deref(),
            Some("img-10")
        );
    }

    #[test]
    fn au_bout_on_repart_de_l_autre_bout() {
        let (mut s, b) = store_de(&["img-1", "img-2", "img-3"]);
        s.select_image("img-3".into(), false);
        assert_eq!(
            s.image_voisine(&b, Voisine::Suivante).as_deref(),
            Some("img-1")
        );
        s.select_image("img-1".into(), false);
        assert_eq!(
            s.image_voisine(&b, Voisine::Precedente).as_deref(),
            Some("img-3")
        );
    }

    #[test]
    fn sans_choix_on_entre_par_le_premier_ou_le_dernier() {
        let (s, b) = store_de(&["img-4", "img-9"]);
        assert_eq!(
            s.image_voisine(&b, Voisine::Suivante).as_deref(),
            Some("img-4")
        );
        assert_eq!(
            s.image_voisine(&b, Voisine::Precedente).as_deref(),
            Some("img-9")
        );
    }

    #[test]
    fn plusieurs_choisies_sortent_par_le_bon_cote() {
        let (mut s, b) = store_de(&["img-1", "img-2", "img-3", "img-4"]);
        s.select_image("img-2".into(), false);
        s.select_image("img-3".into(), true);
        assert_eq!(
            s.image_voisine(&b, Voisine::Suivante).as_deref(),
            Some("img-4")
        );
        assert_eq!(
            s.image_voisine(&b, Voisine::Precedente).as_deref(),
            Some("img-1")
        );
    }

    #[test]
    fn rien_quand_rien_ne_changerait() {
        let (mut s, b) = store_de(&["img-1"]);
        assert_eq!(
            s.image_voisine(&b, Voisine::Suivante).as_deref(),
            Some("img-1")
        );
        s.select_image("img-1".into(), false);
        assert_eq!(s.image_voisine(&b, Voisine::Suivante), None);
        let (vide, b) = store_de(&[]);
        assert_eq!(vide.image_voisine(&b, Voisine::Suivante), None);
    }

    #[test]
    fn sans_numero_vient_apres_les_numerotes() {
        let (mut s, b) = store_de(&["libre", "img-5", "img-2"]);
        s.select_image("img-5".into(), false);
        assert_eq!(
            s.image_voisine(&b, Voisine::Suivante).as_deref(),
            Some("libre")
        );
        s.select_image("img-2".into(), false);
        assert_eq!(
            s.image_voisine(&b, Voisine::Precedente).as_deref(),
            Some("libre")
        );
        // L'anneau est le même ; seule l'entrée dit où il commence.
        s.clear_selection();
        assert_eq!(
            s.image_voisine(&b, Voisine::Suivante).as_deref(),
            Some("img-2")
        );
    }
}
