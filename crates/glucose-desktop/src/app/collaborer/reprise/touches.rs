//! **Ce que les gestes d'ici ont touché depuis que la salle avait tout de ce document** (🐞 417, fiche 615) : au retour, ce qui
//! diffère d'elle sans qu'aucun y ait touché n'est pas un travail, et elle l'emporte.
//!
//! Le fichier le dit, lu sur le fil qui relit la salle ; ce qui s'écrit pendant ce temps s'y ajoute. Au moindre doute, rien :
//! tout ce qui diffère passe alors pour un travail.

use crate::app::GlucoseApp;
use glucose_core::persist::histoire;
use glucose_core::store::journal::{Ecrit, Edit, Transaction};
use glucose_core::store::Touches;

impl GlucoseApp {
    /// Combien de gestes le fichier portait la dernière fois que la salle avait tout de lui : maintenant, si rien n'attend. Un
    /// lecteur n'envoie rien : elle ne sait jamais ce qu'il a.
    pub(super) fn gestes_au_calme(&self) -> Option<usize> {
        let cp = self.lancement.agents.partage.as_ref()?;
        let calme = cp.code.peut_ecrire() && self.store.geste_que_tous_ont().is_some();
        match self.disque.ecriture.as_ref().filter(|_| calme) {
            Some(e) => Some(e.trace().gestes()),
            None => cp.borne.vu.calme,
        }
    }

    /// **Ce qu'il faut lire**, pour un autre fil. À partir d'ici, ce qui s'écrit se note à côté.
    pub(in crate::app::collaborer) fn touches_a_lire(
        &mut self,
    ) -> impl FnOnce() -> Option<Touches> + Send + 'static {
        self.consigner();
        self.disque.touches = Some(Touches::default());
        let calme = (self.lancement.agents.partage.as_ref()).and_then(|cp| cp.borne.vu.calme);
        let ecriture = (self.disque.ecriture.as_ref()).filter(|e| e.en_attente() == 0);
        let du_fichier = calme.zip(ecriture).map(|(calme, e)| {
            let ecrits = e.trace().gestes();
            // Rien depuis : le fichier n'a rien à dire, et ne se relit pas.
            let sur = (calme != ecrits).then(|| (e.synchroniser_plus_tard(), e.chemin.clone()));
            (calme, ecrits, sur)
        });
        move || {
            let (calme, ecrits, sur) = du_fichier?;
            let Some((sur, chemin)) = sur else {
                return Some(Touches::default());
            };
            sur.recv().ok()?.ok()?;
            let mut lu = std::io::BufReader::new(std::fs::File::open(chemin).ok()?);
            let ouvert = histoire::ouvrir(&mut lu).ok()?;
            (ouvert.gestes.len() >= ecrits).then_some(())?;
            histoire::touches_depuis(&mut lu, &ouvert, calme)
        }
    }

    /// Des gestes partent au fichier pendant que la salle se relit.
    pub(crate) fn noter_les_touches(&mut self, ecrits: &[Ecrit]) {
        let Some(touches) = self.disque.touches.as_mut().filter(|_| !ecrits.is_empty()) else {
            return;
        };
        let edits: Vec<Edit> = (ecrits.iter())
            .flat_map(|e| e.transaction.edits.iter().cloned())
            .collect();
        // Un déplacement se nomme en remontant depuis le document d'après : un geste encore ouvert l'a déjà changé.
        let deplace = (edits.iter()).any(|e| matches!(e, Edit::Translation { .. }));
        if deplace && self.store.in_live_edit() {
            self.disque.touches = None;
            return;
        }
        touches.apprendre(&Transaction { edits }.a_partager(&self.store.project));
    }
}
