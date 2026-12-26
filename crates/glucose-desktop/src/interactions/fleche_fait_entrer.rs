//! **Relier à la main fait entrer** (🐞 359) : une flèche tirée, une seconde acceptée ou un bout rebranché entre un nœud posé
//! sur le bord d'une membrane et un nœud du dedans. La loi est au noyau (`Store::entrer_par_la_fleche`) ; ici, le nœud et ce
//! qu'il pousse glissent à leur place, dans le geste de la flèche. Une flèche posée par une IA ou par un appareil d'en face
//! ne range rien : seule la main qui relie le dit.

use crate::app::GlucoseApp;

impl GlucoseApp {
    /// Le nœud du bord que cette flèche relie au dedans entre, dans le geste ouvert.
    pub(crate) fn faire_entrer_par_la_fleche(&mut self, board: &str, fleche: &str) {
        self.en_glissant(board, |app| app.store.entrer_par_la_fleche(board, fleche));
    }
}

#[cfg(test)]
#[path = "fleche_fait_entrer_tests.rs"]
mod tests;
