//! **Les écrits voyagent avec leurs gestes** (fiche 269) :
//! sur un canevas partagé, l'écrit qu'une IA — ou lui, dans la
//! Time Machine — attache à un geste part dans la salle, nommé par la lettre de ce geste, et
//! s'attache chez chacun au même geste, signé de sa main. Sans cela, la Time Machine de l'autre
//! montrait le geste et taisait ce qu'on en avait compris.

use super::{Entree, GlucoseApp};
use glucose_core::store::journal::Main;

impl GlucoseApp {
    /// **Attache un écrit à un geste, de la main qui travaille** (NOTE-1) — une IA par
    /// `glucose_noter`, lui dans la Time Machine — : celui de rang `geste`, ou le dernier de cette
    /// main. Si ce geste porte un nom dans la salle, l'écrit y part ; un geste d'avant ce partage
    /// n'en a pas, et l'écrit reste ici, comme celui d'un geste qui touchait un rideau fermé. `None` :
    /// aucun fichier, aucune histoire.
    pub(crate) fn noter_un_geste(
        &mut self,
        geste: Option<usize>,
        texte: &str,
    ) -> Option<Result<usize, String>> {
        self.consigner();
        let main = self.store.journal.main.clone();
        let e = self.disque.ecriture.as_mut()?;
        let fait = e.noter(&main, (geste, texte), crate::persist::now_millis());
        let projet = &self.store.project;
        let nom = (fait.as_ref().ok()).and_then(|&rang| e.nom_a_dire(rang, projet));
        if let Some(nom) = nom.map(str::to_string) {
            if let Some(p) = self.store.partage.as_mut() {
                p.partager_un_ecrit(main, nom, texte.to_string());
            }
        }
        Some(fait)
    }

    /// **L'écrit d'un autre Glucose est arrivé** : il attend que son geste s'écrive ici. Le mien,
    /// revenu de la salle, y est déjà attaché.
    pub(super) fn un_ecrit_venu(&mut self, marque: &str, main: Main, geste: String, texte: String) {
        let partage = self.lancement.agents.partage.as_ref();
        if partage.is_none_or(|cp| cp.qui.marque == marque) {
            return;
        }
        // Son geste, arrivé avec lui, va s'écrire : le fichier qui le recevra existe dès maintenant.
        if self.disque.ecriture.is_none() && self.s_assurer_d_un_fichier().is_err() {
            return;
        }
        if let Some(e) = self.disque.ecriture.as_mut() {
            e.ecrit_venu(main, geste, texte);
        }
    }

    /// **Attache les écrits venus à leurs gestes**, une fois ceux-ci écrits. Ce que la salle a
    /// donné est tout écrit quand on est dedans et qu'aucun geste arrivé n'attend : un écrit encore
    /// sans geste vise ce qui précède notre entrée, et s'oublie.
    pub(crate) fn poser_les_ecrits_venus(&mut self) {
        let dedans =
            (self.lancement.agents.partage.as_ref()).is_some_and(|cp| cp.entree == Entree::Dedans);
        let tout_est_ecrit = dedans && !self.store.des_arrivees_attendent();
        let Some(e) = self.disque.ecriture.as_mut() else {
            return;
        };
        let poses = e.poser_les_ecrits_venus(tout_est_ecrit, crate::persist::now_millis());
        if !poses.is_empty() {
            self.compter_les_retours(&poses);
            self.lire_l_histoire();
            self.sonder();
        }
    }
}

#[cfg(test)]
mod tests;
