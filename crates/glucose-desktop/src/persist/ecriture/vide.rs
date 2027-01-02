//! **Un brouillon où rien n'a jamais été écrit** (fiche 743) : une carte posée, qui dit encore « Nouveau texte », ou refermée sans
//! un mot, l'avait fait naître. Il ne
//! se range pas, il s'en va. **Au moindre doute, il reste.**

use super::Ecriture;
use crate::interactions::tools::NEW_TEXT;
use crate::mots_d_accueil::de_glucose;
use glucose_core::persist::histoire::{lire_geste, Genre};
use glucose_core::store::journal::{Edit, Transaction};
use glucose_core::store::BIENVENUE;
use glucose_core::types::Annotation;
use std::io::{Read, Seek, SeekFrom};

impl Ecriture {
    /// Ses gestes n'ont-ils posé et retiré que des cartes sans un mot ? Se lit dans le fichier, jusqu'au premier qui dit autre chose.
    pub fn rien_n_y_fut_ecrit(&mut self) -> bool {
        let Some(h) = self.histoire() else {
            return false;
        };
        if h.jalons.iter().any(|(_, j)| j.genre == Genre::Nomme) {
            return false;
        }
        let Some(mut lu) = self.a_relire().and_then(|r| r.ouvrir().ok()) else {
            return false;
        };
        h.gestes.iter().all(|g| {
            let mut octets = vec![0; usize::try_from(g.tranche.longueur).unwrap_or(0)];
            let la = lu.seek(SeekFrom::Start(g.tranche.offset)).is_ok();
            la && lu.read_exact(&mut octets).is_ok()
                && lire_geste(&octets).is_ok_and(|g| ne_dit_rien(&g.transaction))
        })
    }
}

fn ne_dit_rien(t: &Transaction) -> bool {
    t.edits.iter().all(|e| match e {
        Edit::Annotation { slot, .. } => {
            (slot.before.iter().chain(&slot.after)).all(|a| est_muette(a))
        }
        _ => false,
    })
}

/// **Personne n'a rien écrit dans cette carte** : le seul juge de ce qu'un brouillon a le droit d'effacer, et il lit ses mots. La carte
/// d'accueil n'est pas de sa main tant qu'elle dit encore un texte de Glucose ; la retirer alors n'est pas un travail.
pub(in crate::persist) fn est_muette(a: &Annotation) -> bool {
    match a {
        Annotation::Text {
            id,
            text,
            mirror_of: None,
            ..
        } => text.trim().is_empty() || text == NEW_TEXT || (id == BIENVENUE && de_glucose(text)),
        _ => false,
    }
}
