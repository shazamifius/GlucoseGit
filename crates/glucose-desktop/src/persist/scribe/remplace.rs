//! **Un autre programme a remplacé ou effacé le document ouvert** (🐞 281, fiche 540) : Syncthing ou Nextcloud posent leur
//! version sous le même nom, l'explorateur efface. Hors de Windows, rien ne les en empêche ; Glucose continuait dans
//! l'ancien fichier, qui n'avait plus de nom, se disait enregistré, et tout s'y perdait à la fermeture.
//!
//! **Le petit remède** : on le voit, on le dit, et plus rien n'est « enregistré » tant qu'il ne l'est pas ailleurs.
//! « Enregistrer sous » copie ce qu'on tient, jamais ce que le nom désigne. En fermant, la question le propose, et dit ce qui
//! se perd sinon. Glucose tué net perd ce qui n'avait plus de nom.
//!
//! **Déplacé, on le suit** là où son nouveau chemin se lit ([`super::super::deplace`]). **À la corbeille, non** (🐞 455) : Glucose
//! y écrit toujours, et la vider perdrait tout. On le dit une fois, avec de quoi le remettre à sa place.
//!
//! Il ne juge pas la version de l'autre : une copie identique, ou une clé rebranchée, demandent aussi un nom.

use super::{Ordre, Plume};
use crate::persist::deplace;
use crate::persist::objets::Objets;
use crate::plateforme::{lieu, numero};
use glucose_core::persist::histoire::nature;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// Le numéro du fichier qu'on tient, dit à l'application : ce à quoi un accès reconnaît son document
/// (ACCES-3, fiche 559).
pub(super) type Numero = Arc<Mutex<Option<String>>>;

/// **Ce que devient le nom du fichier où l'on écrit**, dit à l'application.
#[derive(Default)]
pub(super) struct Nom {
    /// Un autre programme l'a remplacé ou effacé (🐞 281).
    pub(super) pris: AtomicBool,
    /// Déplacé, ou à la corbeille : le fichier vit, plus rien ne porte son nom (🐞 455).
    parti: AtomicBool,
    /// Déplacé, et suivi : sa nouvelle place, que l'application n'a pas encore prise.
    suivi: Mutex<Option<PathBuf>>,
    /// Son disque ne connaît pas les verrous : seul ce poste sait qu'on y écrit (🐞 453).
    d_ici: AtomicBool,
}

impl super::Scribe {
    /// Un autre programme a-t-il remplacé ou effacé le fichier où l'on écrit ?
    pub fn son_nom_est_pris(&self) -> bool {
        self.nom.pris.load(Ordering::Acquire)
    }

    /// Le fichier où l'on écrit a-t-il quitté sa place, vivant ? (🐞 455)
    pub fn il_est_parti(&self) -> bool {
        self.nom.parti.load(Ordering::Acquire)
    }

    /// **Sa nouvelle place, une fois** : il a été déplacé, et l'on y écrit déjà.
    pub fn a_suivi(&self) -> Option<PathBuf> {
        let suivi = &self.nom.suivi;
        suivi.lock().unwrap_or_else(PoisonError::into_inner).take()
    }

    /// Seul ce poste sait-il qu'on y écrit ? (🐞 453)
    pub fn verrou_d_ici_seulement(&self) -> bool {
        self.nom.d_ici.load(Ordering::Acquire)
    }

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
        let d_ici = self.fichier.d_ici_seulement();
        self.nom.d_ici.store(d_ici, Ordering::Release);
        self.nom.parti.store(false, Ordering::Release);
        self.dire_suivi(None);
    }

    fn dire_suivi(&self, ou: Option<PathBuf>) {
        *(self.nom.suivi.lock()).unwrap_or_else(PoisonError::into_inner) = ou;
    }

    /// **Déplacé, il est suivi** : le même fichier, sous un autre nom. Un brouillon est à Glucose : sa place ne change pas.
    fn suivre_le_fichier(&mut self, objets: &Objets) {
        if self.chemin.exists() || self.chemin.starts_with(&self.saisies) {
            return;
        }
        let ailleurs = lieu::du_fichier(&self.fichier);
        let Some(la) = ailleurs.filter(|la| deplace::se_suit(&self.chemin, la)) else {
            return;
        };
        self.chemin.clone_from(&la);
        objets.porter(Some(la.clone()));
        let _ = super::chute::tenter(|| self.la_frappe_suit());
        self.dire_suivi(Some(la));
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
    pub(super) fn verifier_son_nom(&mut self, objets: &Objets) {
        self.suivre_le_fichier(objets);
        let perdu = self.ecrit && !self.son_nom_est_a_lui();
        let pris = perdu && (numero::de(&self.chemin).is_some() || !vit_encore(&self.fichier));
        self.attente.pris = pris.then(|| self.dire_l_autre());
        self.nom.pris.store(pris, Ordering::Release);
        // Windows ne laisse pas déplacer un fichier qu'on tient : là, un nom qui disparaît est une clé débranchée.
        let parti = cfg!(unix) && perdu && !pris;
        self.nom.parti.store(parti, Ordering::Release);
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

    /// **Un brouillon change de nom au lieu de se recopier** (fiche 743) : rien ne se lit ni ne s'écrit, un disque plein l'accepte,
    /// et il n'existe jamais deux fois. `false` : il faut le recopier — un autre disque, ou Windows, qui ne renomme pas un fichier
    /// ouvert.
    pub(super) fn changer_de_nom(&self, vers: &Path) -> Result<bool, String> {
        // Son verrou est peut-être à côté de lui, sous son ancien nom (🐞 453).
        if !self.son_nom_est_a_lui() || self.fichier.d_ici_seulement() {
            return Ok(false);
        }
        match crate::persist::atomic::renommer_sans_ecraser(&self.chemin, vers) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                Err(crate::persist::verrou::dire(vers, &e))
            }
            // Renommé, mais ce dossier ne sait pas se pousser : il a changé de nom quand même.
            Err(_) => Ok(vers.exists() && !self.chemin.exists()),
        }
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
