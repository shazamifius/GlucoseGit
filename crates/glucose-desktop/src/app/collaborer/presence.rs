//! **Qui est là** : un signe de vie venu en direct, et lui seul. Ce que la salle rejoue au rattrapage
//! porte la marque de séances finies, la sienne comprise : ses auteurs ne sont pas là (🐞 46).

use super::{identite, CanevasPartage, Pair, BATTEMENT, CURSEUR, SILENCE};
use crate::app::GlucoseApp;
use glucose_core::salle::lettre::Lettre;
use glucose_core::store::journal::reste_ici::{reste, tableaux_d_ici};
use std::time::Instant;

/// **Les curseurs qui se montrent** : ceux des autres qui regardent ce tableau-ci, de leur couleur.
pub(super) fn curseurs_sur(pairs: &[&Pair], tableau: &str) -> Vec<crate::params::CurseurDuPair> {
    pairs
        .iter()
        .filter_map(|p| {
            let (t, x, y) = p.curseur.as_ref()?;
            (t == tableau).then(|| crate::params::CurseurDuPair {
                monde: (*x, *y),
                couleur: identite::COULEURS[usize::from(p.couleur) % identite::COULEURS.len()],
                nom: p.nom.clone(),
            })
        })
        .collect()
}

/// **Ce que l'écran montre des autres** : qui est là, et leurs curseurs sur ce tableau-ci.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Montres {
    noms: Vec<(String, u8)>,
    curseurs: Vec<crate::params::CurseurDuPair>,
}

impl CanevasPartage {
    /// Les autres qu'on a vus récemment, par leur nom.
    pub fn presents(&self) -> Vec<&Pair> {
        self.pairs
            .values()
            .filter(|p| p.vu.elapsed() < SILENCE)
            .collect()
    }

    /// La marque de chacun d'eux.
    pub(super) fn presents_par_marque(&self) -> impl Iterator<Item = &str> {
        let la = self.pairs.iter().filter(|(_, p)| p.vu.elapsed() < SILENCE);
        la.map(|(marque, _)| marque.as_str())
    }
}

impl GlucoseApp {
    /// **Les curseurs des autres**, sur le tableau qu'on regarde, de ceux qu'on a vus récemment.
    pub(crate) fn curseurs_des_pairs(&self) -> Vec<crate::params::CurseurDuPair> {
        self.lancement
            .agents
            .partage
            .as_ref()
            .map(|cp| curseurs_sur(&cp.presents(), &self.store.project.active_board_id))
            .unwrap_or_default()
    }

    /// **Une image, seulement si ce qu'on voit des autres a changé** (🐞 572) : un curseur immobile repart toutes les dix secondes,
    /// et chacun redessinait tout l'écran ; celui d'un autre tableau aussi. Attend le premier qui se taira : son curseur s'en va à
    /// cet instant, au lieu de rester jusqu'à l'image suivante.
    pub(in crate::app) fn attente_des_autres(&mut self) -> Option<u64> {
        let cp = self.lancement.agents.partage.as_mut()?;
        let la = cp.presents();
        let montres = Montres {
            noms: la.iter().map(|p| (p.nom.clone(), p.couleur)).collect(),
            curseurs: curseurs_sur(&la, &self.store.project.active_board_id),
        };
        let reste = la.iter().map(|p| SILENCE.saturating_sub(p.vu.elapsed()));
        let reste = reste.min().map(|d| d.as_millis() as u64 + 1);
        if cp.montres != montres {
            cp.montres = montres;
            self.sonder();
        }
        reste
    }

    pub(super) fn un_pair(&mut self, lettre: &Lettre) {
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        if lettre.marque == cp.qui.marque {
            return;
        }
        let pair = cp.pairs.entry(lettre.marque.clone()).or_insert(Pair {
            nom: lettre.nom.clone(),
            couleur: lettre.couleur,
            curseur: None,
            regard: None,
            vu: Instant::now(),
            lecture: Default::default(),
        });
        pair.lecture.lecteur = pair.lecture.lecteur.apprendre(&lettre.corps);
        pair.lecture.dit_son_appareil = !lettre.appareil.is_empty();
        pair.nom.clone_from(&lettre.nom);
        pair.couleur = lettre.couleur;
        pair.vu = Instant::now();
    }

    /// **Ce tableau est derrière un rideau personnel** : personne d'autre ne l'a, et rien n'en dit le nom (🐞 277).
    pub(super) fn derriere_un_rideau_personnel(&self, tableau: &str) -> bool {
        reste(tableau, &tableaux_d_ici(&self.store.project, None))
    }

    /// Sa souris dans le monde, si elle a bougé depuis le dernier curseur parti et qu'il est temps ;
    /// immobile, le même curseur repart toutes les `BATTEMENT` : être relié, c'est être là (🐞 47).
    /// Derrière un rideau personnel, elle est là, et nulle part : aucun tableau, toujours le même point.
    pub(super) fn curseur_a_partir(&self) -> Option<(String, f64, f64)> {
        let cp = self.lancement.agents.partage.as_ref()?;
        if cp.entree.attend() {
            return None;
        }
        let parti = cp.curseur_parti.as_ref();
        if parti.is_some_and(|(quand, ..)| quand.elapsed() < CURSEUR) {
            return None;
        }
        let dernier = || parti.map(|(_, t, x, y)| (t.clone(), *x, *y));
        let la = if self.curseur.vu {
            let souris = (self.mouse_pos.0, self.mouse_pos.1);
            let (x, y) = self.store.viewport().vers_le_monde(souris);
            (self.store.project.active_board_id.clone(), x, y)
        } else {
            dernier()?
        };
        let la = if self.derriere_un_rideau_personnel(&la.0) {
            (String::new(), 0.0, 0.0)
        } else {
            la
        };
        let immobile = dernier().is_some_and(|d| d == la);
        let bat = parti.is_some_and(|(quand, ..)| quand.elapsed() >= BATTEMENT);
        (!immobile || bat).then_some(la)
    }
}

#[cfg(test)]
mod tests;
