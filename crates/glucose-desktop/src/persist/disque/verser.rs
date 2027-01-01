//! **Les gestes d'un retour, versés sur un autre fil, entrent dans l'histoire** (🐞 407) : ce qui tient à l'écran se fait ici.

use crate::app::GlucoseApp;
use crate::interactions::script_disque::connu;
use crate::parente::rectifications;
use crate::persist::ecriture::versement::Versement;

impl GlucoseApp {
    /// **Les écrit d'un seul ordre.** Le document est déjà celui qu'ils ont fait.
    pub(crate) fn ecrire_ce_qui_est_verse(&mut self, v: Versement) {
        if !v.miens.is_empty() {
            self.ui.la_main_a_ecrit();
        }
        connu::suivre(
            &self.disque.accords_des_scripts,
            &self.nom_du_document(),
            &v.miens,
        );
        // RECTIF-1 : ce que ces gestes de l'humain rectifient, lu avant que l'IA ne se refasse.
        let rectifiees = rectifications::des_gestes(
            &v.miens,
            &self.store.project,
            (
                &self.renderer.sens_des_textes,
                &self.store.journal.des_agents,
            ),
        );
        let Some(ecriture) = self.disque.ecriture.as_mut() else {
            return;
        };
        ecriture.origines(&self.store.journal.provenances);
        let (rangs, instant) = (v.rangs.clone(), v.instant);
        ecriture.recevoir(v, &self.disque.objets);
        for r in rectifiees {
            ecriture.rectifier(Some(rangs[r.geste]), (&r.sujets, &r.texte), instant);
        }
        if !ecriture.brouillon {
            self.saved_version = self.store.version;
        }
    }
}

#[cfg(test)]
#[path = "verser_tests.rs"]
mod tests;
