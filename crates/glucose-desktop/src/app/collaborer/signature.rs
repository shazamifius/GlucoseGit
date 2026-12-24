//! **Ce qui signe une lettre** : la marque de cette entrée dans la salle, celle de cet appareil, son nom, sa couleur. Toutes se
//! signent ici, curseurs et photos compris : une version d'avant lit les deux marques d'un seul tenant, et verrait deux personnes
//! là où une seule lettre en oublierait une.
//!
//! **La marque de l'appareil** (PARTAGE-4) dit lequel a ouvert un rideau : lui seul y écrit. Elle vit dans le dossier de
//! Glucose, jamais dans un document, dont la copie rendrait maître ailleurs ; et elle est sur le disque avant qu'aucune lettre ne
//! la porte : perdue après, elle laisserait des rideaux ouverts que personne ne peut plus écrire.

use crate::app::GlucoseApp;
use glucose_core::salle::lettre::{Corps, Lettre};
use glucose_core::store::journal::Main;
use std::path::Path;

/// Trente-deux signes : cinq bits chacun, tous aussi probables.
const SIGNES: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
/// Dix signes, cinquante bits : deux appareils qui tireraient la même marque seraient le même maître.
const LONGUEUR: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Qui {
    pub marque: String,
    /// Vide si le disque n'a pas pu la garder : on n'ouvre alors aucun rideau.
    pub appareil: String,
    pub nom: String,
    pub couleur: u8,
}

impl Qui {
    pub fn lettre(&self, main: Main, corps: Corps) -> Lettre {
        Lettre {
            marque: self.marque.clone(),
            appareil: self.appareil.clone(),
            nom: self.nom.clone(),
            couleur: self.couleur,
            main,
            corps,
        }
    }
}

#[cfg(test)]
impl Qui {
    pub fn d_epreuve(marque: &str, nom: &str, couleur: u8) -> Self {
        Self {
            marque: marque.into(),
            appareil: "epreuve00a".into(),
            nom: nom.into(),
            couleur,
        }
    }
}

impl GlucoseApp {
    /// Qui je suis, dans une salle où l'on m'appelle `marque`.
    pub(super) fn qui_je_suis(&self, marque: String) -> Qui {
        let moi = super::identite::Identite::la_sienne(&self.disque.identite);
        Qui {
            marque,
            appareil: self.store.appareil.clone(),
            nom: moi.nom,
            couleur: moi.couleur as u8,
        }
    }
}

/// **La marque de cet appareil** : celle de son fichier, sinon une neuve, gardée puis relue. Vide si le disque la refuse, ou si le
/// fichier est là sans se lire : en tirer une autre abandonnerait les rideaux déjà ouverts.
pub fn de_l_appareil(chemin: &Path) -> String {
    match std::fs::read_to_string(chemin) {
        Ok(t) => valable(&t).unwrap_or_default(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            une_neuve(chemin).unwrap_or_else(|e| {
                crate::dire_erreur!("[Glucose] marque de l'appareil : {e}");
                String::new()
            })
        }
        Err(e) => {
            crate::dire_erreur!("[Glucose] marque de l'appareil : {e}");
            String::new()
        }
    }
}

fn valable(texte: &str) -> Option<String> {
    let m = texte.trim();
    let bonne = m.len() == LONGUEUR && m.bytes().all(|o| SIGNES.contains(&o));
    bonne.then(|| m.to_string())
}

fn une_neuve(chemin: &Path) -> Result<String, String> {
    let h: [u8; LONGUEUR] = crate::plateforme::hasard::octets()?;
    let signe = |o: &u8| char::from(SIGNES[usize::from(*o) % SIGNES.len()]);
    let marque: String = h.iter().map(signe).collect();
    let dossier = chemin.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dossier)
        .and_then(|()| crate::persist::atomic::ecrire_d_un_bloc(chemin, marque.as_bytes()))
        .map_err(|e| e.to_string())?;
    // Deux Glucose lancés ensemble : c'est celle du fichier qui vaut.
    let gardee = std::fs::read_to_string(chemin).map_err(|e| e.to_string())?;
    valable(&gardee).ok_or_else(|| "elle ne se relit pas".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier(nom: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("glucose-appareil-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// **Tirée une fois, relue ensuite** ; un autre dossier en a une autre.
    #[test]
    fn appareil_536_sa_marque_reste_la_meme() {
        let (ici, ailleurs) = (dossier("ici"), dossier("ailleurs"));
        let marque = de_l_appareil(&ici.join("appareil.txt"));
        assert_eq!(valable(&marque), Some(marque.clone()));
        assert_eq!(de_l_appareil(&ici.join("appareil.txt")), marque);
        assert_ne!(de_l_appareil(&ailleurs.join("appareil.txt")), marque);
        let _ = (
            std::fs::remove_dir_all(ici),
            std::fs::remove_dir_all(ailleurs),
        );
    }

    /// **Que le disque n'a pas gardée, elle n'existe pas** ; abîmée, elle ne se remplace pas dans le dos de ses rideaux.
    #[test]
    fn appareil_536_sans_disque_pas_de_marque() {
        let d = dossier("refus");
        std::fs::create_dir_all(&d).unwrap();
        let fichier = d.join("fichier");
        std::fs::write(&fichier, "x").unwrap();
        assert_eq!(de_l_appareil(&fichier.join("appareil.txt")), "");
        for abime in ["", "court", "UNEMARQUE!", "a7~b-cdefg"] {
            std::fs::write(&fichier, abime).unwrap();
            assert_eq!(de_l_appareil(&fichier), "", "{abime}");
            assert_eq!(std::fs::read_to_string(&fichier).unwrap(), abime);
        }
        let _ = std::fs::remove_dir_all(d);
    }
}
