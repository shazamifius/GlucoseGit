//! **Ce qu'un texte avait poussé avant la fermeture revient encore** (POUSSEES-1) : l'histoire du fichier se relit sur un autre
//! fil, à l'ouverture, et la table qu'on en tire rejoint celle du jour. D'ici là, seules les poussées du jour se rendent.

use crate::app::GlucoseApp;
use glucose_core::persist::histoire::{self, Ouvert};
use glucose_core::store::poussees::Poussees;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

/// Les `gestes` premiers gestes de ce fichier : ceux d'après, la table du jour les suit déjà.
fn lire(chemin: &Path, gestes: usize) -> Option<Poussees> {
    let mut r = BufReader::new(std::fs::File::open(chemin).ok()?);
    let ouvert = histoire::ouvrir(&mut r).ok()?;
    Poussees::du_passe(&mut r, &ouvert, gestes).ok()
}

/// Un fil absent ou tombé ne coûte que les poussées d'avant.
fn relire(chemin: PathBuf, gestes: usize) -> Option<Receiver<Poussees>> {
    let (envoi, recu) = channel();
    std::thread::Builder::new()
        .name("poussees".into())
        .spawn(move || lire(&chemin, gestes).map(|p| envoi.send(p)))
        .ok()?;
    Some(recu)
}

impl GlucoseApp {
    pub(crate) fn relire_les_poussees(&mut self, ouvert: &Ouvert, chemin: &Path) {
        let gestes = ouvert.gestes.len();
        self.disque.poussees_du_passe = (gestes > 0)
            .then(|| relire(chemin.to_path_buf(), gestes))
            .flatten();
    }

    /// Avant chaque image : la table du passé, si elle est prête.
    pub(crate) fn recevoir_les_poussees(&mut self) {
        let Some(recu) = &self.disque.poussees_du_passe else {
            return;
        };
        match recu.try_recv() {
            Ok(passe) => self.store.reprendre_les_poussees(passe),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {}
        }
        self.disque.poussees_du_passe = None;
    }
}
