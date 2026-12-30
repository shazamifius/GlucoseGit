//! **Garder ses documents hors de Glucose** (reproche 32 de la fiche 495) : au téléphone, ils vivent
//! dans l'application, et Android les efface avec elle. Ils partent ici en copie vers l'application
//! qu'on choisit — Fichiers, Drive, un courriel —, un seul ou tous ensemble.
//!
//! La copie se fait sur un fil : dix documents pleins de photos prennent leur temps. Elle passe par le
//! dossier des partages, le seul que la feuille d'Android a le droit d'offrir ([`super::super::partages`]).

use crate::app::GlucoseApp;
use crate::persist::atomic::copier_d_un_bloc;
use crate::plateforme::partager;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

/// Les copies que le fil prépare.
pub type EnRoute = Option<Receiver<std::io::Result<Vec<PathBuf>>>>;

/// **Les copie toutes, ou dit laquelle a manqué** : en offrir neuf sur dix sans le dire ferait croire
/// que la dixième est à l'abri.
fn copier(paires: Vec<(PathBuf, PathBuf)>) -> std::io::Result<Vec<PathBuf>> {
    let mut faites = Vec::new();
    for (de, vers) in paires {
        copier_d_un_bloc(&de, &vers).map_err(|e| {
            let nom = super::nom_de(&de);
            std::io::Error::new(e.kind(), format!("« {nom} » : {e}"))
        })?;
        faites.push(vers);
    }
    Ok(faites)
}

impl GlucoseApp {
    /// **Offre une copie de ces documents** aux autres applications.
    pub(crate) fn sortir_les_documents(&mut self, documents: &[PathBuf]) {
        // Des copies se préparent déjà : les suivre toutes deux ferait oublier les premières, sans un mot (🐞 497).
        if self.disque.sortie.is_some() {
            let dit = "Des copies se préparent déjà. Garde celle-ci quand elles seront parties.";
            return self.ui.show_alerte(dit.into());
        }
        // Ce que le document ouvert n'a pas encore écrit se pose d'abord : une copie d'avant ce geste
        // passerait pour entière (comme « Dupliquer », 🐞 115).
        self.consigner();
        let ecrit = self.disque.ecriture.as_ref().map(|e| e.synchroniser());
        if let Some(Err(e)) = ecrit {
            return self.dire_la_sortie_manquee(&e.to_string());
        }
        let nommes = documents.iter().filter_map(|d| {
            let nom = d.file_name()?.to_string_lossy().into_owned();
            Some((d.clone(), nom))
        });
        let mut paires: Vec<(PathBuf, PathBuf)> = Vec::new();
        for (de, nom) in nommes {
            // Le dossier se vide une fois, pour le premier.
            let vers = match paires.is_empty() {
                true => self.a_partager(&nom),
                false => self.disque.partages.join(&nom),
            };
            paires.push((de, vers));
        }
        let (envoi, recu) = channel();
        let reveil = self.lancement.reveil.clone();
        std::thread::spawn(move || {
            let _ = envoi.send(copier(paires));
            if let Some(r) = reveil {
                let _ = r.send_event(());
            }
        });
        self.disque.sortie = Some(recu);
    }

    /// Tous ceux que l'application range.
    pub(crate) fn sortir_tous_les_documents(&mut self) {
        let tous = super::les_documents(&self.disque.documents);
        self.sortir_les_documents(&tous);
    }

    /// **À chaque tour de la boucle** : prêtes, les copies s'offrent d'un coup.
    pub(crate) fn suivre_la_sortie(&mut self) {
        let Some(recu) = &self.disque.sortie else {
            return;
        };
        let fait = match recu.try_recv() {
            Err(TryRecvError::Empty) => return,
            Ok(fait) => fait.map_err(|e| e.to_string()),
            Err(TryRecvError::Disconnected) => Err("la copie s'est arrêtée".into()),
        };
        self.disque.sortie = None;
        let offert = fait.and_then(|copies| partager::partager_tout(&copies));
        if let Err(e) = offert {
            self.dire_la_sortie_manquee(&e);
        }
        self.sonder();
    }

    fn dire_la_sortie_manquee(&mut self, pourquoi: &str) {
        self.ui
            .show_alerte(format!("Aucune copie n'est partie : {pourquoi}."));
    }
}

#[cfg(test)]
mod tests;
