//! **Un autre programme a remplacé le document ouvert** (🐞 281, fiche 535) : Syncthing, Nextcloud, un « Remettre en
//! place » de l'explorateur posent leur version par-dessus, sous le même nom. Hors de Windows, rien ne les en empêche ;
//! Glucose continuait dans l'ancien fichier, qui n'avait plus de nom, et tout s'y perdait à la fermeture.
//!
//! **Deux versions existent, on garde les deux** : la leur garde le nom ; la nôtre, encore entière sous notre main, reprend
//! vie à côté, sous un nom à elle, et l'écriture y continue. **C'est la même, à l'octet près ?** On continue dedans : une
//! copie identique, ou la clé qu'on vient de rebrancher. Effacé, il retrouve son nom dès qu'un geste s'écrit : personne
//! d'autre ne le porte. Déplacé ou renommé ailleurs, il vit toujours : rien à faire.

use super::{Ordre, Plume};
use crate::persist::{atomic, objets::Objets, verrou};
use crate::plateforme::numero;
use glucose_core::persist::histoire;
use std::fs::{File, OpenOptions};
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Ce qui est arrivé au fichier, et où le document continue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remplace {
    pub ancien: PathBuf,
    /// Le même que l'ancien, s'il avait été effacé.
    pub neuf: PathBuf,
}

impl Plume {
    /// **Ce nom désigne-t-il encore le fichier qu'on écrit ?** Demandé une fois par tour. Ce qui en sort se retient : la
    /// suite pour l'application, ou pourquoi il n'y en a pas — réessayé à chaque tour, et rien n'est « enregistré » d'ici là.
    pub(super) fn verifier_son_nom(&mut self, objets: &Objets) {
        let la = numero::de(&self.chemin);
        if la == self.numero && self.fichier.metadata().is_ok() {
            return;
        }
        let fait = match la.is_some() && self.il_est_identique() {
            true => self.continuer_dedans(la).map(|()| None),
            false => self.garder_les_deux(la.is_none(), objets),
        };
        self.attente.orphelin = fait.as_ref().err().cloned();
        if let (Ok(Some(r)), Ok(mut place)) = (fait, self.remplace.lock()) {
            *place = Some(r);
            super::refus::reveiller();
        }
    }

    /// Le fichier de ce nom porte-t-il exactement ce qu'on a écrit, ni plus ni moins ?
    fn il_est_identique(&self) -> bool {
        let lu = File::open(&self.chemin).ok();
        lu.and_then(|f| histoire::ouvrir(&mut BufReader::new(f)).ok())
            .is_some_and(|o| (o.fin, o.chaine) == (self.fin, self.chaine))
    }

    /// Un système qui change de numéro pour le même fichier le refuse, tenu par nous-mêmes : l'ancienne poignée vaut encore.
    fn continuer_dedans(&mut self, la: Option<String>) -> Result<(), String> {
        match verrou::ouvrir_seul(&mut OpenOptions::new(), &self.chemin) {
            Ok(f) => self.fichier = f,
            Err(e) if !vit_encore(&self.fichier) => return Err(e),
            Err(_) => {}
        }
        self.numero = la;
        Ok(())
    }

    fn garder_les_deux(
        &mut self,
        absent: bool,
        objets: &Objets,
    ) -> Result<Option<Remplace>, String> {
        if absent && (vit_encore(&self.fichier) || !self.un_geste_s_ecrit()) {
            return Ok(None); // Déplacé ; ou effacé exprès, et rien ne s'y est fait depuis.
        }
        let ancien = self.chemin.clone();
        let fin = self.fin;
        let neuf = atomic::poser_sous_un_nom_libre(noms(&ancien, absent), |temp| {
            let mut source = &self.fichier;
            source.seek(SeekFrom::Start(0))?;
            let mut la_bas = File::create(temp)?;
            if std::io::copy(&mut source.take(fin), &mut la_bas)? < fin {
                return Err(std::io::ErrorKind::UnexpectedEof.into());
            }
            la_bas.sync_all()
        })
        .map_err(|e| verrou::dire(&ancien, &e))?;
        self.fichier = verrou::ouvrir_seul(&mut OpenOptions::new(), &neuf)?;
        self.chemin.clone_from(&neuf);
        self.tout_est_pousse();
        self.numero = numero::de(&neuf);
        objets.porter(Some(neuf.clone()));
        self.la_frappe_suit();
        Ok(Some(Remplace { ancien, neuf }))
    }

    fn un_geste_s_ecrit(&self) -> bool {
        let a = &self.attente;
        a.depuis
            .iter()
            .chain(&a.textes)
            .any(|o| matches!(o, Ordre::Geste(_)))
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

/// Le nom de notre version : le sien s'il est libre, sinon à côté du leur.
fn noms(document: &Path, efface: bool) -> impl Iterator<Item = PathBuf> {
    let (dossier, nom) = (
        document.to_path_buf(),
        document.file_stem().unwrap_or_default(),
    );
    let nom = nom.to_string_lossy().into_owned();
    let extension = document
        .extension()
        .map(|e| e.to_string_lossy().into_owned());
    let nomme = move |n: u32| {
        let suite = if n == 1 {
            String::new()
        } else {
            format!(" {n}")
        };
        let mut neuf = format!("{nom} (version de cet appareil{suite})");
        if let Some(e) = &extension {
            neuf = format!("{neuf}.{e}");
        }
        dossier.with_file_name(neuf)
    };
    (efface.then(|| document.to_path_buf()).into_iter()).chain((1..100).map(nomme))
}
