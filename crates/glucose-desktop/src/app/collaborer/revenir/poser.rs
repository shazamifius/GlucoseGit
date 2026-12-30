//! **Le retour joué se pose à l'écran** (🐞 407) : le document, son histoire et la tenue de l'écrivain s'échangent, et l'on participe.

use super::jouer::{liberer, Fait, Joue, Sur};
use super::{consigner_le_retour, Retour, PAS_REVENU};
use crate::agents::publique::lien::EtatDuLien;
use crate::app::collaborer::Entree;
use crate::app::GlucoseApp;
use crate::boite_noire::enregistrement::travail::Travail;
use glucose_core::store::journal::par_propriete::Lecture;
use glucose_core::store::journal::Main;
use glucose_core::store::Arrivee;

impl GlucoseApp {
    /// **Ce canevas est-il à jour de sa salle ?** Non tant que le retour n'est pas posé en entier, document et histoire : ils
    /// arrivent d'un coup. Non plus sans réseau.
    pub fn canevas_a_jour(&self) -> bool {
        (self.lancement.agents.partage.as_ref()).is_some_and(|cp| {
            cp.a_tout_donne && !cp.entree.attend() && cp.lien.etat() == EtatDuLien::Relie
        })
    }

    /// **Pose ce retour.** Il vaut pour le document d'ici, tel qu'il est à cet instant.
    pub(super) fn poser_le_retour(&mut self, joue: Joue, sur: &Sur) {
        let partage = self.lancement.agents.partage.as_mut();
        let Some(retour) = partage.and_then(|cp| cp.retour.take()) else {
            return;
        };
        self.disque.touches = None;
        let Joue::Fait(fait) = joue else {
            return self.ne_pas_entrer();
        };
        let avant = self.souvenir_d_avant();
        self.reconnaitre_la_salle(&retour.connue, &retour.trouvee);
        let Fait {
            store,
            revenu,
            gestes,
        } = *fait;
        liberer(self.store.prendre_le_retour(store));
        self.sonder();
        let Some(revenu) = revenu else {
            self.lancement.agents.partage = None;
            self.ui.porte_ouverte = self.lancement.agents.publique.is_some();
            self.verser_le_retour(gestes);
            return self.dire_ce_qui_arrive_au_canevas(PAS_REVENU.into());
        };
        if let Some(cp) = self.lancement.agents.partage.as_mut() {
            cp.entree = Entree::Dedans;
            (self.chronique).noter_le_travail(Travail::SalleRetrouvee);
            // Revenu, le document est celui de la salle, lue d'ici : par champ (fiche 367).
            cp.borne.lecture = Lecture::ParChamp;
        }
        self.ecrire_le_retour(avant, revenu.de_l_absence.clone(), gestes);
        consigner_le_retour(sur.n, &revenu, retour.tours);
        let depuis = if sur.commun { retour.retenu.0 } else { 0 };
        self.dire_le_retour(&revenu, &retour, depuis);
        self.recevoir_ce_qui_a_suivi(*retour);
    }

    /// **Les lettres venues pendant qu'il se jouait** arrivent comme en direct : on est dedans, à la lettre d'avant elles.
    fn recevoir_ce_qui_a_suivi(&mut self, mut retour: Retour) {
        for (n, geste, de) in std::mem::take(&mut retour.arrivees) {
            let (id, main) = de.unwrap_or((String::new(), Main::Humain));
            self.store.recevoir(Arrivee { n, id, main, geste });
        }
        liberer(retour);
    }
}
