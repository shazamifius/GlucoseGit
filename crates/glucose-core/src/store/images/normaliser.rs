//! **NORMALISER — les images choisies à la même mesure** (fiche 226 ; le « Normalize » de
//! PureRef) : la même hauteur, la même largeur, le même plus grand côté, la même aire ou la même
//! échelle. Chacune garde sa forme et son centre — une image est ancrée en son centre —, et
//! grandit ou rapetisse d'un seul facteur.
//!
//! **La mesure commune est leur moyenne géométrique** : aucune image n'est la référence, et les
//! facteurs se compensent (leur produit vaut 1) — l'ensemble ne grossit ni ne maigrit, il
//! s'égalise. La moyenne ordinaire ferait grandir un ensemble où une seule image est très grande.
//! PureRef offre aussi « la première choisie » (son menu, « From first ») : le choix de Glucose
//! garde son ordre, la porte est ouverte s'il la demande — un réglage de plus, pas avant.
//!
//! Une image verrouillée ne change pas et ne compte pas ; une image qu'on ne sait pas mesurer non
//! plus (l'échelle d'une image dont on ne connaît pas l'original).

use super::super::Store;
use crate::types::Mesure;

impl Store {
    /// **Normaliser changerait-il quelque chose ?** Une image mesurable pas encore à la mesure
    /// commune — il en faut donc deux : sinon la palette ne le propose pas (APPLIQUE-1).
    pub fn peut_normaliser_la_selection(&self, board_id: &str, mesure: Mesure) -> bool {
        !self.normalisation(board_id, mesure).is_empty()
    }

    /// **Normalise les images choisies**, en un seul geste ; rend combien ont changé.
    pub fn normaliser_la_selection(&mut self, board_id: &str, mesure: Mesure) -> usize {
        let facteurs = self.normalisation(board_id, mesure);
        if facteurs.is_empty() {
            return 0;
        }
        self.begin_live_edit();
        for (id, k) in &facteurs {
            self.update_image(board_id, id, |img| {
                img.width *= k;
                img.height *= k;
            });
        }
        self.end_live_edit();
        facteurs.len()
    }

    /// Chaque image qui change, et son facteur.
    fn normalisation(&self, board_id: &str, mesure: Mesure) -> Vec<(String, f64)> {
        let longueurs: Vec<(&str, f64)> = (self.selected_image_ids.iter())
            .filter_map(|id| self.image(board_id, id))
            .filter(|i| !i.locked)
            .filter_map(|i| Some((i.id.as_str(), i.longueur(mesure)?)))
            .collect();
        // Ni garde du nombre, ni cas à part : une image seule est déjà à sa propre moyenne, et
        // rien ne change.
        let n = longueurs.len() as f64;
        let commune = (longueurs.iter().map(|(_, l)| l.ln()).sum::<f64>() / n).exp();
        longueurs
            .into_iter()
            .map(|(id, l)| (id.to_string(), commune / l))
            // Déjà à la mesure, au flottant près : renormaliser ne refait pas un geste vide.
            .filter(|(_, k)| (k - 1.0).abs() > 1e-9)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::BoardImage;

    fn store_de(images: &[(&str, f64, f64)]) -> (Store, String, Vec<String>) {
        let mut store = Store::new("normaliser");
        let board = store.project.active_board_id.clone();
        for &(id, w, h) in images {
            let mut img = BoardImage::new(id, 100.0, 50.0, w, h);
            (img.original_width, img.original_height) = (w * 4.0, h * 4.0);
            store.add_image(&board, img);
        }
        store.journal.clear();
        let ids: Vec<String> = images.iter().map(|(id, ..)| id.to_string()).collect();
        store.selected_image_ids = ids.clone().into();
        (store, board, ids)
    }

    fn boite(s: &Store, board: &str, id: &str) -> (f64, f64, f64, f64) {
        let i = s.image(board, id).expect("là");
        (i.x, i.y, i.width, i.height)
    }

    fn proche(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn la_hauteur_commune_est_la_moyenne_geometrique_et_le_centre_reste() {
        let (mut s, b, _) = store_de(&[("a", 300.0, 100.0), ("b", 100.0, 400.0)]);
        assert_eq!(s.normaliser_la_selection(&b, Mesure::Hauteur), 2);
        let (x, y, w, h) = boite(&s, &b, "a");
        assert!(
            proche(h, 200.0) && proche(w, 600.0),
            "racine de 100 × 400 ; la forme gardée"
        );
        assert_eq!((x, y), (100.0, 50.0), "le centre ne bouge pas");
        let (_, _, w, h) = boite(&s, &b, "b");
        assert!(proche(h, 200.0) && proche(w, 50.0));
        assert!(
            !s.peut_normaliser_la_selection(&b, Mesure::Hauteur),
            "déjà fait"
        );
    }

    #[test]
    fn chaque_mesure_se_rend_egale() {
        for mesure in [
            Mesure::Largeur,
            Mesure::Taille,
            Mesure::Aire,
            Mesure::Echelle,
        ] {
            let (mut s, b, ids) =
                store_de(&[("a", 300.0, 100.0), ("b", 100.0, 400.0), ("c", 50.0, 60.0)]);
            if mesure == Mesure::Echelle {
                s.update_image(&b, "c", |i| i.original_width *= 3.0);
            }
            assert_eq!(s.normaliser_la_selection(&b, mesure), 3, "{mesure:?}");
            let l: Vec<f64> = ids
                .iter()
                .map(|id| {
                    s.image(&b, id)
                        .and_then(|i| i.longueur(mesure))
                        .expect("mesurable")
                })
                .collect();
            assert!(
                proche(l[0], l[1]) && proche(l[1], l[2]),
                "{mesure:?} : {l:?}"
            );
        }
    }

    #[test]
    fn les_longueurs_d_une_image() {
        let mut i = BoardImage::new("a", 0.0, 0.0, 300.0, 100.0);
        (i.original_width, i.original_height) = (1200.0, 400.0);
        let l = |m| i.longueur(m).expect("mesurable");
        assert_eq!((l(Mesure::Hauteur), l(Mesure::Largeur)), (100.0, 300.0));
        assert_eq!(l(Mesure::Taille), 300.0, "le plus grand côté");
        assert!(
            (l(Mesure::Aire) - 30_000f64.sqrt()).abs() < 1e-9,
            "la racine de l'aire"
        );
        assert_eq!(
            l(Mesure::Echelle),
            0.25,
            "un pixel de l'original couvre un quart d'unité"
        );
        i.original_width = 0.0;
        i.original_height = 0.0;
        assert_eq!(i.longueur(Mesure::Echelle), None, "un original inconnu");
    }

    #[test]
    fn le_verrou_garde_et_une_seule_image_ne_se_normalise_pas() {
        let (mut s, b, _) = store_de(&[("a", 300.0, 100.0), ("b", 100.0, 400.0)]);
        s.update_image(&b, "b", |i| i.locked = true);
        assert!(
            !s.peut_normaliser_la_selection(&b, Mesure::Hauteur),
            "une seule libre"
        );
        assert_eq!(s.normaliser_la_selection(&b, Mesure::Hauteur), 0);
        assert_eq!(boite(&s, &b, "b").3, 400.0);
    }
}
