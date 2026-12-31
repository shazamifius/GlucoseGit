//! **Un partage attend sur le disque tant qu'il n'est pas enregistré** (🐞 554).
//!
//! Android endort ou tue une application qu'on quitte, et l'on quitte Glucose aussitôt après avoir partagé. Une image et un lien ne
//! vivaient qu'en mémoire entre leur arrivée et leur pose dans le document : tué entre les deux, Glucose n'en savait plus rien.
//!
//! **Une entrée par partage**, dans `accueil/`, à côté des documents : ses octets, ou son lien, tels quels. Elle s'écrit d'un bloc
//! avant que le partage aille plus loin, et ne s'efface qu'une fois ce qu'il a posé **écrit dans le document, images comprises**. Au
//! lancement suivant, ce qui reste se livre de nouveau.
//!
//! # Jamais deux fois
//!
//! * Glucose tué entre l'enregistrement et l'effacement : l'entrée porte alors le nom des nœuds posés ([`marquer`]). S'ils sont dans
//!   le document avec leurs images, elle a fini.
//! * **Tué entre le nœud et son image** : ce qu'on écrit passe avant les photos (🐞 562). Le nœud est là, sans ses octets : l'entrée
//!   les lui rend ([`Suite::SansImages`]), sans rien poser de plus.
//! * Android rejoue l'intention d'un partage interrompu : la même chose arrive alors que l'entrée est encore là. L'entrée l'emporte
//!   ([`recevoir`]).

use super::partage::{self, Partage};
use super::rapatrier;
use crate::persist::atomic::{ecrire_d_un_bloc, ecrire_en_flux};
use crate::persist::lignes::{echapper, relire};
use std::collections::hash_map::DefaultHasher;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
#[cfg(not(test))]
use std::sync::{Mutex, PoisonError};

const DOSSIER: &str = "accueil";
const PARTAGE: &str = "partage";
const POSE: &str = "pose";

/// **Les entrées d'un dossier**, et celles que ce lancement a livrées.
#[derive(Debug, Default)]
pub struct Accueil {
    dossier: Option<PathBuf>,
    /// Livrées, pas encore posées : le numéro de leur annonce, et leur fichier.
    en_route: BTreeMap<u64, PathBuf>,
    /// Celles d'un lancement d'avant, et ce qu'elles contiennent : lues une fois.
    d_avant: Option<Vec<(PathBuf, u64)>>,
}

#[cfg(not(test))]
static ACCUEIL: Mutex<Accueil> = Mutex::new(Accueil {
    dossier: None,
    en_route: BTreeMap::new(),
    d_avant: None,
});

#[cfg(test)]
thread_local! {
    /// L'accueil d'une épreuve : un dossier à elle, et un lancement neuf à chaque fois qu'elle le pose.
    static A_L_ESSAI: std::cell::RefCell<Option<Accueil>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) fn a_l_essai(dossier: &Path) {
    A_L_ESSAI.with(|a| *a.borrow_mut() = Some(Accueil::dans(dossier)));
}

/// Fait ceci de l'accueil de l'application, s'il y en a un : sur un bureau, rien n'est partagé ainsi.
#[cfg(test)]
fn avec<T>(faire: impl FnOnce(&mut Accueil) -> T) -> Option<T> {
    A_L_ESSAI.with(|a| a.borrow_mut().as_mut().map(faire))
}

/// Fait ceci de l'accueil de l'application, s'il y en a un : sur un bureau, rien n'est partagé ainsi.
#[cfg(not(test))]
fn avec<T>(faire: impl FnOnce(&mut Accueil) -> T) -> Option<T> {
    let mut accueil = ACCUEIL.lock().unwrap_or_else(PoisonError::into_inner);
    if accueil.dossier.is_none() {
        accueil.dossier = Some(super::telechargements::de_l_application()?.with_file_name(DOSSIER));
    }
    Some(faire(&mut accueil))
}

/// **Reçoit un partage d'une autre application** : il s'écrit, puis part comme avant.
pub fn recevoir(mut partage: Partage) {
    let numero = *(partage.numero).get_or_insert_with(rapatrier::numero_suivant);
    match avec(|a| a.garder(numero, &partage)) {
        Some(Garde::DejaLa) => partage::renoncer(numero),
        Some(Garde::Ecrit) | None => partage::recevoir(partage),
        Some(Garde::Impossible(e)) => {
            crate::dire_erreur!("[Glucose] partage : il n'attend qu'en mémoire : {e}");
            partage::recevoir(partage);
        }
    }
}

/// Le fichier du partage de ce numéro, s'il en a un.
pub fn en_route(numero: u64) -> Option<PathBuf> {
    avec(|a| a.en_route.remove(&numero)).flatten()
}

/// **Où en sont les nœuds d'une entrée**, dans le document ouvert.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Suite {
    /// Un autre document les porte.
    Ailleurs,
    /// Rien n'est posé.
    Absents,
    /// Ils y sont, et il leur manque des octets.
    SansImages,
    Finis,
}

/// **Ce qu'un lancement d'avant n'a pas fini.**
#[derive(Debug, Default)]
pub struct Reste {
    /// À livrer, comme s'ils venaient d'arriver.
    pub a_livrer: Vec<Partage>,
    /// Posés sans leurs images : l'entrée, ce qu'elle porte, et ses nœuds.
    pub sans_images: Vec<(PathBuf, Partage, Vec<String>)>,
}

/// Ce qui reste, selon ce que le document ouvert dit de ces nœuds.
pub fn reprendre(suite: impl Fn(&str, &[String]) -> Suite) -> Reste {
    avec(|a| a.reprendre(suite)).unwrap_or_default()
}

/// Ce que devient un partage qu'on veut garder.
#[derive(Debug)]
pub enum Garde {
    Ecrit,
    /// Une entrée d'un lancement d'avant porte la même chose : l'intention est rejouée.
    DejaLa,
    Impossible(std::io::Error),
}

impl Accueil {
    #[cfg(test)]
    fn dans(dossier: &Path) -> Self {
        Self {
            dossier: Some(dossier.to_path_buf()),
            ..Self::default()
        }
    }

    /// Les entrées d'un lancement d'avant, les plus vieilles d'abord. À lire avant d'en écrire une.
    fn d_avant(&mut self) -> &mut Vec<(PathBuf, u64)> {
        let dossier = self.dossier.clone().unwrap_or_default();
        self.d_avant.get_or_insert_with(|| {
            let lus = std::fs::read_dir(dossier).into_iter().flatten().flatten();
            let mut chemins: Vec<PathBuf> = lus
                .map(|e| e.path())
                .filter(|c| c.extension().is_some_and(|e| e == PARTAGE))
                .collect();
            chemins.sort();
            let empreinte = |c: PathBuf| Some((lire(&c).map(|p| empreinte(&p))?, c));
            let lues = chemins.into_iter().filter_map(empreinte);
            lues.map(|(e, c)| (c, e)).collect()
        })
    }

    pub fn garder(&mut self, numero: u64, partage: &Partage) -> Garde {
        let la_sienne = empreinte(partage);
        let anciennes = self.d_avant();
        if let Some(rang) = anciennes.iter().position(|(_, e)| *e == la_sienne) {
            // Une seule fois : partagée de nouveau exprès, la même image se pose.
            anciennes[rang].1 = 0;
            // Ses fichiers viennent d'être copiés une seconde fois.
            for copie in &partage.chemins {
                let _ = std::fs::remove_file(copie);
            }
            return Garde::DejaLa;
        }
        let nom = format!(
            "{:016}-{numero}.{PARTAGE}",
            crate::boite_noire::sondes::maintenant_ms()
        );
        let chemin = self.dossier.clone().unwrap_or_default().join(nom);
        match ecrire(&chemin, partage) {
            Ok(()) => {
                self.en_route.insert(numero, chemin);
                Garde::Ecrit
            }
            Err(e) => Garde::Impossible(e),
        }
    }

    pub fn reprendre(&mut self, suite: impl Fn(&str, &[String]) -> Suite) -> Reste {
        let mut reste = Reste::default();
        let mut livrees = Vec::new();
        for (chemin, _) in self.d_avant() {
            if !chemin.exists() {
                continue;
            }
            let (document, noeuds) = marque(chemin).unwrap_or_default();
            let ou = match noeuds.is_empty() {
                true => Suite::Absents,
                false => suite(&document, &noeuds),
            };
            match ou {
                Suite::Finis => effacer(chemin),
                // On verra quand il s'ouvrira.
                Suite::Ailleurs => {}
                Suite::Absents => livrees.extend(lire(chemin).map(|p| (chemin.clone(), p))),
                Suite::SansImages => {
                    (reste.sans_images).extend(lire(chemin).map(|p| (chemin.clone(), p, noeuds)))
                }
            }
        }
        for (chemin, mut partage) in livrees {
            let numero = rapatrier::numero_suivant();
            partage.numero = Some(numero);
            // Livrée : elle a désormais un numéro, et n'est plus à reprendre.
            if let Some(ancienne) = self.d_avant().iter_mut().find(|(c, _)| *c == chemin) {
                ancienne.0 = PathBuf::new();
            }
            self.en_route.insert(numero, chemin);
            reste.a_livrer.push(partage);
        }
        reste
    }
}

/// **Ce que ce partage a posé**, et dans quel document : à écrire avant que le document le soit.
pub fn marquer(entree: &Path, document: &str, noeuds: &[String]) -> std::io::Result<()> {
    let ligne = [&[document.to_string()], noeuds].concat();
    let ligne: Vec<String> = ligne.iter().map(|c| echapper(c)).collect();
    ecrire_d_un_bloc(&entree.with_extension(POSE), ligne.join("\t").as_bytes())
}

/// **Le document a changé de fichier** : les marques qui le nommaient le suivent. Sinon, le lancement suivant chercherait ces nœuds
/// dans un document qui n'existe plus, et leur partage attendrait toujours.
pub fn suivre(avant: &str, apres: &str) {
    let dossier = avec(|a| a.dossier.clone()).flatten();
    let entrees = dossier.and_then(|d| std::fs::read_dir(d).ok());
    for entree in entrees.into_iter().flatten().flatten().map(|e| e.path()) {
        if entree.extension().is_none_or(|e| e != PARTAGE) {
            continue;
        }
        let Some((_, noeuds)) = marque(&entree).filter(|(document, _)| document == avant) else {
            continue;
        };
        if let Err(e) = marquer(&entree, apres, &noeuds) {
            crate::dire_erreur!("[Glucose] partage : sa marque ne suit pas : {e}");
        }
    }
}

fn marque(entree: &Path) -> Option<(String, Vec<String>)> {
    let lu = std::fs::read_to_string(entree.with_extension(POSE)).ok()?;
    let mut champs = lu.split('\t').map(relire);
    Some((champs.next()?, champs.collect()))
}

/// **Ce partage est dans le document**, écrit : son entrée a fini. Elle d'abord, sa marque ensuite.
pub fn effacer(entree: &Path) {
    if let Err(e) = std::fs::remove_file(entree) {
        crate::dire_erreur!("[Glucose] partage : son entrée ne s'efface pas : {e}");
        return;
    }
    let _ = std::fs::remove_file(entree.with_extension(POSE));
}

/// Ce qu'un partage contient, pour reconnaître le même. Une copie sur le disque se reconnaît à sa taille : son nom a pu changer.
fn empreinte(p: &Partage) -> u64 {
    let mut h = DefaultHasher::new();
    p.texte.hash(&mut h);
    (p.recus.iter()).for_each(|r| r.octets.hash(&mut h));
    (p.chemins.iter()).for_each(|c| std::fs::metadata(c).map(|m| m.len()).ok().hash(&mut h));
    // Zéro dit « déjà reconnue ».
    h.finish().max(1)
}

/// Un partage dans un fichier : une ligne par chose qu'il dit, une ligne vide, puis les octets de ses images bout à bout.
fn ecrire(chemin: &Path, p: &Partage) -> std::io::Result<()> {
    if let Some(dossier) = chemin.parent() {
        std::fs::create_dir_all(dossier)?;
    }
    let mut entete = format!("illisibles\t{}\n", p.illisibles);
    let mut dire = |quoi: &str, champ: &str| {
        entete.push_str(&format!("{quoi}\t{}\n", echapper(champ)));
    };
    (p.texte.iter()).for_each(|t| dire("texte", t));
    (p.manques.iter()).for_each(|m| dire("manque", m));
    (p.chemins.iter()).for_each(|c| dire("fichier", &c.to_string_lossy()));
    (p.recus.iter()).for_each(|r| dire(&format!("image\t{}", r.octets.len()), &r.nom));
    ecrire_en_flux(chemin, |sortie| {
        writeln!(sortie, "{entete}")?;
        (p.recus.iter()).try_for_each(|r| sortie.write_all(&r.octets))
    })
}

fn lire(chemin: &Path) -> Option<Partage> {
    let mut fichier = std::io::BufReader::new(std::fs::File::open(chemin).ok()?);
    let mut partage = Partage::default();
    let mut images = Vec::new();
    loop {
        let mut ligne = String::new();
        fichier.read_line(&mut ligne).ok()?;
        let ligne = ligne.trim_end_matches('\n');
        let Some((quoi, reste)) = ligne.split_once('\t') else {
            break;
        };
        match quoi {
            "illisibles" => partage.illisibles = reste.parse().ok()?,
            "texte" => partage.texte = Some(relire(reste)),
            "manque" => partage.manques.push(relire(reste)),
            "fichier" => partage.chemins.push(PathBuf::from(relire(reste))),
            "image" => {
                let (longueur, nom) = reste.split_once('\t')?;
                images.push((longueur.parse::<usize>().ok()?, relire(nom)));
            }
            // Une chose d'une version à venir.
            _ => {}
        }
    }
    for (longueur, nom) in images {
        let mut octets = Vec::new();
        (&mut fichier)
            .take(longueur as u64)
            .read_to_end(&mut octets)
            .ok()?;
        partage
            .recus
            .extend(super::moisson::Recu::nouveau(&nom, octets));
    }
    Some(partage)
}

#[cfg(test)]
mod tests;
