//! **Les nœuds poussés se voient à leur place vue** (🐞 57, fiche 292) : pour chaque image, la
//! liste des annotations dont la place vue n'est pas la vraie, que [`ViewPass::vues`] donne à
//! toute la peinture. Le document n'est jamais touché : on copie l'annotation, on la décale.

use super::Renderer;
use glucose_core::types::Annotation;

impl Renderer {
    /// **Les annotations qui glissent**, copiées à leur place vue, triées par indice dans les
    /// annotations du tableau (et non par rang). On part de ceux qui glissent, non de ce qui se
    /// voit : une flèche visible peut viser une carte qui glisse hors de l'écran, et lit sa place
    /// vue. Vide — sans rien parcourir — quand rien ne glisse ou quand l'horloge n'est pas posée
    /// (export, épreuves : tout se voit alors à sa place vraie).
    ///
    /// **Le travail de l'image se compte en ce qui se voit, jamais en ce qui bouge** (🐞 69, 10/12) :
    /// avec `visibles` (les rangs que l'écran retient), on ne copie que les glissants dont le rang
    /// est retenu (la requête s'élargit déjà de la plus grande glissade) et ceux qu'une flèche
    /// visible vise ; poussées par la poignée d'une étirée, quatre mille cartes glissaient et la
    /// copie seule coûtait 2 ms par image. `None` : toutes (la sonde, les sous-vues des minimisées).
    pub(crate) fn vues_en_glissade(
        &self,
        store: &glucose_core::store::Store,
        visibles: Option<&[u32]>,
    ) -> Vec<(u32, Annotation)> {
        let Some(ms) = self.horloge_ms else {
            return Vec::new();
        };
        let Some(board) = self.cible(store).filter(|_| !self.glissements.est_vide()) else {
            return Vec::new();
        };
        // Les extrémités des flèches qu'on voit : une flèche visible peut viser une carte qui glisse
        // hors de l'écran, et lit sa place vue.
        let visees: std::collections::HashSet<&str> = visibles
            .map(|rangs| {
                glucose_core::quadtree::Visibles::nouvelles(rangs, board)
                    .annotations()
                    .filter_map(|a| match a {
                        Annotation::Arrow {
                            source_id,
                            target_id,
                            ..
                        } => Some([source_id.as_deref(), target_id.as_deref()]),
                        _ => None,
                    })
                    .flatten()
                    .flatten()
                    .collect()
            })
            .unwrap_or_default();
        let mut vues: Vec<(u32, Annotation)> = self
            .glissements
            .ids()
            .filter_map(|id| {
                let (dx, dy) = self.glissements.decalage(id, ms);
                if dx == 0.0 && dy == 0.0 {
                    return None;
                }
                let rang = self.spatial_hash.rang_de(id)?;
                if visibles.is_some_and(|r| r.binary_search(&rang).is_err() && !visees.contains(id))
                {
                    return None;
                }
                let (i, ann) = glucose_core::quadtree::annotation_au_rang(board, rang, id)?;
                let mut vue = ann.clone();
                vue.translate(dx, dy);
                Some((i, vue))
            })
            .collect();
        vues.sort_by_key(|v| v.0);
        vues
    }

    /// **Les nœuds que la glissade déplace, pour les itinéraires des flèches** : `(rang, boîte
    /// d'obstacle à la place vue)`, ceux qui finissent d'arriver compris — leur dernière place
    /// vue est la vraie, et les chemins calculés pour l'image d'avant sont à refaire.
    pub(super) fn touches_de_la_glissade(
        &self,
        store: &glucose_core::store::Store,
    ) -> Vec<(u32, Option<glucose_core::geometry::Rect>)> {
        self.touches_de(store, self.glissements.ids())
    }

    fn touches_de<'a>(
        &self,
        store: &glucose_core::store::Store,
        ids: impl Iterator<Item = &'a str>,
    ) -> Vec<(u32, Option<glucose_core::geometry::Rect>)> {
        let (Some(ms), Some(board)) = (self.horloge_ms, self.cible(store)) else {
            return Vec::new();
        };
        ids.filter_map(|id| {
            let rang = self.spatial_hash.rang_de(id)?;
            let (_, ann) = glucose_core::quadtree::annotation_au_rang(board, rang, id)?;
            let (dx, dy) = self.glissements.decalage(id, ms);
            let mut vue = ann.clone();
            vue.translate(dx, dy);
            let boite = super::arrow::obstacle(glucose_core::quadtree::Noeud::Annotation(&vue));
            Some((rang, boite))
        })
        .collect()
    }

    /// **Le réveil des glissades** (🐞 57) : vrai tant qu'elles courent, et une fois de plus
    /// quand elles viennent de finir. Celles qui finissent sont oubliées ici : leurs itinéraires,
    /// calculés à leur dernière place vue, se refont pour la vraie.
    pub(crate) fn demande_une_image_de_glissade(
        &mut self,
        store: &glucose_core::store::Store,
        ms: f64,
    ) -> bool {
        let avant: Vec<String> = self.glissements.ids().map(str::to_owned).collect();
        let demande = self.glissements.demande_une_image(ms);
        // Les échelles des minimisées qui s'animent se réveillent au même tour (fiche 278).
        let echelles = self.reduites.demande_une_image(ms);
        let arrivees: Vec<&str> = (avant.iter().map(String::as_str))
            .filter(|id| self.glissements.decalage(id, ms) == (0.0, 0.0))
            .collect();
        if !arrivees.is_empty() {
            let touches = self.touches_de(store, arrivees.into_iter());
            self.itineraires.oublier_les_touches(&touches);
        }
        demande || echelles
    }
}
