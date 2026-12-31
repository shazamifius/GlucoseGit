//! **« Garder ses photos dans le document »** (fiches 504 et 512) : le noyau fait du miroir un dossier du
//! document ([`glucose_core::store::Garde`]) ; ici, le dossier se lit d'abord, puis ses photos deviennent
//! siennes, et s'écrivent.
//!
//! **Il se relit toujours**, sur l'atelier : ce qu'on garde est ce que le disque tient maintenant, qu'on
//! soit entré dans le dossier ou non. L'entrée du menu se montre sans rien lire.

use super::Entree;
use crate::app::GlucoseApp;
use crate::persist::objets::Objets;
use glucose_core::compter::compte;
use glucose_core::store::miroir_disque::MiroirOuvert;
use glucose_core::store::{Garde, Store};
use std::collections::HashMap;
use std::path::PathBuf;

/// **S'offre-t-il ?** Un dossier que la main d'ici a posé, et dont on ne sait pas encore ce qu'il
/// contient, ou dont on a vu les photos. Celui d'un autre appareil ne se lit pas ici.
pub(crate) fn peut_garder(store: &Store, objets: &Objets) -> bool {
    store.miroir_a_garder().is_some_and(|m| {
        objets.dossier_d_ici(&m.tableau)
            && (m.source.pending_scan || !store.photos_du_miroir(&m).is_empty())
    })
}

impl GlucoseApp {
    /// **Demande la lecture** ; [`Self::garder_ce_qui_est_lu`] garde quand elle revient. Un disque
    /// endormi peut la faire attendre : cela se dit tout de suite.
    pub(crate) fn garder_les_photos(&mut self) {
        let Some(m) = self.store.miroir_a_garder() else {
            return;
        };
        if !self.est_un_dossier_d_ici(&m.tableau) {
            return;
        }
        self.dire_le_depot(format!("Lecture de « {} »…", m.source.root_path));
        let tableau = m.tableau.clone();
        self.lire_ce_miroir(m);
        if self.miroirs.en_lecture.contains(&tableau) {
            self.miroirs.a_garder.insert(tableau);
        }
    }

    /// **Le niveau vient d'être lu et montré** : ses photos entrent, chacune sous une clé à elle, et
    /// leurs octets se confient au scribe avant le geste qui les pose. Rien ici ne touche le disque.
    /// `parties` : celles que cette lecture n'a plus trouvées, et qui ont quitté le tableau.
    pub(super) fn garder_ce_qui_est_lu(
        &mut self,
        m: &MiroirOuvert,
        entrees: &[Entree],
        parties: usize,
    ) {
        // La lecture s'écrit pendant que ce dossier est encore un miroir : après, ses photos passeraient
        // pour sorties du disque, et entreraient aussi sous leur chemin.
        self.consigner();
        let lus: HashMap<&str, &Entree> = entrees.iter().map(|e| (&*e.chemin, e)).collect();
        let mut cles = HashMap::new();
        let mut absentes = parties;
        for src in self.store.photos_du_miroir(m) {
            // Une photo qui porte sa main reste au tableau, même partie du disque (DISQUE-2).
            let Some(e) = lus.get(&*src) else {
                absentes += 1;
                continue;
            };
            let fiche = (e.taille, e.date.unsigned_abs().into());
            let cle = self.disque.objets.poser_un_fichier_lu(&src, fiche);
            cles.insert(src, cle);
        }
        if let Some(e) = self.disque.ecriture.as_mut() {
            for (src, cle) in &cles {
                e.sceller_un_fichier_lu(cle, PathBuf::from(src), &self.disque.objets);
            }
        }
        let Some(garde) = self.store.garder_les_photos(m, &cles) else {
            return self.dire_le_depot(format!(
                "« {} » n'a aucune photo à garder",
                m.source.root_path
            ));
        };
        for (src, cle) in &cles {
            self.renderer.magasin.changer_de_cle(src, cle);
        }
        self.consigner();
        self.dire_le_depot(dire_la_garde(&garde, absentes, &self.dire_annuler()));
        self.sonder();
    }
}

/// **Ce qui est vraiment dans le document**, et ce qui n'y est pas : une photo partie du disque depuis
/// la dernière lecture ne se compte pas parmi les gardées.
fn dire_la_garde(garde: &Garde, absentes: usize, annuler: &str) -> String {
    let mut m = format!(
        "« {} » : {} dans le document",
        garde.nom,
        compte(garde.photos, "photo")
    );
    if absentes > 0 {
        m.push_str(&format!(
            " ; {} sur le disque",
            compte(absentes, "introuvable")
        ));
    }
    if garde.sous_dossiers > 0 {
        m.push_str(&format!(
            " ; sur le disque seulement : {}",
            compte(garde.sous_dossiers, "sous-dossier")
        ));
    }
    m + &format!(" — {annuler} pour le relier au disque")
}

#[cfg(test)]
mod tests;
