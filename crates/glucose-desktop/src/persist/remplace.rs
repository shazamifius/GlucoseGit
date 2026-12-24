//! **Le document continue à côté de celui qu'un autre programme a mis à sa place** (🐞 281) : le scribe l'a fait
//! ([`super::scribe`]) ; ici, l'application le suit sous son nom neuf, et le dit.

use super::ecriture::Ecriture;
use super::scribe::Remplace;
use crate::app::GlucoseApp;
use std::path::Path;

fn nom(chemin: &Path) -> String {
    let nom = chemin.file_stem().unwrap_or(chemin.as_os_str());
    nom.to_string_lossy().into_owned()
}

impl GlucoseApp {
    /// À chaque tour de la boucle.
    pub(crate) fn suivre_le_remplacement(&mut self) {
        let ecriture = self.disque.ecriture.as_ref();
        let Some(Remplace { ancien, neuf }) = ecriture.and_then(Ecriture::prendre_le_remplacement)
        else {
            return;
        };
        if ancien == neuf {
            self.ui.show_alerte(format!(
                "« {} » a été effacé pendant que tu y travaillais : Glucose l'a remis, entier. Pour t'en défaire, \
                 ferme-le d'abord.",
                nom(&neuf)
            ));
            return;
        }
        let avant = self.nom_du_document();
        if let Some(e) = self.disque.ecriture.as_mut() {
            e.chemin.clone_from(&neuf);
        }
        self.ce_qui_est_pose_suit(&avant, &self.nom_du_document());
        self.la_salle_suit(Some(&ancien.display().to_string()), &neuf);
        if self.project_path.is_some() {
            self.retenir_le_document(&neuf);
            self.project_path = Some(neuf.clone());
        }
        self.sync_window_title();
        self.ui.show_alerte(format!(
            "Un autre programme a remplacé « {} » pendant que tu y travaillais, une synchronisation peut-être. Rien n'est \
             perdu : sa version garde ce nom, la tienne continue dans « {} », à côté.",
            nom(&ancien),
            nom(&neuf)
        ));
        self.sonder();
    }
}
