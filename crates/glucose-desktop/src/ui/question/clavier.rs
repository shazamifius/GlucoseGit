//! **Répondre au clavier** (POPUP-1) : Échap, les flèches, Entrée.

use super::{retenue, Question, Reponse};

/// **La réponse qu'Échap donne** : « Annuler », s'il est parmi les choix (POPUP-1). Sans lui, la
/// question se retire sans réponse.
pub fn echappatoire(q: &Question) -> Option<Reponse> {
    q.choix
        .iter()
        .map(|(_, r)| *r)
        .find(|r| *r == Reponse::Annuler)
}

/// **La réponse en évidence avance de `pas`**, et revient au début après la dernière.
pub fn deplacer_le_focus(q: &mut Question, pas: isize) {
    // D'abord encadrer la première qu'on voit.
    if std::mem::take(&mut q.defilee) {
        return;
    }
    let n = q.choix.len() as isize;
    if std::mem::take(&mut q.venue_seule) {
        // La première qu'on choisit : le début, ou la fin en reculant.
        q.focus = if pas < 0 {
            0
        } else {
            q.choix.len().saturating_sub(1)
        };
    }
    if n > 0 {
        q.focus = (q.focus as isize + pas).rem_euclid(n) as usize;
    }
}

/// La réponse en évidence, si la question en a : une question venue seule n'en a pas (🐞 433).
pub fn reponse_en_evidence(q: &Question) -> Option<Reponse> {
    let choisie = (q.choix.get(q.focus)).filter(|_| !q.venue_seule && !q.defilee);
    choisie.map(|(_, r)| *r)
}

/// **La réponse en évidence est-elle retenue**, son compte pas fini (fiche 334), ou éteinte (fiche 560) ?
/// Entrée n'y fait rien : ni elle ne répond, ni la question ne se retire.
pub fn evidence_retenue(q: &Question) -> bool {
    let retenue = q.retenue.as_ref().map(retenue::Retenue::maintenant);
    reponse_en_evidence(q)
        .is_some_and(|r| q.eteintes.contains(&r) || retenue::libre(retenue, r).is_none())
}
