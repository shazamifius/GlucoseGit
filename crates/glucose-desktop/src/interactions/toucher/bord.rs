//! **Un doigt parti du bord attend de savoir à qui il est** (🐞 249).
//!
//! Le geste retour d'Android part du bord de l'écran, mais l'application reçoit d'abord l'appui : il
//! n'est annulé qu'une fois le geste reconnu. Glucose agissait dès l'appui — outil en main, revenir
//! posait un post-it sous le doigt ; en écrivant, cela lâchait aussi ce qui était choisi.
//!
//! Dans la bande que le système se réserve (il en dit la largeur ; zéro quand le retour est un bouton),
//! l'appui est donc retenu : annulé, il n'a jamais eu lieu ; levé, c'était un toucher.
//!
//! **La loi est la sienne, pas la nôtre** (`EdgeBackGestureHandler`, Android 13 comme 16) : un doigt qui
//! part de côté est à lui, un doigt qui monte ou descend est à nous. Glucose reprenait le
//! doigt dès qu'il sortait de la bande : une course avec l'annulation, qu'Android 13 perdait une fois
//! sur deux.

use crate::app::GlucoseApp;
use std::time::{Duration, Instant};
use winit::event::TouchPhase;

/// **Combien de temps un doigt parti de côté attend son annulation.** Android l'envoie avec le
/// mouvement qui la décide ; il n'en envoie aucune à un doigt resté immobile 250 ms avant de partir
/// (`MAX_LONG_PRESS_TIMEOUT`). Passé ce même délai, le doigt est donc à Glucose. Compté depuis l'appui,
/// il prenait une image lente pour un doigt immobile.
const ANNULATION: Duration = Duration::from_millis(250);

/// Le doigt retenu, et où il s'est posé.
#[derive(Debug, Clone, Copy)]
pub(super) struct Retenu {
    id: u64,
    depart: (f64, f64),
    /// Depuis quand il part de côté : le système le prend, son annulation arrive.
    de_cote: Option<Instant>,
}

impl GlucoseApp {
    /// Rend `true` si ce doigt attend encore, ou n'a jamais été à Glucose.
    pub(super) fn retenir_au_bord(&mut self, id: u64, phase: TouchPhase, ici: (f64, f64)) -> bool {
        let Some(r) = self.toucher.au_bord else {
            let seul = self.toucher.doigts.nombre() == 0;
            let retenu = phase == TouchPhase::Started && seul && self.au_bord(ici);
            self.toucher.au_bord = retenu.then_some(Retenu {
                id,
                depart: ici,
                de_cote: None,
            });
            return retenu;
        };
        if r.id == id {
            let (dx, dy) = ((ici.0 - r.depart.0).abs(), (ici.1 - r.depart.1).abs());
            match phase {
                TouchPhase::Cancelled => {
                    self.toucher.au_bord = None;
                    return true;
                }
                // Un geste très vif se lève avant qu'Android ne l'annule : il l'a pris quand même.
                TouchPhase::Ended if r.de_cote.is_some_and(|t| t.elapsed() <= ANNULATION) => {
                    self.toucher.au_bord = None;
                    return true;
                }
                TouchPhase::Moved => match r.de_cote {
                    Some(depuis) if depuis.elapsed() <= ANNULATION => return true,
                    None if dx.max(dy) <= self.tremblement() => return true,
                    None if dx > dy => {
                        let de_cote = Some(Instant::now());
                        self.toucher.au_bord = Some(Retenu { de_cote, ..r });
                        return true;
                    }
                    _ => {}
                },
                _ => {}
            }
        } else if r.de_cote.is_some() {
            // Le premier n'est plus à Glucose : celui-ci est seul.
            return false;
        }
        // À Glucose, ou un autre doigt se pose : ce qui était retenu a lieu, d'où il est parti.
        self.toucher.au_bord = None;
        self.poser_un_doigt(r.id, r.depart);
        if r.id == id && r.de_cote.is_some() {
            self.bouger_un_doigt(id, ici);
        }
        false
    }

    /// Ce point tombe-t-il dans la bande du système ?
    fn au_bord(&self, (x, _): (f64, f64)) -> bool {
        let (gauche, droite) = self.ui.marges.gestes;
        let largeur = f64::from(self.taille_de_la_fenetre().0);
        x < f64::from(gauche) || x >= largeur - f64::from(droite)
    }
}

#[cfg(test)]
mod tests;
