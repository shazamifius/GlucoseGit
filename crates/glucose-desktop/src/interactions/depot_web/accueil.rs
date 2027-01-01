//! **Ce qu'on a partagé, jusqu'à ce que le document l'ait écrit** (🐞 554). Le pourquoi et les entrées sont dans
//! [`crate::plateforme::accueil`] ; ici, on dit quand une entrée a fini, et l'on reprend celles qu'un lancement d'avant a laissées.

use crate::app::GlucoseApp;
use crate::interactions::drop::rang_du_recu;
use crate::persist::objets::Source;
use crate::plateforme::accueil::{self, Suite};
use crate::plateforme::moisson::Depot;
use crate::plateforme::partage::{self, Partage};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

/// Les partages posés, dont le document s'écrit.
#[derive(Debug, Default)]
pub struct Posees {
    en_ecriture: Vec<EnEcriture>,
    /// Le document où ce qui restait a été repris : un autre qu'on ouvre a peut-être les siens.
    pour: Option<String>,
}

/// **Une entrée dont le document s'écrit** : ses nœuds, puis leurs images, que le disque reçoit après eux (🐞 562).
#[derive(Debug)]
struct EnEcriture {
    entree: PathBuf,
    /// La réponse du disque ; plus rien, une fois qu'il a dit oui.
    ecrit: Option<Receiver<Result<(), String>>>,
    /// Les clés de ses images : chacune doit être scellée dans le document.
    cles: Vec<String>,
}

/// Le numéro d'une livraison qui pose quelque chose.
fn numero(depot: &Depot) -> Option<u64> {
    match depot {
        Depot::Pose { numero, .. } | Depot::Adresse { numero, .. } => *numero,
        Depot::EnChemin { .. } | Depot::Ameliore { .. } => None,
    }
}

impl GlucoseApp {
    /// **Une livraison du pont, et l'accusé de réception de son entrée**, si elle vient d'une autre application.
    pub(crate) fn recevoir_et_accuser(&mut self, depot: Depot) {
        let Some(entree) = numero(&depot).and_then(accueil::en_route) else {
            return self.recevoir_le_depot(depot);
        };
        let avant = self.store.project.noms_des_noeuds();
        self.recevoir_le_depot(depot);
        let apres = self.store.project.noms_des_noeuds();
        let posees: Vec<String> = apres.difference(&avant).cloned().collect();
        self.accuser_reception(entree, &posees);
    }

    /// Rien de posé : l'écran a dit pourquoi, il n'y a rien à reprendre. Sinon, l'entrée attend que le document soit écrit.
    pub(crate) fn accuser_reception(&mut self, entree: PathBuf, posees: &[String]) {
        if posees.is_empty() {
            return accueil::effacer(&entree);
        }
        // Son fichier d'abord : la marque le nomme, et le premier partage d'un document neuf n'en a pas encore. Le disque le
        // refuse : l'entrée reste, et le lancement suivant la reprend.
        if let Err(e) = self.s_assurer_d_un_fichier() {
            return crate::dire_erreur!(
                "[Glucose] partage : il attend, sans fichier où l'écrire : {e}"
            );
        }
        if let Err(e) = accueil::marquer(&entree, &self.nom_du_document(), posees) {
            crate::dire_erreur!("[Glucose] partage : sa marque ne s'écrit pas : {e}");
        }
        self.attendre_l_ecriture(entree, posees);
    }

    fn attendre_l_ecriture(&mut self, entree: PathBuf, posees: &[String]) {
        let cles = self.leurs_images(posees).into_values().collect();
        if let Some(ecrit) = self.garder_la_vue() {
            self.depot.accueil.en_ecriture.push(EnEcriture {
                entree,
                ecrit: Some(ecrit),
                cles,
            });
        }
    }

    /// Les images de ces nœuds, chacune sous sa clé. Une vidéo gardée à côté du document n'y entre pas : rien à attendre.
    fn leurs_images(&self, noeuds: &[String]) -> HashMap<String, String> {
        (self.store.project.toutes_les_images())
            .filter(|i| noeuds.contains(&i.id) && !i.video.a_cote)
            .filter_map(|i| Some((i.id.clone(), i.src.clone()?)))
            .collect()
    }

    /// **À chaque tour de la boucle** : ce qui est écrit s'efface de l'accueil ; un document ouvert reprend ce qui restait.
    pub(crate) fn suivre_l_accueil(&mut self) {
        let objets = &self.disque.objets;
        (self.depot.accueil.en_ecriture).retain_mut(|e| {
            match e.ecrit.as_ref().map(Receiver::try_recv) {
                Some(Err(TryRecvError::Empty)) => return true,
                // Le disque refuse : le lancement suivant verra s'il y est.
                Some(Ok(Err(_)) | Err(TryRecvError::Disconnected)) => return false,
                Some(Ok(Ok(()))) => e.ecrit = None,
                None => {}
            }
            // Le nœud est écrit ; son image peut l'être plus tard. Sans elle, l'entrée est tout ce qui en reste.
            let toutes = e.cles.iter().all(|cle| objets.est_scellee(cle));
            if toutes {
                accueil::effacer(&e.entree);
            }
            !toutes
        });
        self.ce_qui_restait()
            .into_iter()
            .for_each(partage::recevoir);
    }

    /// **Ce qu'un lancement d'avant n'a pas fini**, une fois par document ouvert.
    pub(crate) fn ce_qui_restait(&mut self) -> Vec<Partage> {
        let ici = self.nom_du_document();
        if self.depot.accueil.pour.replace(ici.clone()).as_ref() == Some(&ici) {
            return Vec::new();
        }
        let reste = accueil::reprendre(|document, noeuds| self.ou_en_sont(document, noeuds));
        for (entree, partage, noeuds) in reste.sans_images {
            self.rendre_leurs_octets(entree, partage, &noeuds);
        }
        reste.a_livrer
    }

    fn ou_en_sont(&self, document: &str, noeuds: &[String]) -> Suite {
        if document != self.nom_du_document() {
            return Suite::Ailleurs;
        }
        if !noeuds.iter().any(|n| self.store.id_exists(n)) {
            return Suite::Absents;
        }
        let images = self.leurs_images(noeuds);
        match images.values().all(|c| self.disque.objets.est_scellee(c)) {
            true => Suite::Finis,
            false => Suite::SansImages,
        }
    }

    /// **Le nœud est là, son image non** : l'entrée la lui rend, sous la même clé.
    fn rendre_leurs_octets(&mut self, entree: PathBuf, partage: Partage, noeuds: &[String]) {
        for cle in self.leurs_images(noeuds).into_values() {
            let recu = rang_du_recu(&cle).and_then(|rang| partage.recus.get(rang));
            let Some(recu) = recu.filter(|_| !self.disque.objets.est_scellee(&cle)) else {
                continue;
            };
            let octets = Arc::new(recu.octets.clone());
            (self.disque.objets).poser(&cle, Source::Memoire(Arc::clone(&octets)));
            if let Some(e) = self.disque.ecriture.as_mut() {
                e.sceller_des_octets(&cle, octets);
            }
            self.renderer.magasin.octets_arrives(&cle);
        }
        self.attendre_l_ecriture(entree, noeuds);
    }
}
