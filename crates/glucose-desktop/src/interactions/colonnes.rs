//! **« Disposer en colonnes »** (COLONNES-1, fiche 92) : au menu d'une membrane choisie, à la
//! palette, et pour un agent (`glucose_disposer`, donc `glucose disposer …` au terminal). Le noyau
//! range ([`glucose_core::store::Store::disposer_en_colonnes`]) ; ici, la proportion visée — celle de
//! la fenêtre sous sa bande : la membrane rangée tient l'écran comme une page — et le geste.
//!
//! **Rien de choisi : tout le tableau** (fiche 488), ou la membrane où l'on est entré. La vue le cadre ensuite : il a changé
//! de forme sous les yeux, et peut en être sorti.

use crate::app::GlucoseApp;
use glucose_core::store::colonnes::ADisposer;
use glucose_core::store::journal::{Etiquette, Placeur};

impl GlucoseApp {
    /// **La proportion de l'écran utile** : la largeur de la fenêtre sur sa hauteur sous la bande.
    pub(crate) fn proportion_de_l_ecran(&self) -> f64 {
        let (l, h) = self.taille_de_la_fenetre();
        let utile = (h - self.ui.header_height()).max(1.0);
        f64::from(l) / f64::from(utile)
    }

    /// **Range les membranes de la sélection** — choisies, sinon celles qui portent ce qu'on a choisi —, ou tout le tableau
    /// si rien ne l'est, en un seul geste (un `Ctrl+Z` défait tout). Le résultat se voit : aucun message de plus.
    pub(crate) fn disposer_en_colonnes(&mut self) {
        let board = self.store.project.active_board_id.clone();
        let proportion = self.proportion_de_l_ecran();
        let quoi = self.store.a_disposer();
        // Un lecteur l'apprend une fois, et sa vue ne bouge pas (LECTEUR-1).
        if quoi != ADisposer::Rien && self.store.refuse_un_geste_sur(&board) {
            return;
        }
        self.store.begin_live_edit();
        match &quoi {
            ADisposer::Rien => {}
            ADisposer::Tableau => _ = self.store.disposer_le_tableau(&board, proportion),
            ADisposer::Membranes(m) => {
                for m in m {
                    self.store.disposer_en_colonnes(&board, m, proportion);
                }
            }
        }
        // À deux, elles ne valent que pour les places lues (🐞 380).
        (self.store).end_live_edit_etiquete(Etiquette::Place(Placeur::Colonnes));
        self.sonder();
        if quoi == ADisposer::Tableau {
            self.cadrer(false);
        }
    }
}

#[cfg(test)]
mod tests;
