//! **L'accord d'un fichier** (SCRIPT-DISQUE-2, fiche 486) : la question ne vient que la première fois. Ensuite, un script
//! s'enregistre d'un geste, tant que son fichier est celui que cette carte y a écrit.
//!
//! * **Une seule empreinte** : le document, la carte, le vrai chemin (tous ses liens suivis) et ce que le fichier contient. Un seul
//!   qui change, et ce n'est plus elle : on redemande, sans avoir à prévoir chaque façon dont il a pu changer.
//! * **Il vit sur ce poste**, un petit fichier par script, jamais dans le document : un canevas partagé n'apporte aucun accord.
//! * **Il dit quelles autres mains avaient écrit la carte, et quand** (SCRIPT-DISQUE-3) : une de plus, ou une qui y est
//!   revenue, et l'on redemande. Chacune par une empreinte : son nom, qu'elle choisit, ne s'écrit pas dans ce fichier.
//! * Il retient aussi **où est l'ancien**, pour « Montrer l'ancien ».

use crate::persist::atomic;
use glucose_core::hash::{hex_of, sha256};
use glucose_core::persist::histoire::Auteur;
use std::path::{Path, PathBuf};

/// **Une main qui n'est pas celle d'ici**, à la dernière fois qu'elle a écrit la carte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct AutreMain {
    empreinte: String,
    nom: String,
}

impl AutreMain {
    pub(super) fn de((auteur, instant): &(Auteur, i64)) -> Self {
        let mut qui = auteur.id.to_le_bytes().to_vec();
        qui.extend(instant.to_le_bytes());
        // Un nom se choisit : ni retour à la ligne, ni longueur, pour qu'il ne parle pas à la place de la question.
        let nom = auteur.en_mots().unwrap_or_default();
        let nom: String = nom.chars().filter(|c| !c.is_control()).take(40).collect();
        let nom = match nom.trim() {
            "" => "quelqu'un d'autre".to_string(),
            nom => format!("« {nom} »"),
        };
        Self {
            empreinte: hex_of(&sha256(&qui)),
            nom,
        }
    }
}

/// **Qui a écrit la carte depuis cet accord**, en mots ; sans accord, tous les autres. Vide : la main d'ici, seule.
pub(super) fn depuis(accord: Option<&Accord>, autres: &[AutreMain]) -> String {
    let connue = |m: &AutreMain| accord.is_some_and(|a| a.autres.contains(&m.empreinte));
    let noms = autres.iter().filter(|m| !connue(m)).map(|m| &*m.nom);
    noms.collect::<Vec<_>>().join(", ")
}

/// **Pourquoi la question revient**, quand la carte a changé par une autre main que celle d'ici.
pub(super) fn pourquoi(depuis: &str, accorde: bool, inconnu: bool) -> String {
    match (depuis, accorde) {
        ("", _) if !inconnu => String::new(),
        ("", _) => "Modifié hors de Glucose, ou sur un autre appareil : relis-le avant.\n\n".into(),
        (_, true) => format!("Changé depuis par {depuis} : relis-le avant.\n\n"),
        (_, false) => format!("Écrit aussi par {depuis} : relis-le avant.\n\n"),
    }
}

/// Ce que ce poste sait de la dernière écriture dans un fichier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Accord {
    empreinte: String,
    /// Le nom de l'ancien, parmi ceux qu'on garde ; vide s'il n'y en a pas eu.
    pub(super) ancien: String,
    /// L'empreinte de chaque autre main qui avait écrit la carte.
    autres: Vec<String>,
}

impl Accord {
    pub(super) fn nouveau(empreinte: String, ancien: String, autres: &[AutreMain]) -> Self {
        let autres = autres.iter().map(|m| m.empreinte.clone()).collect();
        Self {
            empreinte,
            ancien,
            autres,
        }
    }

    /// L'accord donné pour ce fichier, nommé comme la main d'ici l'a nommé : ce nom ne se regarde pas sur le disque.
    pub(super) fn lire(dossier: &Path, fichier: &str) -> Option<Self> {
        let lu = std::fs::read_to_string(place(dossier, fichier)).ok()?;
        let mut lignes = lu.split('\n').map(str::to_string);
        Some(Self {
            empreinte: lignes.next()?,
            // Le nom de l'ancien vient en dernier : un nom de fichier Unix peut porter un retour à la ligne.
            autres: lignes.by_ref().take_while(|l| !l.is_empty()).collect(),
            ancien: lignes.collect::<Vec<_>>().join("\n"),
        })
    }

    pub(super) fn ecrire(&self, dossier: &Path, fichier: &str) -> std::io::Result<()> {
        std::fs::create_dir_all(dossier)?;
        let autres: String = self.autres.iter().map(|m| format!("{m}\n")).collect();
        let dit = format!("{}\n{autres}\n{}", self.empreinte, self.ancien);
        atomic::ecrire_d_un_bloc(&place(dossier, fichier), dit.as_bytes())
    }

    pub(super) fn vaut_pour(&self, empreinte: &str) -> bool {
        self.empreinte == empreinte
    }
}

fn place(dossier: &Path, fichier: &str) -> PathBuf {
    dossier.join(hex_of(&sha256(fichier.as_bytes())))
}

/// **Ce que l'accord couvre** : cette carte de ce document, ce vrai fichier, ce contenu.
pub(super) fn empreinte(document: &str, carte: &str, vrai: &Path, octets: &[u8]) -> String {
    let mut tout = Vec::new();
    for part in [
        document.as_bytes(),
        carte.as_bytes(),
        vrai.as_os_str().as_encoded_bytes(),
        octets,
    ] {
        // Chaque morceau par son empreinte, de longueur fixe : aucun ne déborde sur le suivant.
        tout.extend(sha256(part));
    }
    hex_of(&sha256(&tout))
}
