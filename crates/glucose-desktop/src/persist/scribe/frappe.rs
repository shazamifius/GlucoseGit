//! **Le fichier du texte en cours de frappe** (sorti de [`super`]) : écrit à côté du document, une fois ce qui le précède sur
//! le disque ; effacé une fois la validation écrite ; nommé d'après le document, qu'il suit.

use super::{Plume, Synchronise};
use crate::persist::atomic;
use glucose_core::hash::sha256;
use glucose_core::persist::histoire::{self, Chaine, Saisie};
use std::path::{Path, PathBuf};

impl Plume {
    /// La saisie suit le document : elle se nomme d'après lui, écrite là-bas avant de s'effacer ici. Son dossier la refuse :
    /// elle attend, et le document a changé de nom quand même.
    pub(super) fn la_frappe_suit(&mut self) {
        let la_bas = chemin_de_saisie(&self.saisies, &self.chemin);
        let ici = std::mem::replace(&mut self.fichier_de_saisie, la_bas);
        #[cfg(test)]
        super::chute::tomber_a(super::chute::Lieu::Ailleurs);
        self.suivre_a_l_abri(&ici);
        if let Some(s) = self.saisie.take() {
            if self.ecrire_la_saisie(s.clone()).is_err() {
                self.attente.saisie_due.get_or_insert(Some(s));
                return;
            }
        }
        if ici != self.fichier_de_saisie {
            let _ = std::fs::remove_file(ici);
        }
    }

    /// Garde cette saisie, ou l'efface.
    pub(super) fn garder(
        &mut self,
        s: Option<(Chaine, Saisie)>,
        _: &Synchronise,
    ) -> Result<(), String> {
        let Some(s) = s else {
            self.saisie = None;
            return match std::fs::remove_file(&self.fichier_de_saisie) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(self.de_la_saisie(&e)),
                _ => Ok(()),
            };
        };
        self.ecrire_la_saisie(s)
    }

    /// Posée d'un bloc ([`atomic`]) : le fichier d'une saisie est toujours entier — l'ancienne ou la nouvelle, jamais
    /// un mélange.
    fn ecrire_la_saisie(&mut self, (point, mut saisie): (Chaine, Saisie)) -> Result<(), String> {
        saisie.document = self.chemin.to_string_lossy().into_owned();
        #[cfg(test)]
        super::chute::tomber_a(super::chute::Lieu::Frappe);
        let octets = histoire::saisie::ecrire(point, &saisie);
        std::fs::create_dir_all(&self.saisies)
            .and_then(|()| atomic::ecrire_d_un_bloc(&self.fichier_de_saisie, &octets))
            .map_err(|e| self.de_la_saisie(&e))?;
        self.saisie = Some((point, saisie));
        Ok(())
    }

    fn de_la_saisie(&self, e: &std::io::Error) -> String {
        format!("texte en cours, {} : {e}", self.fichier_de_saisie.display())
    }
}

/// Le fichier de la saisie d'un document : nommé par l'empreinte de son chemin, dans le
/// dossier des saisies. Un document n'en a qu'un, qu'il retrouve en s'ouvrant.
pub fn chemin_de_saisie(dossier: &Path, document: &Path) -> PathBuf {
    let canonique = std::fs::canonicalize(document).unwrap_or_else(|_| document.to_path_buf());
    let e = sha256(canonique.as_os_str().as_encoded_bytes());
    let nom: String = e[..8].iter().map(|o| format!("{o:02x}")).collect();
    dossier.join(format!("{nom}.saisie"))
}
