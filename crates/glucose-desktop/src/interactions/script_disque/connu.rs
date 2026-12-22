//! **Le texte d'un script, tel que cet appareil l'a connu en dernier** (SCRIPT-DISQUE-4, fiche 486). Un document changé par un
//! autre Glucose, hors d'un canevas partagé, porte des gestes signés « humain » comme les nôtres : la signature vient du
//! fichier, elle ne prouve rien. Ce qui prouve, c'est une marque de ce poste.
//!
//! * **Posée à l'accord** : l'empreinte du texte de la carte.
//! * **Elle suit la main d'ici, et elle seule** : un geste qui part du texte marqué porte la marque au texte suivant.
//! * **Un geste qui part d'un autre texte la rompt** : ce texte est venu d'ailleurs. Rien ne la répare qu'un nouvel accord : ni
//!   annuler puis refaire, ni la Time Machine ne font passer un texte étranger pour le nôtre.
//!
//! Rien à faire à l'ouverture. Une marque perdue ou à moitié écrite fait demander, jamais l'inverse : elle s'écrit donc sans
//! attendre le disque.

use glucose_core::hash::{hex_of, sha256};
use glucose_core::store::journal::{Ecrit, Main};
use std::path::{Path, PathBuf};

pub(super) fn empreinte(texte: &str) -> String {
    hex_of(&sha256(texte.as_bytes()))
}

fn place(dossier: &Path, document: &str, carte: &str) -> PathBuf {
    let qui = [document, carte].map(empreinte).concat();
    dossier.join(format!("{}.texte", empreinte(&qui)))
}

pub(super) fn marquer(
    dossier: &Path,
    document: &str,
    carte: &str,
    empreinte: &str,
) -> std::io::Result<()> {
    std::fs::create_dir_all(dossier)?;
    std::fs::write(place(dossier, document, carte), empreinte)
}

/// La carte dit-elle encore ce que la main d'ici lui a fait dire ?
pub(super) fn tient(dossier: &Path, document: &str, carte: &str, empreinte: &str) -> bool {
    std::fs::read_to_string(place(dossier, document, carte)).is_ok_and(|m| m == empreinte)
}

/// **La marque suit les gestes de la main d'ici**, ou se rompt.
pub(crate) fn suivre(dossier: &Path, document: &str, ecrits: &[Ecrit]) {
    let d_ici = ecrits.iter().filter(|e| matches!(e.main, Main::Humain));
    for (carte, avant, apres) in d_ici.flat_map(|e| e.transaction.textes_recrits()) {
        let place = place(dossier, document, carte);
        let Ok(marque) = std::fs::read_to_string(&place) else {
            continue;
        };
        let fait = match marque == empreinte(avant) {
            true => std::fs::write(&place, empreinte(apres)),
            false => std::fs::remove_file(&place),
        };
        if let Err(e) = fait {
            crate::dire_erreur!("[Glucose] la marque d'un script ne s'écrit pas : {e}");
        }
    }
}
