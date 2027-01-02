//! **Ce que la palette encadre** (🐞 657) : Entrée le lance. Ce qui retire ou jette ne s'y trouve jamais par hasard.

use super::{simple, trouvees_pour, But, Etat};
use crate::app::GlucoseApp;

impl GlucoseApp {
    /// **La commande en évidence**, par son rang parmi toutes : celle que l'état désigne, sauf si elle retire quelque chose sans qu'on
    /// l'ait nommée ni choisie aux flèches ; alors la première de celles qu'on voit qui ne retire rien. Aucune : rien n'est encadré.
    pub(super) fn a_conseiller(&self, etat: &Etat) -> Option<usize> {
        if etat.but != But::Lancer || etat.a_la_main {
            return Some(etat.choisie);
        }
        let trouvees = trouvees_pour(&etat.filtre, etat.but, &|c| self.s_applique(c));
        let filtre = simple(etat.filtre.trim());
        let sure = |i: &usize| {
            (trouvees.get(*i)).is_some_and(|c| {
                !c.retire() || (!filtre.is_empty() && simple(&c.nom()).starts_with(&filtre))
            })
        };
        let vues = etat.debut..etat.debut + super::defiler::page(etat, etat.debut);
        Some(etat.choisie)
            .filter(sure)
            .or_else(|| vues.into_iter().find(sure))
    }
}

#[cfg(test)]
mod tests;
