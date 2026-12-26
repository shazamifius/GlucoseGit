//! **D'où vient la hauteur d'un texte** (🐞 373) : de ce qu'on y a écrit, ou d'une main.
//!
//! Une hauteur que la frappe a donnée suit le texte dans les deux sens, même une autre fois ; une hauteur tirée à la
//! main reste un plancher. Le document ne dit que la hauteur : c'est le geste qui dit d'où elle vient. Une saisie
//! change la hauteur et le texte ensemble, une poignée la hauteur seule.
//!
//! Ce qu'aucun geste n'explique (un texte né déjà long, une copie) garde sa hauteur.

use super::super::journal::UNDO_DEPTH;
use super::super::Store;
use super::lire::Touches;
use super::Tableau;
use crate::monde::pareils;

/// **Un texte a changé de hauteur**, et jusqu'où raccourcir pourrait le ramener ensuite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Hauteur {
    avant: f64,
    apres: f64,
    plancher: f64,
    /// En écrivant, et non à la poignée.
    en_ecrivant: bool,
    pub(super) moment: u64,
}

impl Tableau {
    /// Les textes dont ce geste a changé la hauteur. `saisie` : c'est un pas de ce qu'on tape, dont le texte viendra à
    /// la fin.
    pub(super) fn suivre_les_hauteurs(&mut self, touches: &Touches, saisie: bool, moment: u64) {
        for (id, t) in touches.iter().filter(|(_, t)| t.est_un_texte) {
            let Some((a, b)) = t.boites().filter(|(a, b)| !pareils(a.height, b.height)) else {
                continue;
            };
            let en_ecrivant = saisie || t.recrit;
            self.changer_de_hauteur(id, (a.height, b.height), en_ecrivant, moment);
        }
    }

    fn changer_de_hauteur(
        &mut self,
        id: &str,
        (avant, apres): (f64, f64),
        en_ecrivant: bool,
        moment: u64,
    ) {
        let plancher = match en_ecrivant {
            true => self.plancher(id, avant).unwrap_or(avant).min(apres),
            false => apres,
        };
        let siennes = self.hauteurs.entry(id.to_string()).or_default();
        // Revenir exactement d'où il venait, c'est défaire : ce qu'on savait avant vaut de nouveau.
        let defait = |d: &Hauteur| pareils(d.avant, apres) && pareils(d.apres, avant);
        if siennes.last().is_some_and(defait) {
            siennes.pop();
            return;
        }
        // Une plus vieille qui menait à la même hauteur ne sert plus qu'à `Ctrl+Z`.
        siennes.retain(|h| h.moment + UNDO_DEPTH as u64 >= moment || !pareils(h.apres, apres));
        siennes.push(Hauteur {
            avant,
            apres,
            plancher,
            en_ecrivant,
            moment,
        });
    }

    /// Le plancher de ce texte à cette hauteur, si un geste l'y a mis.
    fn plancher(&self, id: &str, hauteur: f64) -> Option<f64> {
        let siennes = self.hauteurs.get(id)?;
        let la = |h: &&Hauteur| pareils(h.apres, hauteur);
        siennes.iter().rev().find(la).map(|h| h.plancher)
    }

    /// Les hauteurs du jour, rejouées sur celles d'avant l'ouverture : leur plancher s'y trouve peut-être.
    pub(super) fn prolonger_les_hauteurs(&mut self, id: &str, du_jour: Vec<Hauteur>, decale: u64) {
        for h in du_jour {
            self.changer_de_hauteur(id, (h.avant, h.apres), h.en_ecrivant, h.moment + decale);
        }
    }
}

impl Store {
    /// **La hauteur sous laquelle raccourcir ce texte ne descend pas** : celle que la main lui a donnée. `None` si rien ne
    /// dit d'où vient celle d'aujourd'hui.
    pub fn plancher_du_texte(&self, board_id: &str, id: &str) -> Option<f64> {
        let ici = self.project.annotation(board_id, id)?.rect()?.height;
        self.poussees.tableaux.get(board_id)?.plancher(id, ici)
    }
}
