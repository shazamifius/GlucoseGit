//! Ce que le canevas partagé dit des gestes que la salle a sautés (🐞 83, fiche 337).

use crate::app::GlucoseApp;

impl GlucoseApp {
    /// **Mes gestes que la salle a sautés** (🐞 83, fiche 337) : ceux qui repartent se disent dans la
    /// sortie ; un geste perdu — sauté deux fois — se dit aussi à l'écran : il n'est pas sur ses
    /// autres appareils.
    pub(super) fn dire_les_sautees(&mut self) {
        let (reparties, perdues) = self.store.prendre_les_sautees();
        if reparties > 0 {
            crate::dire!(
                "[Glucose] canevas partagé : {reparties} geste(s) que la salle n'avait pas reçus repartent"
            );
        }
        if perdues > 0 {
            crate::dire!(
                "[Glucose] canevas partagé : {perdues} geste(s) perdus en route : la salle les a sautés deux fois"
            );
            self.dire_ce_qui_arrive_au_canevas(format!(
                "{perdues} geste(s) n'ont pas atteint tes autres appareils"
            ));
        }
    }
}
