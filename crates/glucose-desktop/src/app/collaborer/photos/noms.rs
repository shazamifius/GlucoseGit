//! **Le nom d'une photo, d'un participant à l'autre** (fiche 329). Sa clé ne le dit plus. Il part dans une lettre à part, et
//! seulement de qui envoie ses photos entières : on peut changer d'avis pour les suivantes, et rien ne se grave dans les
//! gestes de l'autre.
//!
//! Ce qui arrive vient d'un autre : un nom ne renomme jamais une photo déjà nommée ici, ne parle que d'une photo de ce
//! document, et n'est qu'un nom de fichier, jamais un chemin.

use crate::app::GlucoseApp;
use crate::persist::objets::{Objets, Source};
use glucose_core::salle::lettre::Corps;
use glucose_core::types::BoardImage;

/// Le plus long nom qu'un système de fichiers accepte, en octets.
const NOM_AU_PLUS: usize = 255;

/// La lettre qui dit le nom de cette photo ; aucune si elle ne part pas, ou si ce document ne lui connaît pas de nom.
pub(super) fn a_dire(objets: &Objets, cle: String) -> Option<Corps> {
    if matches!(objets.source(&cle), None | Some(Source::Dehors(_))) {
        return None;
    }
    let nom = objets.noms().retenu(&cle)?.to_string();
    Some(Corps::NomDePhoto { cle, nom })
}

/// Un nom de fichier, et rien d'autre : ni dossier, ni caractère invisible.
fn est_un_nom(nom: &str) -> bool {
    !nom.trim().is_empty()
        && nom.len() <= NOM_AU_PLUS
        && !nom.contains(['/', '\\'])
        && !nom.chars().any(char::is_control)
}

impl GlucoseApp {
    /// **Le nom d'une photo est là** : retenu, écrit dans ce document à côté d'elle.
    pub(super) fn recevoir_un_nom(&mut self, cle: &str, nom: &str) {
        let objets = &self.disque.objets;
        let deja = objets.noms().retenu(cle).is_some();
        if deja || !cle.starts_with(BoardImage::PREFIXE_D_UN_FICHIER) || !est_un_nom(nom) {
            return;
        }
        let projet = &self.store.project;
        let ici = (projet.toutes_les_images()).any(|i| i.cles_qui_voyagent().any(|c| c == cle));
        if !ici {
            return;
        }
        objets.nommer(cle, nom);
        self.sceller_ce_qui_attend();
        self.dock_manager.arbre.a_relire();
        self.tout_repeindre();
    }
}
