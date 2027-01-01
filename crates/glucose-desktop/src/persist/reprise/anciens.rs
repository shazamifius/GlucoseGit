//! **Les brouillons que les lancements d'avant ont laissés** (fiche 743) : un seul se rouvre, les autres attendaient leur tour sans
//! paraître nulle part. Ils prennent leur place parmi les documents, et la liste les montre avec leur vignette.
//!
//! **Sous leur date, sans les lire** : chercher leurs premiers mots coûterait leur mémoire à chaque lancement, et l'un d'eux peut
//! faire tomber Glucose (🐞 590). Changer un nom ne coûte rien, et ne touche à aucun octet.
//!
//! **Reste brouillon** celui à qui il manque quelque chose — une frappe, ce que le disque a refusé —, celui qui a fait tomber
//! Glucose, et celui qu'on ne peut pas renommer là-bas (un autre disque) : il se rouvrira à son tour.

use crate::app::GlucoseApp;
use crate::persist::atomic::renommer_sans_ecraser;
use crate::persist::documents::{nom_du_jour, noms_libres};
use crate::persist::scribe::{abri, chemin_de_saisie};
use crate::persist::verrou::tenu_ailleurs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

impl GlucoseApp {
    /// Range ceux qui peuvent l'être, et rend leur nombre.
    pub(super) fn ranger_les_anciens(&mut self, anciens: &[(SystemTime, PathBuf)]) -> usize {
        let tombes = self.lancement.tombes.lire();
        let entier = |b: &Path| {
            let frappe = chemin_de_saisie(&self.disque.brouillons, b);
            !frappe.exists()
                && !abri::quelque_chose_attend(&frappe)
                && abri::images_a_l_abri(&frappe).is_empty()
        };
        let libres: Vec<&(SystemTime, PathBuf)> = (anciens.iter())
            .filter(|(_, b)| !tombes.contains(b) && entier(b) && !tenu_ailleurs(b))
            .collect();
        libres
            .into_iter()
            .filter(|(date, b)| self.ranger_un_ancien(b, *date))
            .count()
    }

    fn ranger_un_ancien(&mut self, brouillon: &Path, date: SystemTime) -> bool {
        let instant = date.duration_since(UNIX_EPOCH).unwrap_or_default();
        let nom = nom_du_jour(i64::try_from(instant.as_millis()).unwrap_or_default());
        let dossier = self.disque.documents.clone();
        if std::fs::create_dir_all(&dossier).is_err() {
            return false;
        }
        for place in noms_libres(&dossier, &nom) {
            match renommer_sans_ecraser(brouillon, &place) {
                Ok(()) => {
                    let avant = brouillon.display().to_string();
                    self.ce_qui_est_pose_suit(&avant, &place.to_string_lossy());
                    self.la_salle_suit(Some(&avant), &place);
                    self.oublier_la_salle(brouillon);
                    self.disque.recenseur.connaitre(&place);
                    return true;
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(_) => return false,
            }
        }
        false
    }
}

/// Ce que le lancement en dit : ceux qui sont rangés, et ceux qui attendent encore.
pub(super) fn dire(ranges: usize, attendent: usize) -> impl Iterator<Item = String> {
    let ranges = match ranges {
        0 => None,
        1 => Some("un ancien travail sans nom est rangé dans tes documents, sous sa date".into()),
        n => Some(format!(
            "{n} anciens travaux sans nom sont rangés dans tes documents, sous leur date"
        )),
    };
    let attendent = match attendent {
        0 => None,
        1 => Some("un autre brouillon attend : il se rouvrira au prochain lancement".into()),
        n => Some(format!(
            "{n} autres brouillons attendent : ils se rouvriront aux prochains lancements"
        )),
    };
    ranges.into_iter().chain(attendent)
}

#[cfg(test)]
mod tests;
