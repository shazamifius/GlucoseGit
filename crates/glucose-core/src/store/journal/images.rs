//! **Les images qu'un geste pose ou change** : ce que le fichier doit garder d'elles.

use super::{Edit, Transaction};

/// Une image qu'un geste écrit : son tableau, ce qu'elle y était avant, ce qu'elle devient.
pub type ImageChangee<'a> = (
    &'a str,
    Option<&'a crate::types::BoardImage>,
    &'a crate::types::BoardImage,
);

impl Transaction {
    /// Les images que ce geste **pose** dans le document — celles dont il écrit l'« après » :
    /// une image ajoutée ou changée, et les images d'un tableau rétabli. C'est ce qu'il faut
    /// savoir pour mettre leurs octets dans le fichier (HISTOIRE-1).
    pub fn images_posees(&self) -> Vec<&crate::types::BoardImage> {
        self.images_posees_et_ou()
            .into_iter()
            .map(|(_, i)| i)
            .collect()
    }

    /// Les mêmes, chacune avec le tableau où elle se pose : une photo d'un miroir du disque ne se
    /// scelle pas (DISQUE-1, [`crate::miroir_disque::tableaux_du_disque`]).
    pub fn images_posees_et_ou(&self) -> Vec<(&str, &crate::types::BoardImage)> {
        (self.images_changees().into_iter())
            .map(|(board, _, img)| (board, img))
            .collect()
    }

    /// Les mêmes encore, chacune avec ce qu'elle était sur ce tableau avant le geste — rien, si le
    /// geste l'y pose : une image qui arrive ne se confond pas avec une image qu'on déplace.
    pub fn images_changees(&self) -> Vec<ImageChangee<'_>> {
        images_changees(&self.edits)
    }
}

/// Les images que ces éditions posent ou changent ([`Transaction::images_changees`]).
pub(crate) fn images_changees(edits: &[Edit]) -> Vec<ImageChangee<'_>> {
    let mut out = Vec::new();
    for e in edits {
        match e {
            Edit::Image { board, slot } => {
                let avant = slot.before.as_deref();
                out.extend(slot.after.as_deref().map(|i| (board.as_str(), avant, i)));
            }
            Edit::Board { slot } => {
                let avant: std::collections::HashMap<&str, _> = (slot.before.iter())
                    .flat_map(|b| b.images.iter().map(|i| (i.id.as_str(), i)))
                    .collect();
                if let Some(b) = slot.after.as_deref() {
                    out.extend(
                        (b.images.iter())
                            .map(|i| (b.id.as_str(), avant.get(i.id.as_str()).copied(), i)),
                    );
                }
            }
            _ => {}
        }
    }
    out
}
