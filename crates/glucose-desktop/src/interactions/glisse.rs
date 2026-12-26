//! **Ce qui bouge sans la main glisse** (🐞 57 et 59, fiche 292) : la poussée d'une saisie, Aligner,
//! Distribuer, Normaliser, Empiler. La photo des places avant, celle d'après : ce qui a bougé se voit
//! encore où on le voyait, puis glisse — le document, lui, a déjà sa place vraie. Ce que la main
//! fait directement (glisser, flèches, Ctrl+Alt) ne passe jamais ici : la réponse à une main
//! est immédiate. Les annotations et les photos glissent (🐞 80) ; les dossiers, non.

use crate::app::GlucoseApp;
use glucose_core::store::pousser::Deplace;

impl GlucoseApp {
    /// Joue `geste`, puis fait glisser ce qu'il a déplacé dans `board`.
    pub(crate) fn en_glissant<R>(&mut self, board: &str, geste: impl FnOnce(&mut Self) -> R) -> R {
        let avant = self.store.places_des_noeuds(board);
        let resultat = geste(self);
        // Ce qui est revenu pendant ce geste est dans la différence : il ne glisse pas deux fois.
        self.store.prendre_les_revenus();
        let bouges = self.store.deplaces_depuis(board, &avant);
        self.declarer_les_glissades(bouges);
        resultat
    }

    /// **Ce que le départ d'un nœud a rendu à sa place y glisse** (POUSSEES-1), quel que soit le geste qui l'a fait partir :
    /// la main qui lâche, un effacement, une IA. Avant chaque image ; sans retour, rien n'est lu.
    pub(crate) fn faire_glisser_les_revenus(&mut self) {
        let revenus = self.store.prendre_les_revenus();
        self.declarer_les_glissades(revenus);
    }

    fn declarer_les_glissades(&mut self, bouges: Vec<Deplace>) {
        if bouges.is_empty() {
            return;
        }
        let ms = self.horloge_ms();
        for (qui, de, vers) in bouges {
            self.renderer.glissements.declarer(&qui, de, vers, ms);
        }
        self.sonder();
    }
}
