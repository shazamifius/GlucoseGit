//! **Tout effacer, même hors ligne**.
//!
//! Répondre « non » après « oui » efface du serveur ce qui est parti, et tire un nouvel
//! identifiant. Avant, la demande partait une fois : hors ligne, elle échouait, l'ancien
//! identifiant était oublié, et ce qui était parti restait sur le serveur pour toujours — alors
//! que `TELEMETRIE.md` promet que tout est effacé.
//!
//! L'identifiant à effacer se retient donc **avant** d'être remplacé, dans un fichier à côté de
//! l'accord, et la demande se refait à chaque lancement et à chaque retour du réseau, jusqu'à ce que le serveur y réponde.
//!
//! **Seul « effacé » (`200`) règle la demande** (🐞 521) : le serveur le répond aussi quand il n'avait rien. Un refus, quel
//! qu'il soit, valait « réglé » : « trop de demandes » (`429`) abandonnait l'effacement sans un mot. Tout le reste la laisse
//! pour la fois suivante, et Glucose le dit à l'écran.

use crate::plateforme::{politique::Sortie, Verbe};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Les identifiants dont ce qui est parti reste à effacer, un par ligne.
pub const A_EFFACER: &str = "telemetrie-a-effacer.txt";

/// Lire puis récrire le fichier ne se fait qu'un à la fois : le fil qui efface et la réponse
/// de l'utilisateur ne s'y croisent pas. Jamais tenu pendant une requête.
static FICHIER: Mutex<()> = Mutex::new(());

/// **Retient un identifiant à effacer**, avant qu'un autre ne le remplace : s'il ne peut pas
/// s'écrire, l'erreur remonte et rien ne change — l'effacement ne se perd pas en silence.
pub fn retenir(dossier: &Path, installation: &str) -> std::io::Result<()> {
    use std::io::Write;
    let _seul = FICHIER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    std::fs::create_dir_all(dossier)?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dossier.join(A_EFFACER))?;
    writeln!(f, "{installation}")
}

/// Ce qui reste à effacer.
pub fn en_attente(dossier: &Path) -> Vec<String> {
    let _seul = FICHIER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    lire(dossier)
}

fn lire(dossier: &Path) -> Vec<String> {
    std::fs::read_to_string(dossier.join(A_EFFACER))
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| super::accord::est_un_identifiant(l))
        .map(str::to_string)
        .collect()
}

/// **L'effacement que la main vient de demander n'a pas pu se faire** : le fil l'écrit, la boucle le dit une fois.
#[derive(Debug, Clone, Default)]
pub struct Manque(Arc<AtomicBool>);

impl Manque {
    pub fn noter(&self) {
        self.0.store(true, Ordering::Release);
    }

    pub fn prendre(&self) -> bool {
        self.0.swap(false, Ordering::AcqRel)
    }
}

/// **Efface, sur un fil à part, ce qui attend de l'être** — rien s'il n'y a rien. `manque` s'appelle s'il en reste.
pub fn effacer_en_fond(
    adresse: String,
    dossier: std::path::PathBuf,
    manque: impl FnOnce() + Send + 'static,
) {
    if en_attente(&dossier).is_empty() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("telemetrie".into())
        .spawn(move || {
            effacer_ce_qui_attend(&adresse, &dossier);
            if !en_attente(&dossier).is_empty() {
                manque();
            }
        });
}

/// **Demande au serveur d'effacer chaque identifiant en attente**, et oublie ceux qu'il dit
/// effacés. Le fichier se relit avant d'être récrit : un identifiant retenu pendant les
/// requêtes y reste.
pub fn effacer_ce_qui_attend(adresse: &str, dossier: &Path) {
    let regles: Vec<String> = en_attente(dossier)
        .into_iter()
        .filter(|id| demander(adresse, id))
        .collect();
    if regles.is_empty() {
        return;
    }
    let _seul = FICHIER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let restent: String = lire(dossier)
        .into_iter()
        .filter(|id| !regles.contains(id))
        .map(|id| format!("{id}\n"))
        .collect();
    let chemin = dossier.join(A_EFFACER);
    let _ = if restent.is_empty() {
        std::fs::remove_file(chemin)
    } else {
        std::fs::write(chemin, restent)
    };
}

/// Une demande d'effacement : rend `true` si le serveur dit que c'est effacé.
fn demander(adresse: &str, installation: &str) -> bool {
    // Une session en train de partir arrive d'abord : effacée avant elle, elle resterait.
    let _seule = super::envoi::une_a_la_fois();
    let url = format!("{adresse}/v1/installations/{installation}");
    match crate::plateforme::envoyer(Sortie::Journal, &url, Verbe::Effacer, &[]) {
        Ok(200..=299) => {
            crate::dire!("[Glucose] journal technique : ce qui est parti est efface");
            true
        }
        autre => {
            crate::dire!("[Glucose] journal technique : effacement a redemander ({autre:?})");
            false
        }
    }
}

#[cfg(test)]
mod tests;
