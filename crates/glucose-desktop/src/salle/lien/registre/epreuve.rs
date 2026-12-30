//! Un registre d'épreuve : sans fil ni disque, à jour d'une salle qui n'existe pas.

use super::{Fraicheur, Partage, Tenu};
use glucose_core::salle::code::Code;
use std::sync::{Arc, Mutex};

/// À jour, par sa première connexion.
pub(crate) fn a_jour(code: &Code) -> Partage {
    let mut tenu = Tenu::ouvrir(code, None).expect("il l'administre");
    (tenu.fraicheur, tenu.connexion) = (Fraicheur::AJour, 1);
    Arc::new(Mutex::new(tenu))
}

impl Tenu {
    /// La connexion tombe.
    pub(crate) fn se_coupe(&mut self) {
        self.fraicheur = Fraicheur::Attend;
    }

    /// Ces octets sont une entrée, telle qu'un autre administrateur l'aurait écrite.
    pub(crate) fn recoit(&mut self, octets: Vec<u8>) {
        self.ecrire_ici(octets).expect("sans disque");
    }

    /// Une entrée est venue, qui ne s'ouvre pas.
    pub(crate) fn s_abime(&mut self) {
        self.abimee = true;
    }
}
