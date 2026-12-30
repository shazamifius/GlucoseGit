//! **Un document déplacé pendant qu'on y écrit** (🐞 455) : Glucose le suit, et son titre change avec lui.
//!
//! **Seulement là où quelqu'un le retrouverait.** Une corbeille se vide ; un dossier caché, un autre genre de fichier, c'est un
//! programme qui l'a mis de côté (`.stversions`, `carnet.glucose~`) : y continuer en silence perdrait la suite. Là, et partout
//! où le nouveau chemin ne se lit pas, le document ne bouge pas de nom, et le message le dit.

use crate::app::GlucoseApp;
use std::ffi::OsStr;
use std::path::{Component, Path};

/// Un document parti de `avant` se suit-il à `apres` ?
pub(super) fn se_suit(avant: &Path, apres: &Path) -> bool {
    let cache = |n: &OsStr| n.as_encoded_bytes().starts_with(b".");
    let connu = |n: &OsStr| avant.components().any(|c| c == Component::Normal(n));
    let a_l_ecart = apres.iter().any(|n| {
        // La corbeille de Linux est dans un dossier caché ; d'un document qui y vivait déjà, son nom reste.
        n.eq_ignore_ascii_case("trash") || (cache(n) && !connu(n))
    });
    !a_l_ecart && avant.extension() == apres.extension()
}

impl GlucoseApp {
    /// **Le fichier a changé de place, l'écriture l'a suivi** : tout ce qui se retient sous son nom suit aussi.
    pub(crate) fn suivre_sa_place(&mut self) {
        let Some((avant, apres)) = (self.disque.ecriture.as_mut()).and_then(|e| e.a_suivi()) else {
            return;
        };
        let entier = std::path::absolute(&avant).unwrap_or_else(|_| avant.clone());
        self.ce_qui_est_pose_suit(&entier.to_string_lossy(), &apres.to_string_lossy());
        self.disque.recents.suivre(&avant, &apres);
        self.la_salle_suit(Some(&avant.display().to_string()), &apres);
        self.oublier_la_salle(&avant);
        self.retenir_le_document(&apres);
        self.project_path = Some(apres);
        self.sync_window_title();
        self.sonder();
    }

    /// Avant d'enregistrer ou de fermer : son nom ne mène plus à rien, on regarde d'abord où il est.
    pub(crate) fn retrouver_sa_place(&mut self) {
        if self.project_path.as_ref().is_none_or(|p| p.exists()) {
            return;
        }
        self.consigner();
        if let Some(e) = &self.disque.ecriture {
            // Refusé, ce sera dit par qui enregistre ou ferme.
            let _ = e.synchroniser();
        }
        self.suivre_sa_place();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bug_455_ce_qui_se_suit_et_ce_qui_ne_se_suit_pas() {
        let suit = |a: &str, b: &str| se_suit(Path::new(a), Path::new(b));
        let ici = "/h/moi/Notes/carnet.glucose";
        for la in ["/h/moi/Rangé/carnet.glucose", "/h/moi/Notes/autre.glucose"] {
            assert!(suit(ici, la), "{la}");
        }
        for la in [
            "/h/moi/.local/share/Trash/files/carnet.glucose",
            "/cle/.Trash-1000/files/carnet.glucose",
            "/cle/.Trash/1000/files/carnet.glucose",
            "/sdcard/.trashed-1799-carnet.glucose",
            "/h/moi/Notes/.stversions/carnet.glucose",
            "/h/moi/Notes/carnet.glucose~",
        ] {
            assert!(!suit(ici, la), "{la}");
        }
        let cache = "/h/moi/.local/share/notes/carnet.glucose";
        assert!(suit(cache, "/h/moi/.local/share/carnet.glucose"));
        assert!(!suit(
            cache,
            "/h/moi/.local/share/Trash/files/carnet.glucose"
        ));
    }
}
