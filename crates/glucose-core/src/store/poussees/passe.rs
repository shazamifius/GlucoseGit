//! **Les poussées d'avant l'ouverture** : la table se retrouve dans l'histoire du fichier, par la même lecture que les gestes
//! d'aujourd'hui. Relue à part, pendant qu'on travaille déjà ; elle se pose ensuite sous celle du jour.

use super::super::participation::PortesVues;
use super::super::Store;
use super::{Poussees, Tableau};
use crate::error::CoreResult;
use crate::persist::histoire::{parcourir, Pas, Reperes};
use std::io::{Read, Seek};

impl Poussees {
    /// **La table des `jusqu_a` premiers gestes de ce fichier.** Un trou dans l'histoire l'oublie : ne rien rendre, plutôt
    /// que rendre de travers. De la même lecture, les portes des rideaux que l'histoire a vues : un trou n'y change rien.
    pub fn du_passe<R: Read + Seek>(
        r: &mut R,
        o: &Reperes,
        jusqu_a: usize,
    ) -> CoreResult<(Self, PortesVues)> {
        let (mut table, mut portes) = (Self::default(), PortesVues::default());
        parcourir(r, o, jusqu_a, |pas| match pas {
            Pas::Geste(projet, edits) => {
                table.suivre(projet, &[(edits, false)], &[]);
                portes.suivre(edits);
            }
            Pas::Trou => table.tableaux.clear(),
        })?;
        Ok((table, portes))
    }

    /// Pose `passe` sous cette table : tout ce qu'elle a suivi elle-même est arrivé après.
    fn poser_dessous(&mut self, passe: Self) {
        let decale = passe.moment;
        let du_jour = std::mem::replace(&mut self.tableaux, passe.tableaux);
        self.moment += decale;
        for (board, table) in du_jour {
            self.tableaux
                .entry(board)
                .or_default()
                .prolonger(table, decale);
        }
    }
}

impl Tableau {
    fn prolonger(&mut self, neuf: Self, decale: u64) {
        for (id, liens) in neuf.liens {
            let siens = self.liens.entry(id).or_default();
            siens.extend(liens.into_iter().map(|mut l| {
                l.moment += decale;
                l.depuis += decale;
                l.remplace = l.remplace.map(|m| m + decale);
                l
            }));
        }
        for (pousseur, pousses) in neuf.pousses {
            self.pousses.entry(pousseur).or_default().extend(pousses);
        }
        for (id, siennes) in neuf.hauteurs {
            self.prolonger_les_hauteurs(&id, siennes, decale);
        }
        for (id, mut pose) in neuf.poses {
            pose.moment += decale;
            self.poses.insert(id, pose);
        }
    }
}

impl Store {
    /// **Ce que l'histoire savait déjà** de ce document, relu depuis qu'il s'est ouvert.
    pub fn reprendre_les_poussees(&mut self, passe: Poussees) {
        self.suivre_les_poussees();
        self.poussees.poser_dessous(passe);
    }
}
