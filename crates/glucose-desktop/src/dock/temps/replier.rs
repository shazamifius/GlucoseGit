//! **Les `Ctrl+S` repliés** : chaque enregistrement pose un jalon, et la liste s'allongeait d'autant.
//! Le dernier garde sa ligne, et son « Restaurer » ; ceux d'avant tiennent en une seule, qu'un clic déplie. Un jalon qu'on a
//! nommé garde toujours la sienne.

use super::TempsUi;

/// **Une ligne de la liste des jalons.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rangee {
    /// Ce jalon, par son rang dans [`TempsUi::jalons`].
    Jalon(usize),
    /// Les enregistrements d'avant le dernier, du plus ancien au plus récent. Dépliée, chacun suit sur sa ligne.
    Suite {
        premier: usize,
        dernier: usize,
        ouverte: bool,
    },
}

impl TempsUi {
    /// **Les lignes des jalons**, la plus récente d'abord. Un seul enregistrement avant le dernier reste tel quel : le replier
    /// ne gagnerait rien.
    pub fn rangees_des_jalons(&self) -> Vec<Rangee> {
        let mut rangees = Vec::new();
        let mut debut = 0;
        for suite in self.jalons.chunk_by(|a, b| !a.nomme && !b.nomme) {
            let premier = debut;
            debut += suite.len();
            let avant = premier..debut - 1;
            let ouverte = self.deplies.contains(&suite[0].instant);
            // À l'envers : tout se retourne à la fin.
            if avant.len() < 2 || ouverte {
                rangees.extend(avant.clone().map(Rangee::Jalon));
            }
            if avant.len() >= 2 {
                rangees.push(Rangee::Suite {
                    premier,
                    dernier: avant.end - 1,
                    ouverte,
                });
            }
            rangees.push(Rangee::Jalon(avant.end));
        }
        rangees.reverse();
        rangees
    }

    /// Déplie la suite qui commence à cet instant, ou la replie.
    pub fn deplier(&mut self, instant: i64) {
        if !self.deplies.remove(&instant) {
            self.deplies.insert(instant);
        }
    }
}
