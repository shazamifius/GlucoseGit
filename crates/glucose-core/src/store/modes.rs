//! **Le mode d'une membrane** (fiche 278, Mary) : classique, étirée ou minimisée. On passe d'étirée à
//! minimisée et inversement, **jamais d'un mode spécial vers classique** (`can_switch_mode`, hérité
//! de Glucose Tauri, MEMB-1) ; un `Ctrl+Z` rend tout de même le mode d'avant — défaire n'est pas
//! demander.

use super::journal::{Edit, Slot};
use super::Store;
use crate::error::{CoreError, CoreResult};
use crate::membrane_space::can_switch_mode;
use crate::types::{Annotation, MembraneMode};

impl Store {
    /// **Le mode de cette membrane**, où qu'elle soit ; `None` si ce n'en est pas une.
    pub fn mode_de(&self, membrane: &str) -> Option<MembraneMode> {
        self.project
            .boards
            .iter()
            .find_map(|b| match b.annotation(membrane) {
                Some(Annotation::Membrane { mode, .. }) => Some(*mode),
                _ => None,
            })
    }

    /// **Change le mode de cette membrane**, en un geste annulable. Rien si c'est déjà le sien ;
    /// refusé vers classique depuis un mode spécial.
    pub fn changer_le_mode(&mut self, membrane: &str, vers: MembraneMode) -> CoreResult<()> {
        let de = self
            .mode_de(membrane)
            .ok_or_else(|| CoreError::AnnotationNotFound(membrane.to_string()))?;
        if de == vers {
            return Ok(());
        }
        if !can_switch_mode(de, vers) {
            return Err(CoreError::InvalidOperation(format!(
                "la membrane {membrane} ne redevient pas classique"
            )));
        }
        let (porteur, i) = (self.project.boards.iter())
            .find_map(|b| {
                Some((
                    b.id.clone(),
                    b.annotations.iter().position(|a| a.id() == membrane)?,
                ))
            })
            .ok_or_else(|| CoreError::AnnotationNotFound(membrane.to_string()))?;
        let Some(b) = self.project.boards.iter_mut().find(|b| b.id == porteur) else {
            return Err(CoreError::BoardNotFound(porteur));
        };
        let avant = b.annotations[i].clone();
        if let Annotation::Membrane { mode, .. } = &mut b.annotations[i] {
            *mode = vers;
        }
        let apres = b.annotations[i].clone();
        self.record_as_one_gesture(vec![Edit::Annotation {
            board: porteur,
            slot: Slot::changed(i, avant, apres),
        }]);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
