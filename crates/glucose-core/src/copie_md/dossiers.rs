//! **Les dossiers d'un tableau** : un par membrane, dans celui de sa mère, et un nom libre pour chacun.

use super::{nom_libre, nom_sur, titre_de_membrane, Pris};
use crate::types::{Annotation, Board};
use std::collections::{HashMap, HashSet};

/// **Ce qu'un chemin de dossiers prend au plus**, en octets, depuis la racine de la copie. Le plus court des
/// systèmes qu'on sert, macOS, refuse un chemin de plus de 1 024 octets (`PATH_MAX`, `sys/syslimits.h`) : une
/// moitié pour ces dossiers, l'autre pour le dossier choisi et le nom du fichier (255 au plus). Une borne de
/// sûreté : au-delà, une membrane ne fait plus de dossier et ce qu'elle contient reste dans celui de sa mère ; la carte
/// `.canvas` garde le groupe. Sans elle, le disque refusait, et la copie s'arrêtait là (🐞 439).
pub(super) const DOSSIERS_MAX: usize = 512;

/// Les dossiers d'un tableau, et les noms déjà pris dans chacun.
pub(super) struct Dossiers<'a> {
    racine: String,
    membranes: HashMap<&'a str, &'a Annotation>,
    /// Le chemin des membranes déjà rencontrées.
    chemins: HashMap<&'a str, Vec<String>>,
    /// Les noms pris, dossiers et fichiers ensemble : un disque ne laisse pas un fichier `Note.md` à côté d'un
    /// dossier `Note.md`.
    pris: HashMap<Vec<String>, Pris>,
}

impl<'a> Dossiers<'a> {
    pub(super) fn du_tableau(b: &'a Board, racine: String) -> Self {
        let mut membranes = HashMap::new();
        for a in &b.annotations {
            if matches!(a, Annotation::Membrane { .. }) {
                membranes.entry(a.id()).or_insert(a);
            }
        }
        Self {
            racine,
            membranes,
            chemins: HashMap::new(),
            pris: HashMap::new(),
        }
    }

    /// **Le chemin d'un fichier neuf**, d'un nom libre, dans le dossier de sa membrane (ou au bord du tableau).
    pub(super) fn fichier(
        &mut self,
        membrane: Option<&str>,
        nom: &str,
        extension: &str,
    ) -> Vec<String> {
        let mut chemin = self.de(membrane);
        let freres = self.pris.entry(chemin.clone()).or_default();
        chemin.push(nom_libre(freres, nom, extension));
        chemin
    }

    /// Le dossier d'une membrane : on remonte jusqu'à une mère déjà rencontrée, puis on redescend en nommant. Une
    /// membrane qui s'enroule sur elle-même s'arrête au premier tour ; une qui n'existe plus est le bord.
    fn de(&mut self, membrane: Option<&str>) -> Vec<String> {
        let (mut a_nommer, mut vues) = (Vec::new(), HashSet::new());
        let mut ici = membrane.and_then(|m| self.membranes.get(m).copied());
        let mut chemin = loop {
            let Some(m) = ici.filter(|m| vues.insert(m.id())) else {
                break vec![self.racine.clone()];
            };
            if let Some(deja) = self.chemins.get(m.id()) {
                break deja.clone();
            }
            a_nommer.push(m);
            ici = m.membrane_id().and_then(|p| self.membranes.get(p).copied());
        };
        for m in a_nommer.into_iter().rev() {
            self.entrer(&mut chemin, m);
            self.chemins.insert(m.id(), chemin.clone());
        }
        chemin
    }

    /// Ajoute au chemin le dossier de cette membrane, s'il y tient encore ([`DOSSIERS_MAX`]).
    fn entrer(&mut self, chemin: &mut Vec<String>, m: &Annotation) {
        let nom = nom_sur(&titre_de_membrane(m));
        let pris: usize = chemin.iter().map(|d| d.len() + 1).sum();
        if pris + nom.len() <= DOSSIERS_MAX {
            let freres = self.pris.entry(chemin.clone()).or_default();
            chemin.push(nom_libre(freres, &nom, ""));
        }
    }
}
