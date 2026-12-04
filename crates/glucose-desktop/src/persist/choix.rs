//! **Ce qu'on choisit dans un sélecteur de fichiers, et ce qui suit** (DIAL-2, fiche 58).
//!
//! Le sélecteur s'ouvre sur un fil à lui ([`crate::dialogue`]) ; Glucose continue de se
//! dessiner. Le choix revient plus tard, avec sa **demande** — ce qu'il doit déclencher. C'est
//! la forme des questions dessinées (POPUP-1) : une suite, pas un retour. Renoncer ne déclenche
//! rien, sinon le report d'une mise à jour qui attendait l'enregistrement.

use crate::app::GlucoseApp;
use crate::persist::close::{Apres, Ensuite, Puis};
use std::path::PathBuf;

/// **Ce que le choix déclenchera.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Demande {
    /// Ouvrir ce document à la place de celui qu'on regarde (`Ctrl+O`) — le travail sans nom
    /// qu'on quitte pose d'abord sa question (BROUILLON-1).
    Ouvrir,
    /// Ajouter ce document dans de nouveaux onglets.
    AjouterUnDocument,
    /// Poser ces images.
    ImporterDesImages,
    /// Le dossier de la copie de secours en `.md`.
    DossierDeLaCopie,
    /// Lâcher ce dossier là où l'on regarde : son miroir (DISQUE-1).
    DossierDuDisque,
    /// Enregistrer le document ici, puis ce qui suit.
    Enregistrer(Puis),
    /// Écrire ces octets d'image ici, sous cette extension s'il n'en a pas.
    EnregistrerLImage(Vec<u8>, &'static str),
    /// Relier ce nœud, dont le fichier lié est introuvable, à celui-ci (ABSENT-1).
    Retrouver { board: String, id: String },
    /// Exporter le tableau ici.
    Exporter,
    /// Exporter le storyboard courant en planches ici — un PDF, ou des images (fiche 68).
    Planches,
}

impl GlucoseApp {
    /// **Un choix revient** : sa demande part — ou, si l'on a renoncé, rien.
    pub(crate) fn suivre_le_choix(&mut self, demande: Demande, choisi: Option<Vec<PathBuf>>) {
        let Some(chemins) = choisi.filter(|c| !c.is_empty()) else {
            // La mise à jour attendait l'enregistrement : elle est reportée, et le dit.
            if matches!(
                demande,
                Demande::Enregistrer(Puis::Fermer(Apres::Installer(_)))
            ) {
                self.reporter_la_mise_a_jour();
            }
            return;
        };
        let premier = chemins[0].clone();
        match demande {
            Demande::Ouvrir => self.laisser_puis(Ensuite::Ouvrir(premier)),
            Demande::AjouterUnDocument => self.ajouter_un_document(&premier),
            Demande::ImporterDesImages => self.importer_des_fichiers(&chemins),
            Demande::DossierDuDisque => self.drop_files(&chemins),
            Demande::DossierDeLaCopie => self.allumer_la_copie_md(premier),
            Demande::Retrouver { board, id } => self.relier_au_fichier(&board, &id, &premier),
            Demande::Enregistrer(puis) => {
                self.save_to(crate::persist::with_glucose_extension(premier));
                self.apres_l_enregistrement(puis);
            }
            Demande::EnregistrerLImage(octets, extension) => {
                self.ecrire_l_image_choisie(premier, &octets, extension);
            }
            Demande::Exporter => self.exporter_vers(premier),
            Demande::Planches => self.exporter_les_planches_vers(premier),
        }
        self.mark_dirty();
    }
}

#[cfg(test)]
mod tests;
