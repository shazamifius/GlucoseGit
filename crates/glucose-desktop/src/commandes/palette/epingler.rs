//! **La vignette et l'étoile dans la palette des documents** (RECENTS-3) : ce que chaque ligne montre de
//! son document, et ce qui l'épingle — l'étoile, à la souris et au doigt ; `Ctrl+D`, le geste des
//! navigateurs pour garder une page, sur la ligne en évidence.

use super::defiler::page;
use super::ouvrir::trouves_pour;
use super::{But, Etat};
use crate::app::GlucoseApp;
use crate::persist::recents::{epingles, Document, Sorte};
use crate::ui::question::tuiles::{self, Tuile};
use crate::ui::question::{Precision, Reponse, Suite};
use std::path::PathBuf;
use winit::keyboard::Key;

/// Les documents dont la vignette se lit : ceux des rangées montrées, toutes.
pub(super) fn a_montrer(etat: &Etat, documents: &[&Document]) -> Vec<PathBuf> {
    (documents.iter())
        .skip(etat.debut)
        .take(page(etat, etat.debut))
        .filter(|d| d.sorte == Sorte::Recent)
        .map(|d| d.chemin.clone())
        .collect()
}

impl GlucoseApp {
    /// **Les documents de cet état**, les épinglés en tête. Ceux qui l'étaient à l'ouverture y restent
    /// tant qu'elle dure : la fouille recompose la liste à chaque trouvaille, sans la déplacer sous la
    /// main.
    pub(super) fn recomposer(&mut self, etat: &mut Etat) {
        let documents = self.composer_les_documents();
        let gardes = self.disque.recents.epingles(&documents);
        let tete = etat
            .tete
            .get_or_insert_with(|| gardes.iter().map(|e| e.chemin.clone()).collect());
        etat.documents = epingles::en_tete(documents, &gardes, tete);
    }

    /// **La vignette et l'étoile de chaque ligne** ; et le fil des vignettes sait quelles lignes se
    /// montrent. Seuls les documents déjà ouverts ici se relisent : un inconnu trouvé sur ce PC ne
    /// s'ouvre que si on le demande.
    pub(super) fn poser_les_tuiles(&self, etat: &Etat, precisions: &mut [(Reponse, Precision)]) {
        if etat.but != But::Ouvrir {
            return;
        }
        let vignettes = &self.disque.recents.vignettes;
        let documents = trouves_pour(&etat.filtre, &etat.documents, &self.lecteur());
        for (reponse, precision) in precisions {
            let Reponse::Choix(rang) = *reponse else {
                continue;
            };
            precision.tuile = documents.get(rang).map(|d| Tuile {
                image: vignettes.de(&d.chemin).filter(|_| d.sorte == Sorte::Recent),
                epinglee: d.epingle,
            });
        }
        let cote = tuiles::cote(self.ui.scale_factor);
        vignettes.montrer(a_montrer(etat, &documents), self.project_path.clone(), cote);
    }

    /// **Une vignette arrivée se montre** : les lignes se reposent, sans relire aucun dossier.
    pub(super) fn suivre_les_vignettes(&mut self) {
        let vues = self.disque.recents.vignettes.version();
        let etat = match &self.ui.question {
            Some((_, Suite::Palette(e))) if e.but == But::Ouvrir && e.vues != vues => e.clone(),
            _ => return,
        };
        self.poser_la_palette(Etat { vues, ..etat });
    }

    /// **L'étoile de cette ligne** : le document s'épingle, ou se détache. Sa ligne ne bouge pas ; il
    /// passera en tête à la prochaine ouverture de la liste.
    pub(crate) fn epingler_dans_la_palette(&mut self, rang: usize) {
        let mut etat = match &self.ui.question {
            Some((_, Suite::Palette(e))) if e.but == But::Ouvrir => e.clone(),
            _ => return,
        };
        let chemin = trouves_pour(&etat.filtre, &etat.documents, &self.lecteur())
            .get(rang)
            .map(|d| d.chemin.clone());
        let Some(chemin) = chemin else {
            return;
        };
        match self.disque.recents.basculer(&chemin) {
            Ok(epingle) => {
                etat.note = None;
                for document in &mut etat.documents {
                    if document.chemin == chemin {
                        document.epingle = epingle;
                    }
                }
            }
            Err(e) => etat.note = Some(format!("L'étoile n'a pas pu être retenue : {e}")),
        }
        self.poser_la_palette(etat);
    }

    /// **`Ctrl+D` sur la ligne en évidence.** Rend vrai si la touche était pour l'étoile. Tenue, la
    /// touche se répète trente fois par seconde (KEY-2) : elle n'agit qu'une fois, jusqu'à ce qu'on la
    /// lâche ([`Self::lacher_l_epingle`]).
    pub(super) fn epingler_au_clavier(&mut self, touche: &Key) -> bool {
        let m = self.modifiers;
        let accord = m.control_key() && !m.alt_key() && !m.shift_key();
        let est_d = matches!(touche, Key::Character(c) if c.eq_ignore_ascii_case("d"));
        if !accord || !est_d {
            return false;
        }
        let Some((_, Suite::Palette(etat))) = &mut self.ui.question else {
            return false;
        };
        if etat.but != But::Ouvrir {
            return false;
        }
        let rang = etat.choisie;
        let deja_tenue = std::mem::replace(&mut etat.tenue, true);
        if !deja_tenue {
            self.epingler_dans_la_palette(rang);
        }
        true
    }

    /// Une touche se lève : `Ctrl+D` peut resservir.
    pub(crate) fn lacher_l_epingle(&mut self) {
        if let Some((_, Suite::Palette(etat))) = &mut self.ui.question {
            etat.tenue = false;
        }
    }
}

#[cfg(test)]
mod tests;
