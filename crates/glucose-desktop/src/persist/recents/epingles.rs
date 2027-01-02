//! **Les documents épinglés** (RECENTS-3) : une étoile, et le document reste en tête de la liste.
//!
//! # Où elles se retiennent
//!
//! Dans leur propre fichier, à côté des documents connus, une ligne chacune, écrite comme eux
//! ([`crate::recensement::connus`]) : le chemin, puis le numéro du fichier. Une marque ajoutée à la
//! ligne d'un document connu aurait perdu la liste d'une version d'avant : elle ne reconnaît un numéro
//! qu'en fin de ligne, et aurait pris le numéro et la marque pour la suite du nom.
//!
//! # Une épingle suit son document
//!
//! Renommé dans Glucose, on le lui dit ([`Recents::suivre`]) ; renommé ou déplacé dehors, son numéro le
//! retrouve parmi ceux de la liste. Disparu, il reste montré, introuvable, tant qu'on ne l'oublie pas.

use super::vignettes::Vignettes;
use super::{touche, Document, Sorte};
use crate::persist::atomic;
use crate::plateforme::numero;
use crate::recensement::connus::{self, Connu};
use std::collections::HashSet;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

/// **Ce que Glucose garde de chaque document de la liste**, à côté d'elle : son épingle et sa vignette.
#[derive(Default)]
pub struct Recents {
    /// Le fichier des épingles.
    epingles: PathBuf,
    pub vignettes: Vignettes,
    /// Ce qu'il a lu de chacun (LU-1).
    pub lus: super::lus::Rayon,
    /// Ses autres appareils.
    pub moi: super::moi::Moi,
}

impl Recents {
    /// Tout vit dans ce dossier, celui de Glucose.
    pub fn habiter(&mut self, dossier: &Path) {
        self.epingles = dossier.join(crate::chemins::EPINGLES);
        self.vignettes
            .habiter(dossier.join(crate::chemins::VIGNETTES));
        self.lus.habiter(dossier.join(crate::chemins::LUS));
        self.moi.habiter(dossier.join(crate::chemins::MOI));
    }

    /// Les épinglés, dans l'ordre où ils l'ont été ; un fichier absent n'en a aucun.
    fn lire(&self) -> Result<Vec<Connu>, Error> {
        match std::fs::read_to_string(&self.epingles) {
            Ok(texte) => Ok(connus::lire(&texte)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(e),
        }
    }

    fn ecrire(&self, liste: &[Connu]) -> Result<(), Error> {
        atomic::ecrire_d_un_bloc(&self.epingles, connus::ecrire(liste).as_bytes())
    }

    /// **Épingle ce document, ou le détache** ; rend s'il l'est maintenant. Une liste qui ne se lit pas
    /// ne se récrit pas : elle perdrait les autres.
    pub fn basculer(&self, chemin: &Path) -> Result<bool, Error> {
        let mut liste = self.lire()?;
        let avant = liste.len();
        liste.retain(|e| e.chemin != chemin);
        let epingle = liste.len() == avant;
        if epingle {
            liste.push(Connu::numerote(chemin));
        }
        self.ecrire(&liste)?;
        Ok(epingle)
    }

    /// **Les épinglés, chacun où il est maintenant** : un document disparu de sa place se retrouve par
    /// son numéro parmi ceux de la liste, et les épingles s'en souviennent.
    pub fn epingles(&self, documents: &[Document]) -> Vec<Connu> {
        let mut liste = self.lire().unwrap_or_default();
        let deja: HashSet<PathBuf> = liste.iter().map(|e| e.chemin.clone()).collect();
        let mut appris = false;
        for epingle in &mut liste {
            if touche(&epingle.chemin).is_some() {
                // Un fichier qu'un autre logiciel a remplacé a changé de numéro.
                let actuel = numero::de(&epingle.chemin);
                if actuel.is_some() && actuel != epingle.numero {
                    epingle.numero = actuel;
                    appris = true;
                }
                continue;
            }
            let ailleurs = ou_est(epingle, documents).filter(|p| !deja.contains(p));
            if let Some(ailleurs) = ailleurs {
                epingle.chemin = ailleurs;
                appris = true;
            }
        }
        if appris {
            // Ce qui ne s'écrit pas se réapprendra à la prochaine ouverture.
            let _ = self.ecrire(&liste);
        }
        liste
    }

    /// **Ce document a changé de nom** : son épingle et sa vignette le suivent.
    pub fn suivre(&self, avant: &Path, apres: &Path) {
        self.vignettes.suivre(avant, apres);
        self.lus.suivre(avant, apres);
        let mut liste = self.lire().unwrap_or_default();
        if let Some(epingle) = liste.iter_mut().find(|e| e.chemin == avant) {
            *epingle = Connu::numerote(apres);
            let _ = self.ecrire(&liste);
        }
    }

    /// **Ce document est supprimé, ou retiré de la liste** : rien n'en reste ici.
    pub fn oublier(&self, chemin: &Path) {
        self.vignettes.oublier(chemin);
        self.lus.oublier(chemin);
        let mut liste = self.lire().unwrap_or_default();
        let avant = liste.len();
        liste.retain(|e| e.chemin != chemin);
        if liste.len() != avant {
            let _ = self.ecrire(&liste);
        }
    }
}

/// Le document de la liste qui porte le numéro de cette épingle.
fn ou_est(epingle: &Connu, documents: &[Document]) -> Option<PathBuf> {
    let numero = epingle.numero.as_ref()?;
    (documents.iter())
        .filter(|d| d.touche.is_some())
        .find(|d| numero::de(&d.chemin).as_ref() == Some(numero))
        .map(|d| d.chemin.clone())
}

/// **La liste, les épinglés en tête**, chacun gardant l'ordre qu'il avait : celui des récents. Un
/// épinglé que la liste ne porte pas s'y ajoute, introuvable s'il a disparu.
///
/// `tete` dit lesquels passent devant : les épinglés à l'ouverture de la liste. Une étoile touchée
/// ensuite s'allume sans rien déplacer — la ligne d'à côté viendrait sous le doigt, et un second
/// toucher épinglerait un autre document.
pub fn en_tete(
    mut documents: Vec<Document>,
    epingles: &[Connu],
    tete: &HashSet<PathBuf>,
) -> Vec<Document> {
    for epingle in epingles {
        if !documents.iter().any(|d| d.chemin == epingle.chemin) {
            let touche = touche(&epingle.chemin);
            documents.push(Document {
                chemin: epingle.chemin.clone(),
                sorte: match touche {
                    Some(_) => Sorte::JamaisOuvert,
                    None => Sorte::Introuvable,
                },
                touche,
                epingle: true,
                pas_envoye: None,
            });
        }
    }
    for document in &mut documents {
        document.epingle = epingles.iter().any(|e| e.chemin == document.chemin);
    }
    let (mut devant, derriere): (Vec<Document>, Vec<Document>) =
        (documents.into_iter()).partition(|d| tete.contains(&d.chemin));
    devant.extend(derriere);
    devant
}

#[cfg(test)]
mod tests;
