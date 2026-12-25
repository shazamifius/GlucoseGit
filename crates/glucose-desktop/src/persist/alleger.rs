//! **« Alléger », du côté de l'application** (fiche 331) : le bouton de la Time Machine, sur la ligne de son titre,
//! confie l'allègement au scribe, sans attendre ; un fil réveille la boucle quand il a fini, et
//! elle dit sa réponse — ce qui est gagné, et où l'ancien fichier est gardé, avec son poids : alléger ne libère
//! rien du disque tant que cette copie reste.
//!
//! Un document qui ne s'écrit pas sur place (lecture seule, tenu par une autre fenêtre, un geste
//! qui ne se rejoue pas : la loi de la fiche 327) ne s'allège pas : son fichier n'est pas à nous.

use super::scribe::Allege;
use crate::app::GlucoseApp;
use std::sync::mpsc::{Receiver, TryRecvError};

/// La réponse attendue du scribe, et le nom du document au moment de la demande.
pub struct EnCours {
    reponse: Receiver<Result<Allege, String>>,
    nom: String,
}

impl GlucoseApp {
    /// **Le bouton « Alléger »** : depuis le présent seulement — l'histoire qu'on regarde serait
    /// relue d'un fichier qui change sous elle.
    pub fn alleger_le_fichier(&mut self) {
        if self.disque.voyage.is_some() {
            self.revenir_au_present();
        }
        let nom = self.document_label();
        if self.disque.intouchable.is_some() {
            let enregistrer = self.dire_enregistrer();
            self.ui.show_alerte(format!(
                "« {nom} » ne s'écrit pas sur place : il ne s'allège pas. Enregistre-le sous un \
                 autre nom — {enregistrer} —, puis allège la copie."
            ));
            return;
        }
        if self.disque.allegement.is_some() {
            return;
        }
        let Some(e) = self.disque.ecriture.as_mut() else {
            self.ui
                .show_toast("Rien à alléger : ce document n'a pas encore de fichier.");
            return;
        };
        // Au repos, la boucle ne tourne qu'aux événements : un fil attend le scribe et la
        // réveille, comme l'export en image (EXPORT-PNG-1).
        let scribe = e.alleger();
        self.disque.reparation.oublier();
        let (envoi, reponse) = std::sync::mpsc::channel();
        let reveil = self.lancement.reveil.clone();
        std::thread::spawn(move || {
            let fait = scribe
                .recv()
                .unwrap_or_else(|_| Err("le fil d'écriture s'est arrêté".to_string()));
            let _ = envoi.send(fait);
            if let Some(r) = reveil {
                let _ = r.send_event(());
            }
        });
        self.disque.allegement = Some(EnCours {
            reponse,
            nom: nom.clone(),
        });
        self.ui.show_toast(format!("Glucose allège « {nom} »…"));
    }

    /// À chaque tour de la boucle : la réponse du scribe, si elle est venue.
    pub(crate) fn suivre_l_allegement(&mut self) {
        let Some(en_cours) = &self.disque.allegement else {
            return;
        };
        let fait = match en_cours.reponse.try_recv() {
            Err(TryRecvError::Empty) => return,
            Ok(fait) => fait,
            Err(TryRecvError::Disconnected) => Err("le fil d'écriture s'est arrêté".to_string()),
        };
        let nom = en_cours.nom.clone();
        self.disque.allegement = None;
        if matches!(&fait, Ok(a) if a.copie.is_some()) {
            self.relire_les_copies();
        }
        let message = dire_l_allegement(&nom, &fait, self.ui.documents_ranges);
        match fait {
            Ok(_) => self.ui.show_toast_a_lire(message),
            Err(_) => self.ui.show_alerte(message),
        }
        self.sonder();
    }
}

/// **Ce que l'allègement dit**, en français simple : ce qu'il a gagné, et où l'ancien fichier est gardé, avec son
/// poids — ou pourquoi rien n'a changé. Le gain se dit lui-même : deux poids arrondis peuvent se lire pareils.
pub(super) fn dire_l_allegement(
    nom: &str,
    fait: &Result<Allege, String>,
    au_telephone: bool,
) -> String {
    match fait {
        Ok(Allege {
            recrit,
            copie: Some(copie),
        }) => format!(
            "« {nom} » est allégé de {} : {}, sans rien perdre. L'ancien fichier ({}) est gardé{}.",
            mo(recrit.avant.saturating_sub(recrit.apres)),
            mo(recrit.apres),
            mo(recrit.avant),
            super::recuperation::dans(copie, au_telephone)
        ),
        Ok(Allege {
            recrit,
            copie: None,
        }) => format!(
            "« {nom} » est déjà léger ({}) : rien n'a changé.",
            mo(recrit.avant)
        ),
        Err(e) => format!("« {nom} » n'a pas été allégé ({e}) : rien n'a changé."),
    }
}

/// Un poids dit comme on le lit : « 106 Mo », « 840 Ko ».
pub(super) fn mo(octets: u64) -> String {
    if octets >= 1_000_000 {
        format!("{} Mo", (octets + 500_000) / 1_000_000)
    } else {
        format!("{} Ko", octets.div_ceil(1000))
    }
}

#[cfg(test)]
#[test]
fn alleger_331_un_petit_gain_se_lit() {
    let fait = Ok(Allege {
        recrit: glucose_core::persist::histoire::Recrit {
            avant: 2_585_684,
            apres: 2_501_757,
            ..Default::default()
        },
        copie: Some("copie".into()),
    });
    let dit = dire_l_allegement("a", &fait, false);
    assert!(dit.contains("est allégé de 84 Ko : 3 Mo"), "{dit}");
}
