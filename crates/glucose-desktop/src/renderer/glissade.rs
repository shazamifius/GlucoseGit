//! **Les nœuds poussés se voient à leur place vue** (🐞 57, fiche 292 ; les photos, 🐞 80) : pour
//! chaque image, la liste des nœuds dont la place vue n'est pas la vraie, que [`ViewPass::vues`]
//! donne à toute la peinture. Le document n'est jamais touché : on copie le nœud, on le décale.

use super::Renderer;
use glucose_core::quadtree::{noeud_au_rang, Noeud, Vu};
use glucose_core::types::Annotation;

/// **Le nœud `id` s'il est bien à ce rang, copié et décalé** : un rang d'un index en retard ne fait
/// pas glisser le mauvais nœud. Un dossier ne glisse pas.
fn decale(
    board: &glucose_core::types::Board,
    rang: u32,
    id: &str,
    (dx, dy): (f64, f64),
) -> Option<Vu> {
    match noeud_au_rang(board, rang).filter(|n| n.id() == id)? {
        Noeud::Image(img) => {
            let mut vue = img.clone();
            (vue.x, vue.y) = (vue.x + dx, vue.y + dy);
            Some(Vu::Image(vue))
        }
        Noeud::Annotation(ann) => {
            let mut vue = ann.clone();
            vue.translate(dx, dy);
            Some(Vu::Annotation(vue))
        }
        Noeud::Dossier(_) => None,
    }
}

impl Renderer {
    /// **Les nœuds qui glissent**, copiés à leur place vue, triés par rang. On part de ceux qui glissent, non de ce qui se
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
    ) -> Vec<(u32, Vu)> {
        // La minimisée du focus se voit à son cadre vu de l'intérieur : une place vue comme une autre.
        let cadre = self.cadre_du_focus(store);
        let Some(ms) = self.horloge_ms else {
            return cadre.into_iter().collect();
        };
        let Some(board) = self.cible(store).filter(|_| !self.glissements.est_vide()) else {
            return cadre.into_iter().collect();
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
        let mut vues: Vec<(u32, Vu)> = self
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
                Some((rang, decale(board, rang, id, (dx, dy))?))
            })
            .collect();
        vues.extend(cadre.filter(|(rang, _)| !vues.iter().any(|v| v.0 == *rang)));
        vues.sort_by_key(|v| v.0);
        vues
    }

    /// **La minimisée du focus, à son cadre vu de l'intérieur** (le chef, 10/12, sur la note de
    /// Mary : « en mode focus on s'apercevra de rien ») : une copie dont la boîte est sa boîte
    /// dessinée (`membrane_reduite::boite_dessinee`) — même coin, à l'échelle 1. Son contenu, montré
    /// à l'échelle 1, tient dedans ; le document garde la boîte.
    fn cadre_du_focus(&self, store: &glucose_core::store::Store) -> Option<(u32, Vu)> {
        let carte = self.reduites.carte()?;
        let (id, _) = carte.cadre_du_focus.as_ref()?;
        let board = self.cible(store)?;
        let rang = self.spatial_hash.rang_de(id)?;
        let Noeud::Annotation(ann) = noeud_au_rang(board, rang).filter(|n| n.id() == id)? else {
            return None;
        };
        let cadre = glucose_core::membrane_reduite::boite_dessinee(Some(carte), id, ann.rect()?);
        let mut vue = ann.clone();
        // Le cadre grandit autour du point fixe (le coin intérieur) : son coin bouge aussi.
        if let Annotation::Membrane {
            x,
            y,
            width,
            height,
            ..
        } = &mut vue
        {
            (*x, *y) = (cadre.left, cadre.top);
            (*width, *height) = (cadre.width, cadre.height);
        }
        Some((rang, Vu::Annotation(vue)))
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
            let vue = decale(board, rang, id, self.glissements.decalage(id, ms))?;
            let boite = super::arrow::obstacle(vue.noeud());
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
