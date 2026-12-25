//! **Ce qu'on choisit dans un sélecteur de fichiers, et ce qui suit** (DIAL-2, fiche 58).
//!
//! Le sélecteur s'ouvre sur un fil à lui ([`crate::dialogue`]) ; Glucose continue de se
//! dessiner. Le choix revient plus tard, avec sa **demande** — ce qu'il doit déclencher. C'est
//! la forme des questions dessinées (POPUP-1) : une suite, pas un retour. Renoncer ne déclenche
//! rien, sinon le report d'une mise à jour qui attendait l'enregistrement.

use crate::app::GlucoseApp;
use crate::interactions::endroit::Endroit;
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
    /// Poser ces images là où l'import a été demandé.
    ImporterDesImages(Endroit),
    /// Le dossier de la copie de secours en `.md`.
    DossierDeLaCopie,
    /// Lâcher ce dossier là où l'on regarde : son miroir (DISQUE-1).
    DossierDuDisque(Endroit),
    /// Enregistrer le document ici, puis ce qui suit.
    Enregistrer(Puis),
    /// Écrire ces octets d'image ici, sous cette extension s'il n'en a pas.
    EnregistrerLImage(Vec<u8>, &'static str),
    /// Écrire ce script ici, et retenir que c'est son fichier (fiche 486).
    EnregistrerLeScript(crate::interactions::script_disque::Script),
    /// Relier ce nœud, dont le fichier lié est introuvable, à celui-ci (ABSENT-1).
    Retrouver { board: String, id: String },
    /// Écrire ailleurs cette copie de secours (fiche 455).
    CopieDeSecours(PathBuf),
    /// Exporter le tableau ici.
    Exporter,
    /// Exporter le storyboard courant en planches ici — un PDF, ou des images (fiche 68).
    Planches,
}

impl Demande {
    /// **Le fichier que cette demande écrira vraiment**, à partir du nom choisi — ou `None`,
    /// si elle n'écrit pas de fichier (🐞 163). Le nom choisi n'est pas toujours le nom écrit :
    /// « essai » s'écrit « essai.glucose ». Un sélecteur ne demande « remplacer ? » que pour le
    /// nom qu'il rend ; c'est ce nom-ci qu'il faut regarder. Une seule règle par demande : celle
    /// que son écriture applique.
    pub(crate) fn fichier_ecrit(&self, choisi: &std::path::Path) -> Option<PathBuf> {
        let choisi = choisi.to_path_buf();
        match self {
            Demande::Enregistrer(_) => Some(crate::persist::with_glucose_extension(choisi)),
            Demande::EnregistrerLImage(_, extension) => Some(
                crate::interactions::clipboard::fichier_de_l_image(choisi, extension),
            ),
            Demande::EnregistrerLeScript(s) => Some(s.fichier(choisi)),
            Demande::CopieDeSecours(_) => Some(crate::persist::copies::fichier_ailleurs(choisi)),
            Demande::Exporter => Some(crate::persist::export::destination(choisi).0),
            Demande::Planches => Some(crate::persist::export::planches::fichier_des_planches(
                choisi,
            )),
            _ => None,
        }
    }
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
            // Rien n'est décidé pour cette copie : sa question revient.
            if matches!(demande, Demande::CopieDeSecours(_)) {
                self.relire_les_copies();
            }
            return;
        };
        // Le nom écrit n'est pas le nom choisi, et il existe : aucun sélecteur ne l'a demandé —
        // Glucose le demande, avant d'écraser quoi que ce soit (🐞 163).
        if let Some(ecrit) = demande.fichier_ecrit(&chemins[0]) {
            if ecrit != chemins[0] && ecrit.exists() {
                let texte = ecrit.display().to_string();
                let attente = (demande, crate::dialogue::Mode::Enregistrer);
                self.demander_un_chemin(attente, texte, (None, Some(ecrit)));
                return;
            }
        }
        let premier = chemins[0].clone();
        match demande {
            Demande::Ouvrir => self.laisser_puis(Ensuite::Ouvrir(premier)),
            Demande::AjouterUnDocument => self.ajouter_un_document(&premier),
            Demande::ImporterDesImages(endroit) | Demande::DossierDuDisque(endroit) => {
                self.deposer_les_fichiers(&chemins, &endroit);
            }
            Demande::DossierDeLaCopie => self.allumer_la_copie_md(premier),
            Demande::Retrouver { board, id } => self.relier_au_fichier(&board, &id, &premier),
            Demande::Enregistrer(puis) => {
                self.save_to(crate::persist::with_glucose_extension(premier));
                self.apres_l_enregistrement(puis);
            }
            Demande::EnregistrerLImage(octets, extension) => {
                self.ecrire_l_image_choisie(premier, &octets, extension);
            }
            Demande::EnregistrerLeScript(script) => self.ecrire_le_script_choisi(&script, premier),
            Demande::CopieDeSecours(copie) => self.ecrire_la_copie_ailleurs(copie, premier),
            Demande::Exporter => self.exporter_vers(premier),
            Demande::Planches => self.exporter_les_planches_vers(premier),
        }
        self.sonder();
    }
}

#[cfg(test)]
mod tests;
