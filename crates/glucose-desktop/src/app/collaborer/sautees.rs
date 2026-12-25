//! Ce que le canevas partagé dit des gestes que la salle a sautés (🐞 83, fiche 337).

use super::croisements::ce_qui_n_a_pas_tenu;
use crate::app::GlucoseApp;
use glucose_core::store::journal::partage::Rencontre;
use glucose_core::store::Croisement;

/// **Le refus de la salle à un code qui ne fait que lire** (`outils/porte/src/salle.js`) : le seul
/// qu'un geste valide puisse recevoir, et il vaut pour tous les suivants.
const REFUS_DU_LECTEUR: &str = "ce code ne fait que lire";

/// Ce que l'écran dit d'une membrane revenue.
const PORTE_REPOSEE: &str =
    "Un autre avait retiré la membrane où vit ton rideau : elle est revenue.";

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

    /// **Ce que les autres viennent de changer ici** : une membrane revenue parce qu'un de mes rideaux personnels y vit,
    /// puis ce qui n'a pas tenu. D'elle, la rencontre dirait qu'on l'a remplacée : elle se tait.
    pub(in crate::app) fn dire_les_croisements(
        &mut self,
        mut croises: Vec<Croisement>,
        defaits: usize,
    ) {
        let p = self.store.partage.as_mut();
        let revenues = p.map_or_else(Vec::new, |p| std::mem::take(&mut p.portes_reposees));
        croises.retain(
            |c| !matches!(&c.rencontre, Rencontre::Conflit(nom, _) if revenues.contains(nom)),
        );
        let porte = (!revenues.is_empty()).then(|| PORTE_REPOSEE.to_string());
        let reste = ce_qui_n_a_pas_tenu(&croises, &self.store.project, defaits, &self.ui.clavier);
        let rideaux = self.dire_les_rideaux();
        let phrases: Vec<String> = (porte.into_iter().chain(reste)).chain(rideaux).collect();
        if !phrases.is_empty() {
            self.ui.show_toast_a_lire(phrases.join("\n"));
        }
    }
}
