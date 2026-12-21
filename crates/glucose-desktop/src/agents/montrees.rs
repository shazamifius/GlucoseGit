//! **Ce qu'un agent lit d'un texte est ce que l'humain voit** (🐞 203, fiche 442 ; sa règle : « un
//! Glucose se lit par un humain ET par une IA de quasi la même façon — impérativement »).
//!
//! Le noyau décrit un nœud par sa boîte enregistrée : il n'a pas de polices. Avant chaque ordre d'un
//! agent, le bureau pose la hauteur que montre chaque texte du tableau visé, quand elle n'est pas la
//! sienne (`Store::hauteurs_montrees`), par la loi du dessin (`hauteur_montree`, celle de
//! `card::boite_montree`) ; il la retire après. Les lectures de la porte et ses places libres la
//! lisent : une IA ne pose plus un nœud sous un texte grandi quand la photo qui le plafonnait s'en
//! va.

use crate::app::GlucoseApp;
use crate::renderer::card::boite_montree;
use glucose_core::store::pousser::{hauteur_montree, murs_du_tableau};
use glucose_core::types::Annotation;

impl GlucoseApp {
    /// Pose les hauteurs montrées des textes du tableau `board` qui ne montrent pas leur boîte.
    pub(crate) fn poser_les_hauteurs_montrees(&mut self, board: &str) {
        let r = &self.renderer;
        let polices @ (typo, math, memoire) = (&r.typography, &r.math, &r.mises_en_page);
        let edition = self.editing_session.as_ref();
        let Some(tableau) = self.store.board(board) else {
            return;
        };
        let murs = murs_du_tableau(tableau);
        let montrees = (tableau.annotations_avec_rang())
            .filter_map(|(_, a)| {
                let Annotation::Text { text, .. } = a else {
                    return None;
                };
                let ecrite = a.rect()?;
                // Celui qu'on écrit se mesure sur sa saisie ; les autres, par leur hauteur retenue.
                let montree = match edition.filter(|e| e.ann_id == a.id()) {
                    Some(_) => boite_montree(polices, a, edition, &murs)?.height,
                    None => {
                        let besoin = memoire.besoin((typo, math), a.id(), text, ecrite.width);
                        hauteur_montree(ecrite, besoin, &murs)
                    }
                };
                (montree != ecrite.height).then(|| (a.id().to_string(), montree))
            })
            .collect();
        self.store.hauteurs_montrees = montrees;
    }
}
