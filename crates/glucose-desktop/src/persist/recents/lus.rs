//! **Ce qu'il a lu de chaque document, sur cet appareil** (LU-1, fiche 690).
//!
//! # Une date et une courte liste
//!
//! Tout ce qui est venu jusqu'à une date est lu ; après elle, chaque nœud lu se nomme. Dès que rien
//! d'ancien n'attend plus, la date avance et la liste se vide : elle ne garde que ce qu'il a lu dans le
//! désordre.
//!
//! # Jamais ailleurs qu'ici
//!
//! **Ce qu'on a lu ou pas ne sort jamais de l'appareil** : ni dans le document, ni dans un canevas partagé,
//! ni dans ce qu'une IA lit. C'est un fichier du dossier de Glucose, nommé d'une empreinte du chemin de son
//! document, à côté de sa vignette.
//!
//! # Un document qu'on ouvre pour la première fois est lu
//!
//! Sans fichier ici, tout ce qu'il porte déjà passe pour lu. Un document de cinq cents nœuds s'illuminerait
//! d'un bout à l'autre, et ne dirait rien.

use crate::persist::atomic;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// La première ligne du fichier : une version d'après qui le change la change aussi.
const ENTETE: &str = "glucose-lus 1";

/// **Ce qui est lu d'un document.** Les dates sont celles de son histoire, en millisecondes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lu {
    /// Tout ce qui est venu jusque-là est lu.
    pub jusqu_a: i64,
    /// Et ceux-ci, venus après : par tableau et par nœud, la date de ce qu'il en a lu.
    apres: BTreeMap<(String, String), i64>,
}

impl Lu {
    pub fn jusqu_a(date: i64) -> Self {
        Self {
            jusqu_a: date,
            apres: BTreeMap::new(),
        }
    }

    /// **A-t-il lu ce nœud, tel qu'il est depuis `date` ?**
    pub fn porte(&self, tableau: &str, id: &str, date: i64) -> bool {
        date <= self.jusqu_a
            || (self.apres.get(&(tableau.to_string(), id.to_string()))).is_some_and(|d| *d >= date)
    }

    pub fn noter(&mut self, tableau: &str, id: &str, date: i64) {
        self.apres
            .insert((tableau.to_string(), id.to_string()), date);
    }

    /// **La date avance jusqu'à ce qui attend encore** : `attend` est la plus ancienne date non lue, s'il en reste.
    pub fn resserrer(&mut self, attend: Option<i64>) {
        let lue = self.apres.values().copied().max().unwrap_or(self.jusqu_a);
        let borne = attend.map_or(lue, |d| lue.min(d - 1));
        self.jusqu_a = self.jusqu_a.max(borne);
        let jusqu_a = self.jusqu_a;
        self.apres.retain(|_, d| *d > jusqu_a);
    }

    fn lire(texte: &str) -> Option<Self> {
        let mut lignes = texte.lines();
        if lignes.next() != Some(ENTETE) {
            return None;
        }
        let mut lu = Self::jusqu_a(lignes.next()?.parse().ok()?);
        for ligne in lignes {
            let mut mots = ligne.splitn(3, '\t');
            if let (Some(date), Some(tableau), Some(id)) = (mots.next(), mots.next(), mots.next()) {
                lu.noter(tableau, id, date.parse().ok()?);
            }
        }
        Some(lu)
    }

    fn ecrire(&self) -> String {
        let mut texte = format!("{ENTETE}\n{}\n", self.jusqu_a);
        for ((tableau, id), date) in &self.apres {
            // Un nom qui couperait la ligne ne s'écrit pas : ce nœud redeviendrait nouveau, rien de plus.
            if !format!("{tableau}{id}").contains(['\t', '\n', '\r']) {
                texte.push_str(&format!("{date}\t{tableau}\t{id}\n"));
            }
        }
        texte
    }
}

/// **Le dossier de ces fichiers.** Vide (une épreuve sans dossier), rien ne se lit ni ne s'écrit.
#[derive(Default)]
pub struct Rayon(PathBuf);

impl Rayon {
    pub(super) fn habiter(&mut self, dossier: PathBuf) {
        self.0 = dossier;
    }

    fn fichier(&self, document: &Path) -> PathBuf {
        let nom = crate::chemins::nom_des_lus(&document.to_string_lossy());
        self.0.join(nom)
    }

    /// Ce qui est lu de ce document ; `None` s'il s'ouvre ici pour la première fois, ou si le fichier ne se lit pas.
    pub fn lire(&self, document: &Path) -> Option<Lu> {
        Lu::lire(&std::fs::read_to_string(self.fichier(document)).ok()?)
    }

    pub fn garder(&self, document: &Path, lu: &Lu) -> std::io::Result<()> {
        if self.0.as_os_str().is_empty() {
            return Ok(());
        }
        std::fs::create_dir_all(&self.0)?;
        atomic::ecrire_d_un_bloc(&self.fichier(document), lu.ecrire().as_bytes())
    }

    /// Ce document a changé de nom.
    pub(super) fn suivre(&self, avant: &Path, apres: &Path) {
        // Copié d'abord : à mi-chemin, l'ancien est encore là.
        if atomic::copier_d_un_bloc(&self.fichier(avant), &self.fichier(apres)).is_ok() {
            self.oublier(avant);
        }
    }

    /// Ce document est supprimé, ou retiré de la liste.
    pub(super) fn oublier(&self, document: &Path) {
        let _ = std::fs::remove_file(self.fichier(document));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lu_690_la_date_avance_et_la_liste_se_vide() {
        let mut lu = Lu::jusqu_a(10);
        assert!(lu.porte("t", "ancien", 10) && !lu.porte("t", "neuf", 11));
        lu.noter("t", "b", 20);
        lu.resserrer(Some(15));
        assert_eq!(lu.jusqu_a, 14, "ce qui attend depuis 15 attend encore");
        assert!(lu.porte("t", "b", 20) && !lu.porte("t", "a", 15));
        assert!(!lu.porte("t", "b", 21), "récrit depuis");
        lu.noter("t", "a", 15);
        lu.resserrer(None);
        assert_eq!(lu, Lu::jusqu_a(20), "plus rien n'attend : une date suffit");
    }

    #[test]
    fn lu_690_ce_qui_s_ecrit_se_relit_et_suit_son_document() {
        let dossier = crate::epreuve::Dossier::nouveau("lus-690");
        let mut rayon = Rayon::default();
        rayon.habiter(dossier.join("lus"));
        let (a, b) = (Path::new("/d/a.glucose"), Path::new("/d/b.glucose"));
        assert_eq!(rayon.lire(a), None, "jamais ouvert ici");
        let mut lu = Lu::jusqu_a(5);
        lu.noter("tableau à moi", "un nœud", 9);
        rayon.garder(a, &lu).expect("s'écrit");
        assert_eq!(rayon.lire(a), Some(lu.clone()));
        rayon.suivre(a, b);
        assert_eq!((rayon.lire(a), rayon.lire(b)), (None, Some(lu)));
        rayon.oublier(b);
        assert_eq!(rayon.lire(b), None);
    }
}
