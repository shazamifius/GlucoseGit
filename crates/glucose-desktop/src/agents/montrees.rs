//! **Ce qu'un agent lit d'un texte est ce que l'humain voit** (🐞 203, fiche 442 ; la règle : « un
//! Glucose se lit par un humain ET par une IA de quasi la même façon — impérativement »).
//!
//! Le noyau décrit un nœud par sa boîte enregistrée : il n'a pas de polices. Avant chaque ordre d'un
//! agent, le bureau pose la hauteur que montre chaque texte du tableau visé, quand elle n'est pas la
//! sienne (`Store::hauteurs_montrees`), par la loi du dessin (`hauteur_montree`, celle de
//! `card::boite_montree`) ; il la retire après. Les lectures de la porte et ses places libres la
//! lisent : une IA ne pose plus un nœud sous un texte grandi quand la photo qui le plafonnait s'en
//! va.

use crate::app::GlucoseApp;

/// Ce que rend un appel qui attend une mesure : personne ne le lit, il se rejoue.
pub(crate) const A_MESURER: &str = "un texte reste à mesurer";

impl GlucoseApp {
    /// Pose les hauteurs montrées des textes du tableau `board` qui ne montrent pas leur boîte.
    ///
    /// Refuse quand une hauteur reste à mesurer ailleurs (🐞 481) : l'appel s'arrête, et se rejouera.
    pub(crate) fn poser_les_hauteurs_montrees(&mut self, board: &str) -> Result<(), String> {
        let Some(tableau) = self.store.board(board) else {
            return Ok(());
        };
        let edition = self.editing_session.as_ref();
        self.store.hauteurs_montrees = self.renderer.hauteurs_montrees(tableau, edition);
        let memoire = &self.renderer.mises_en_page;
        memoire.les_noeuds_ont_pris_les_leurs();
        if memoire.il_en_manque() {
            self.store.hauteurs_montrees.clear();
            return Err(A_MESURER.into());
        }
        Ok(())
    }
}
