//! **Un autre programme a remplacé ou effacé le document ouvert** (🐞 281, fiche 540) : Syncthing ou Nextcloud posent leur
//! version sous le même nom, l'explorateur efface. Hors de Windows, rien ne les en empêche ; Glucose continuait dans
//! l'ancien fichier, qui n'avait plus de nom, se disait enregistré, et tout s'y perdait à la fermeture.
//!
//! **Le petit remède** : on le voit, on le dit, et plus rien n'est « enregistré » tant qu'il ne l'est pas ailleurs.
//! « Enregistrer sous » copie ce qu'on tient, jamais ce que le nom désigne. En fermant, la question le propose, et dit ce qui
//! se perd sinon. Glucose tué net perd ce qui n'avait plus de nom.
//! À la corbeille, il est déplacé, pas effacé : Glucose y continue sans rien dire, et la vider le perd.
//!
//! Il ne juge pas la version de l'autre : une copie identique, ou une clé rebranchée, demandent aussi un nom. Déplacé, le
//! fichier vit toujours, et l'on y écrit : rien ne se dit.

use super::{Ordre, Plume};
use crate::plateforme::numero;
use glucose_core::persist::histoire::nature;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};

/// Le numéro du fichier qu'on tient, dit à l'application : ce à quoi un accès reconnaît son document
/// (ACCES-3, fiche 559).
pub(super) type Numero = Arc<Mutex<Option<String>>>;

impl super::Scribe {
    /// **Le numéro du fichier où l'on écrit** — de celui qu'on tient, jamais de celui que son nom désigne.
    pub fn numero(&self) -> Option<String> {
        self.numero
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Plume {
    /// À chaque fichier neuf qu'on prend en main.
    pub(super) fn noter_son_numero(&self) {
        *self.numero.lock().unwrap_or_else(PoisonError::into_inner) =
            numero::du_fichier(&self.fichier);
    }

    /// **Ce nom désigne-t-il encore le fichier qu'on tient ?** Leurs deux numéros, lus au même instant : rien à retenir.
    pub(super) fn son_nom_est_a_lui(&self) -> bool {
        numero::de(&self.chemin) == numero::du_fichier(&self.fichier)
    }

    /// Avant de récrire le fichier sous son nom (alléger, réparer).
    pub(super) fn exiger_son_nom(&self) -> Result<(), String> {
        match self.son_nom_est_a_lui() {
            true => Ok(()),
            false => Err(format!("{}, rien n'est changé", self.dire_l_autre())),
        }
    }

    /// À chaque tour. Tant que rien de nous ne s'est écrit ici, il n'y a rien à perdre : deux appareils qui regardent le même
    /// document ne s'alarment pas l'un l'autre.
    pub(super) fn verifier_son_nom(&mut self) {
        let pris = self.ecrit
            && !self.son_nom_est_a_lui()
            && (numero::de(&self.chemin).is_some() || !vit_encore(&self.fichier));
        self.attente.pris = pris.then(|| self.dire_l_autre());
        self.pris.store(pris, Ordering::Release);
    }

    pub(super) fn dire_l_autre(&self) -> String {
        let nom = self.chemin.file_stem().unwrap_or_default();
        format!(
            "un autre programme a remplacé ou effacé « {} »",
            nom.to_string_lossy()
        )
    }

    /// Une vue, un instantané ne disent rien que le document n'ait déjà.
    pub(super) fn retenir_ce_qui_compte(&mut self, ordre: &Ordre) {
        self.ecrit |= match ordre {
            Ordre::Entree { nature, .. } => !matches!(*nature, nature::VUE | nature::INSTANTANE),
            Ordre::Saisie(s) => s.is_some(),
            Ordre::Geste(_) | Ordre::Sceller { .. } => true,
            _ => false,
        };
    }

    /// Le document tel qu'il est écrit, de la poignée qu'on tient, dans `temp`, poussé à son tour.
    pub(super) fn verser(&self, temp: &Path) -> std::io::Result<()> {
        let mut source = &*self.fichier;
        source.seek(SeekFrom::Start(0))?;
        let mut la_bas = File::create(temp)?;
        if std::io::copy(&mut source.take(self.fin), &mut la_bas)? < self.fin {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        // Réservé à soi, il le reste sous son nouveau nom.
        la_bas.set_permissions(self.fichier.metadata()?.permissions())?;
        crate::persist::pousser::tout(&la_bas)
    }
}

/// Le fichier ouvert a-t-il encore un nom quelque part ?
fn vit_encore(fichier: &File) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        fichier.metadata().is_ok_and(|m| m.nlink() > 0)
    }
    #[cfg(not(unix))]
    {
        let _ = fichier;
        true
    }
}
