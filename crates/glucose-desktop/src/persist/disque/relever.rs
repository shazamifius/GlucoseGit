//! **Le fil d'écriture est tombé : il se relève** (🐞 115). Une erreur de Glucose l'arrête ; tout ce qu'on lui confiait ensuite
//! se perdait, sous un document qui se disait enregistré.
//!
//! Son fichier est entier : rien ne s'y dit écrit avant d'être poussé. On le rouvre donc, avec son histoire et ses photos, et
//! l'état qu'on voit s'y écrit d'un bloc, comme après une ouverture qui a ajusté quelque chose (🐞 239) : ce que le fil n'a
//! pas pris y est. Rien ne se demande, et rien ne se double.

use crate::app::GlucoseApp;
use crate::persist::ecriture::{attente, trace::Trace, Ecriture};
use glucose_core::persist::histoire;
use std::path::Path;

impl GlucoseApp {
    fn son_fil_est_tombe(&self) -> bool {
        (self.disque.ecriture.as_ref()).is_some_and(|e| !e.vit())
    }

    /// Avant d'enregistrer, de quitter, de fermer.
    pub(crate) fn relever_le_scribe(&mut self) {
        if self.son_fil_est_tombe() {
            // Ce que le journal tient encore est déjà dans ce qu'on voit : écrit ensuite, il compterait double.
            self.consigner();
            self.rouvrir_l_ecriture();
        }
    }

    /// Le même, le journal vidé. Un geste encore ouvert a déjà changé le document : on attend qu'il se ferme.
    pub(super) fn rouvrir_l_ecriture(&mut self) {
        if !self.son_fil_est_tombe() || self.store.in_live_edit() {
            return;
        }
        let Some(morte) = self.disque.ecriture.take() else {
            return;
        };
        let (chemin, brouillon) = (morte.chemin.clone(), morte.brouillon);
        let naissance = morte.naissance();
        drop(morte); // Son fil a fini de tomber, et lâché le fichier.
        match self.reprendre_ou_il_est_tombe(&chemin, naissance) {
            Ok(mut e) => {
                e.brouillon = brouillon;
                self.disque.ecriture = Some(e);
                self.sceller_ce_qui_attend();
            }
            Err(e) => {
                self.rester_sans_son_fichier(&chemin, false);
                self.dire_l_echec(&e);
            }
        }
    }

    fn reprendre_ou_il_est_tombe(
        &self,
        chemin: &Path,
        naissance: Trace,
    ) -> Result<Ecriture, String> {
        let (objets, saisies) = (&self.disque.objets, self.disque.brouillons.as_path());
        attente::rendre(chemin, saisies)?;
        let f = std::fs::File::open(chemin).map_err(|e| e.to_string())?;
        let ouvert =
            histoire::ouvrir(&mut std::io::BufReader::new(f)).map_err(|e| e.to_string())?;
        if ouvert.geste_en_echec.is_some() || !naissance.est_dans(&ouvert) {
            return Err(format!("{} n'est plus ce document", chemin.display()));
        }
        let ici = chemin.to_path_buf();
        let (mut e, _) = Ecriture::reprendre(&ouvert, ici, objets, (saisies, false))?;
        super::porter_ses_tranches(objets, &ouvert);
        e.reprendre_ses_images(&ouvert, saisies, objets);
        e.partir_de(&ouvert.projet, &self.store.project);
        e.ecrire_l_ajuste();
        Ok(e)
    }

    /// **Attend que le disque ait tout.** Un fil qui tombe en route se relève, une fois ; sans fichier ensuite, le document se
    /// dit modifié ([`Self::rester_sans_son_fichier`]).
    pub(crate) fn attendre_le_disque(&mut self) -> Result<(), String> {
        self.relever_le_scribe();
        let attendre =
            |app: &Self| (app.disque.ecriture.as_ref()).map_or(Ok(()), Ecriture::synchroniser);
        let fait = attendre(self);
        if fait.is_ok() || !self.son_fil_est_tombe() {
            return fait;
        }
        self.relever_le_scribe();
        attendre(self)
    }
}
