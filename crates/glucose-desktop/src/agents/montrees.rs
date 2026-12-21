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

impl GlucoseApp {
    /// Pose les hauteurs montrées des textes du tableau `board` qui ne montrent pas leur boîte.
    pub(crate) fn poser_les_hauteurs_montrees(&mut self, board: &str) {
        let Some(tableau) = self.store.board(board) else {
            return;
        };
        let edition = self.editing_session.as_ref();
        self.store.hauteurs_montrees = self.renderer.hauteurs_montrees(tableau, edition);
    }
}
