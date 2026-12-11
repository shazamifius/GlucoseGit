//! **Une réponse retenue** (fiche 334 ; sa note `text-pjur-3447`, 11/12) : « un bouton qui est
//! gris à la base, qui devient rouge après le timer visuel de 5 secondes ». Pendant son compte,
//! elle se dessine grise, avec ce qui reste, et une barre qui se remplit ; ni le clic, ni Entrée
//! ne la donnent. Le compte fini, elle se dit en rouge et répond comme les autres.

use super::Reponse;
use std::time::{Duration, Instant};

/// Le compte, avant qu'elle réponde.
pub const DUREE: Duration = Duration::from_secs(5);

/// La réponse retenue, et l'instant où son compte a commencé.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Retenue {
    pub reponse: Reponse,
    pub depuis: Instant,
    /// Une image a été demandée après la fin du compte : elle le dit en rouge, et le réveil
    /// s'arrête là.
    pub rouge_demandee: bool,
}

impl Retenue {
    /// Son compte commence maintenant.
    pub fn des_maintenant(reponse: Reponse) -> Self {
        Self {
            reponse,
            depuis: Instant::now(),
            rouge_demandee: false,
        }
    }

    /// La part écoulée de son compte, de 0 à 1.
    pub fn ecoule(&self, maintenant: Instant) -> f32 {
        let fait = maintenant.saturating_duration_since(self.depuis);
        (fait.as_secs_f32() / DUREE.as_secs_f32()).min(1.0)
    }

    /// Elle, et la part écoulée à cet instant.
    pub fn maintenant(&self) -> (Reponse, f32) {
        (self.reponse, self.ecoule(Instant::now()))
    }
}

/// **La réponse, si elle peut partir** : toute réponse, sauf la retenue avant la fin de son compte.
pub fn libre(retenue: Option<(Reponse, f32)>, reponse: Reponse) -> Option<Reponse> {
    match retenue {
        Some((r, ecoule)) if r == reponse && ecoule < 1.0 => None,
        _ => Some(reponse),
    }
}

/// Les secondes qui restent, arrondies vers le haut : « 5 » au départ, « 1 » à la fin.
pub fn secondes_restantes(ecoule: f32) -> u32 {
    ((1.0 - ecoule) * DUREE.as_secs_f32()).ceil().max(0.0) as u32
}
