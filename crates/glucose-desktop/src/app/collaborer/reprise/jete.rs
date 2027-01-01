//! **La salle d'un document jeté l'attend à côté** (fiche 732) : un autre document qui prend son nom n'y entre pas (🐞 270), et lui y
//! revient si on le reprend.

use super::{lire, mettre_de_cote, retenir, DE_COTE};
use crate::app::GlucoseApp;
use std::path::Path;

fn de_cote(document: &Path) -> String {
    format!("{}{DE_COTE}", document.display())
}

impl GlucoseApp {
    /// Rend s'il était dans un partage, et n'en était pas sorti.
    pub(crate) fn sa_salle_attend_a_cote(&mut self, document: &Path) -> bool {
        let nom = document.display().to_string();
        let Some(s) = lire(&self.disque.canevas, &nom) else {
            return false;
        };
        if let Err(e) = mettre_de_cote(&self.disque.canevas, &nom, &s) {
            crate::dire_erreur!(
                "[Glucose] document jeté : son partage n'est pas mis de côté ({e})"
            );
        }
        s.dedans
    }

    /// Repris sous un autre nom, il garde sa salle.
    pub(crate) fn sa_salle_mise_de_cote_suit(&mut self, avant: &Path, apres: &Path) {
        let canevas = &self.disque.canevas;
        let Some(s) = lire(canevas, &de_cote(avant)) else {
            return;
        };
        let fait = retenir(canevas, &de_cote(apres), Some(&s))
            .and_then(|()| retenir(canevas, &de_cote(avant), None));
        if let Err(e) = fait {
            crate::dire_erreur!("[Glucose] document repris : son partage ne l'a pas suivi ({e})");
        }
    }

    /// Effacé pour de bon : son code n'ouvre plus rien d'ici.
    pub(crate) fn oublier_la_salle_de_cote(&mut self, document: &Path) {
        if lire(&self.disque.canevas, &de_cote(document)).is_none() {
            return;
        }
        if let Err(e) = retenir(&self.disque.canevas, &de_cote(document), None) {
            crate::dire_erreur!("[Glucose] document effacé : son code n'est pas oublié ({e})");
        }
    }
}
