//! Ce que le canevas partagé dit des gestes que la salle a sautés (🐞 83, fiche 337).

use crate::app::GlucoseApp;

/// **Le refus de la salle à un code qui ne fait que lire** (`outils/porte/src/salle.js`) : le seul
/// qu'un geste valide puisse recevoir, et il vaut pour tous les suivants.
const REFUS_DU_LECTEUR: &str = "ce code ne fait que lire";

impl GlucoseApp {
    /// **La salle refuse** : la raison se dit ; si c'est qu'on ne peut plus écrire, ce Glucose
    /// devient lecteur, et ses gestes en attente se défont — l'écran le dit comme pour un lecteur.
    pub(super) fn la_salle_refuse(&mut self, pourquoi: &str) {
        crate::dire_erreur!("[Glucose] la salle refuse : {pourquoi}");
        if pourquoi == REFUS_DU_LECTEUR {
            self.store.la_salle_refuse_d_ecrire();
            self.sonder();
        }
        if pourquoi.starts_with("message inconnu") {
            self.le_relais_n_efface_pas();
        }
    }

    /// **Mes gestes que la salle a sautés** (🐞 83, fiche 337) : ceux qui repartent se disent dans la
    /// sortie ; ce que rien ne refait (la base d'un canevas) se dit aussi à l'écran.
    pub(super) fn dire_les_sautees(&mut self) {
        let (reparties, perdues) = self.store.prendre_les_sautees();
        if reparties > 0 {
            crate::dire!(
                "[Glucose] canevas partagé : {reparties} geste(s) que la salle n'avait pas reçus repartent"
            );
        }
        if perdues > 0 {
            crate::dire!(
                "[Glucose] canevas partagé : {perdues} geste(s) perdus en route : rien d'ici ne les refait"
            );
            self.dire_ce_qui_arrive_au_canevas(format!(
                "{perdues} geste(s) n'ont pas atteint tes autres appareils"
            ));
        }
    }
}
