//! **Ce qu'un texte avait poussé avant la fermeture revient encore** (POUSSEES-1) : l'histoire du fichier se relit sur un autre
//! fil, à l'ouverture, et la table qu'on en tire rejoint celle du jour. D'ici là, seules les poussées du jour se rendent.
//!
//! **De la même lecture, un rideau personnel qui avait perdu sa membrane la retrouve** (🐞 387).

use crate::app::GlucoseApp;
use glucose_core::persist::histoire::{Ouvert, Reperes};
use glucose_core::store::participation::PortesVues;
use glucose_core::store::poussees::Poussees;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

/// Ce que l'histoire du fichier savait déjà.
pub(super) type Passe = (Poussees, PortesVues);

const PORTE_RENDUE: &str = "Un rideau personnel avait perdu sa membrane : il y est revenu.";

/// Les `gestes` premiers gestes de ce fichier : ceux d'après, la table du jour les suit déjà. L'ouverture a dit où ils sont : le
/// rouvrir en faisait une copie de plus en mémoire (fiche 720). Un fil absent ou tombé ne coûte que les poussées d'avant.
fn relire(fichier: File, reperes: Reperes, gestes: usize) -> Option<Receiver<Passe>> {
    let (envoi, recu) = channel();
    std::thread::Builder::new()
        .name("poussees".into())
        .spawn(move || {
            if let Some(passe) = lire(fichier, reperes, gestes) {
                let _ = envoi.send(passe);
            }
            // Le document y a été rejoué en entier, et vient de mourir : sa place revient au système (fiche 740). Pas sous Android,
            // dont l'allocateur la rend de lui-même : l'appel n'y gagnait rien (fiche 738 § 5).
            #[cfg(not(target_os = "android"))]
            crate::plateforme::tas::rendre();
        })
        .ok()?;
    Some(recu)
}

/// Prend le lecteur et les repères : rendus avec elle, leur place part avec le reste.
fn lire(fichier: File, reperes: Reperes, gestes: usize) -> Option<Passe> {
    Poussees::du_passe(&mut BufReader::new(fichier), &reperes, gestes).ok()
}

impl GlucoseApp {
    pub(crate) fn relire_les_poussees(&mut self, ouvert: &Ouvert, chemin: &Path) {
        let gestes = ouvert.gestes.len();
        // Ouvert ici, avant que l'écriture ne reprenne : ces repères sont ceux de ce fichier-là, même remplacé ensuite.
        let fichier = (gestes > 0).then(|| File::open(chemin).ok()).flatten();
        self.disque.poussees_du_passe = fichier.and_then(|f| relire(f, ouvert.into(), gestes));
    }

    /// Avant chaque image : la table du passé, si elle est prête.
    pub(crate) fn recevoir_les_poussees(&mut self) {
        // La copie d'un retour ne les aurait pas, et les recouvrirait en se posant (686).
        if self.un_retour_se_joue() {
            return;
        }
        let Some(recu) = &self.disque.poussees_du_passe else {
            return;
        };
        match recu.try_recv() {
            Ok((poussees, portes)) => {
                self.store.reprendre_les_poussees(poussees);
                if self.store.rendre_les_portes_perdues(&portes) > 0 {
                    self.ui.ajouter_au_toast(PORTE_RENDUE);
                }
            }
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {}
        }
        self.disque.poussees_du_passe = None;
    }
}
