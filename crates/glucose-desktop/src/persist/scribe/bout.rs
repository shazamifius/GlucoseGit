//! **Écrire au bout du fichier** — le seul endroit où le scribe y ajoute des octets ; un échec y
//! est retenu pour la réponse de `synchroniser` (🐞 120, fiche 343).

use super::{Plume, Scribe};
use std::io::{Seek, SeekFrom, Write};
use std::sync::atomic::Ordering;

#[cfg(test)]
thread_local! {
    /// **Les épreuves seules** : la prochaine écriture de ce fil est refusée (🐞 120).
    pub(super) static RATER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl Scribe {
    /// **Rien de ce qu'on lui a confié ne manque au fichier** (🐞 270) : `synchroniser` ne dit un refus qu'une
    /// fois ; après lui, le fichier a pourtant un geste de moins que ce qu'on croit.
    pub fn entier(&self) -> bool {
        self.entier.load(Ordering::Acquire)
    }
}

impl Plume {
    /// Une entrée refusée laisse un trou : le fichier ne contiendra plus tout ce qu'on croit.
    pub(super) fn entree_ou_trou(&mut self, nature: u8, contenu: &[u8]) -> Result<(), String> {
        let fait = self.entree(nature, contenu);
        if fait.is_err() {
            self.entier.store(false, Ordering::Release);
        }
        fait
    }

    /// Écrit au bout du fichier ; un échec se retient pour la réponse de `synchroniser` (🐞 120).
    pub(super) fn ajouter(&mut self, morceaux: &[&[u8]]) -> Result<(), String> {
        let fait = self.ecrire_au_bout(morceaux);
        if let Err(e) = &fait {
            self.rate.get_or_insert_with(|| e.clone());
        }
        fait
    }

    fn ecrire_au_bout(&mut self, morceaux: &[&[u8]]) -> Result<(), String> {
        #[cfg(test)]
        if RATER.take() {
            return Err(format!(
                "{} : écriture refusée (épreuve)",
                self.chemin.display()
            ));
        }
        let dire = |e: std::io::Error| format!("{} : {e}", self.chemin.display());
        if self.a_relever {
            self.fichier.seek(SeekFrom::Start(8)).map_err(dire)?;
            self.fichier
                .write_all(&glucose_core::persist::container::CONTAINER_VERSION.to_le_bytes())
                .map_err(dire)?;
            self.a_relever = false;
        }
        self.fichier.seek(SeekFrom::Start(self.fin)).map_err(dire)?;
        for m in morceaux {
            self.fichier.write_all(m).map_err(dire)?;
            self.fin += m.len() as u64;
        }
        Ok(())
    }
}
