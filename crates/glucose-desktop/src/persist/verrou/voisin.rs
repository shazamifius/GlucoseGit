//! **Un disque qui ne sait pas poser de verrou** (🐞 453) — certains partages réseau : `flock` y échoue, et ce refus passait
//! pour un verrou pris. Deux fenêtres écrivaient alors dans le même document, et la chaîne de son histoire cassait.
//!
//! Le verrou se pose alors **à côté**, sur un fichier vide de ce poste, au numéro du document : deux fenêtres d'ici s'arrêtent
//! l'une l'autre comme ailleurs. Limite, dite à l'ouverture : un autre ordinateur ne voit pas ce verrou-là, ni un autre
//! utilisateur de ce poste.
//!
//! Dans le dossier d'état de Glucose, et pas le temporaire : celui-ci suit `TMPDIR`, qu'un `nix-shell` change, et deux
//! fenêtres ne se voyaient plus.
//!
//! Le numéro, et pas le nom : un document allégé prend la place de l'ancien pendant qu'on tient encore celui-ci, et `flock`
//! les distingue de même.

use super::Tenu;
use crate::plateforme::numero;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Error, ErrorKind};
use std::path::PathBuf;

/// Ce qu'un disque répond quand on lui demande un verrou.
pub(super) enum Reponse {
    Pris,
    Tenu,
    NeSaitPas(Error),
}

fn reponse(r: Result<(), TryLockError>) -> Reponse {
    match r {
        Ok(()) => Reponse::Pris,
        Err(TryLockError::WouldBlock) => Reponse::Tenu,
        Err(TryLockError::Error(e)) => Reponse::NeSaitPas(e),
    }
}

/// Demande ce verrou, seul ou partagé.
pub(super) fn demander(f: &File, partage: bool) -> Reponse {
    #[cfg(test)]
    if SOURD.get() {
        return Reponse::NeSaitPas(ErrorKind::Unsupported.into());
    }
    reponse(match partage {
        true => f.try_lock_shared(),
        false => f.try_lock(),
    })
}

/// Le fichier qui porte le verrou de ce document.
fn a_cote(document: &File) -> std::io::Result<PathBuf> {
    let numero = numero::du_fichier(document).ok_or(ErrorKind::Unsupported)?;
    Ok(dossier().join(format!("verrou-{numero}")))
}

fn dossier() -> PathBuf {
    // Une épreuve n'écrit pas chez lui : elle a le sien, ou celui que son processus d'épreuve lui a donné.
    #[cfg(test)]
    if std::env::var_os(super::tests::ROLE).is_none() {
        return crate::epreuve::le_sien();
    }
    crate::chemins::dossier_d_etat().join("verrous")
}

/// **Le verrou d'à côté**, pris seul ; `None` : une autre fenêtre de ce poste l'a. Rien ne s'écrit dans ce fichier.
pub(super) fn prendre(document: &File) -> std::io::Result<Option<Tenu>> {
    let la = a_cote(document)?;
    std::fs::create_dir_all(dossier())?;
    let mut o = OpenOptions::new();
    let f = o.write(true).create(true).truncate(false).open(&la)?;
    match reponse(f.try_lock()) {
        Reponse::Pris => Ok(Some(Tenu::seul(f))),
        Reponse::Tenu => Ok(None),
        Reponse::NeSaitPas(e) => Err(e),
    }
}

/// Une autre fenêtre de ce poste tient-elle le verrou d'à côté ? Sans le créer : absent, personne ne l'a.
pub(super) fn tenu(document: &File) -> bool {
    let ouvert = a_cote(document).and_then(File::open);
    ouvert.is_ok_and(|f| match reponse(f.try_lock_shared()) {
        Reponse::Tenu => true,
        Reponse::Pris => {
            drop(Tenu::seul(f));
            false
        }
        Reponse::NeSaitPas(_) => false,
    })
}

#[cfg(test)]
thread_local! {
    /// **Les épreuves seules** : sur ce fil, aucun disque ne sait poser de verrou sur un document.
    pub(crate) static SOURD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
