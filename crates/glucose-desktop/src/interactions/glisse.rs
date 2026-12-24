//! **Ce qui bouge sans la main glisse** (🐞 57 et 59, fiche 292) : la poussée d'une saisie, Aligner,
//! Distribuer, Normaliser, Empiler. La photo des places avant, celle d'après : ce qui a bougé se voit
//! encore où on le voyait, puis glisse — le document, lui, a déjà sa place vraie. Ce que la main
//! fait directement (glisser, flèches, Ctrl+Alt) ne passe jamais ici : la réponse à une main
//! est immédiate. Les annotations et les photos glissent (🐞 80) ; les dossiers, non.

use crate::app::GlucoseApp;

impl GlucoseApp {
    /// Joue `geste`, puis fait glisser ce qu'il a déplacé dans `board`.
    pub(crate) fn en_glissant<R>(&mut self, board: &str, geste: impl FnOnce(&mut Self) -> R) -> R {
        let avant = self.store.places_des_noeuds(board);
        let resultat = geste(self);
        let ms = self.horloge_ms();
        let mut glisse = false;
        for (qui, de, vers) in self.store.deplaces_depuis(board, &avant) {
            self.renderer.glissements.declarer(&qui, de, vers, ms);
            glisse = true;
        }
        if glisse {
            self.sonder();
        }
        resultat
    }
}
