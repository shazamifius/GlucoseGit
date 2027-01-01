//! **« C'est moi »** (fiche 708) : les autres appareils de la personne, reconnus par elle. Chacun signe d'un nom à lui, et elle lisait
//! « Lapin Rouge » sous ses propres mots.
//!
//! **Cela ne sort pas de l'appareil** : ni dans le document, ni dans un canevas partagé, ni pour une IA. Une main se retient par son
//! identifiant, jamais par son nom : un autre qui prendrait le même nom reste un autre.

use crate::persist::atomic;
use glucose_core::persist::histoire::Auteur;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// La première ligne du fichier : une version d'après qui le change la change aussi.
const ENTETE: &str = "glucose-moi 1";

/// Les mains reconnues. Sans fichier (une épreuve sans dossier), rien ne se lit ni ne s'écrit.
#[derive(Default)]
pub struct Moi {
    fichier: Option<PathBuf>,
    mains: BTreeSet<u64>,
}

impl Moi {
    pub(super) fn habiter(&mut self, fichier: PathBuf) {
        self.mains = std::fs::read_to_string(&fichier)
            .map(|texte| lire(&texte))
            .unwrap_or_default();
        self.fichier = Some(fichier);
    }

    /// Cette main est-elle un autre appareil de la personne ? Une IA, jamais.
    pub fn est(&self, a: &Auteur) -> bool {
        !a.agent && self.mains.contains(&a.id)
    }

    /// **Reconnaît cette main, ou l'oublie.** Ce qui ne s'écrit pas vaut jusqu'à la fermeture.
    pub fn basculer(&mut self, main: u64) -> std::io::Result<()> {
        if !self.mains.remove(&main) {
            self.mains.insert(main);
        }
        let Some(fichier) = &self.fichier else {
            return Ok(());
        };
        let mains = self.mains.iter().map(|m| format!("{m:016x}\n"));
        let texte = format!("{ENTETE}\n{}", mains.collect::<String>());
        atomic::ecrire_d_un_bloc(fichier, texte.as_bytes())
    }
}

/// Un fichier d'une autre version ne se devine pas : aucune main.
fn lire(texte: &str) -> BTreeSet<u64> {
    let mut lignes = texte.lines();
    if lignes.next() != Some(ENTETE) {
        return BTreeSet::new();
    }
    lignes
        .filter_map(|l| u64::from_str_radix(l, 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neuve_708_une_main_reconnue_le_reste_et_s_oublie() {
        let dossier = crate::epreuve::Dossier::nouveau("moi");
        let fichier = dossier.join("moi.txt");
        let telephone = Auteur::d_un_participant("marque", "Lapin Rouge");
        let homonyme = Auteur::d_un_participant("une autre", "Lapin Rouge");
        let mut moi = Moi::default();
        moi.habiter(fichier.clone());
        assert!(!moi.est(&telephone));
        moi.basculer(telephone.id).expect("écrit");
        let mut relu = Moi::default();
        relu.habiter(fichier.clone());
        assert!(relu.est(&telephone) && !relu.est(&homonyme));
        let ia = Auteur {
            agent: true,
            ..telephone.clone()
        };
        assert!(!relu.est(&ia), "une IA n'est jamais la personne");
        relu.basculer(telephone.id).expect("écrit");
        moi.habiter(fichier);
        assert!(!moi.est(&telephone));
        assert!(lire("glucose-moi 2\n00000000000000ff\n").is_empty());
    }
}
