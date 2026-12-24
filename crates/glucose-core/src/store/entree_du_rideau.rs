//! **Un rideau s'ouvre depuis une membrane, sur un vrai onglet** (🐞 314). Quand un autre retire l'onglet où elle était, elle
//! revient ailleurs, et jamais dans le rideau qu'elle ouvre : il n'aurait plus d'entrée, et le ménage d'après l'emporterait.

use super::boards::{atteints, racines};
use super::Store;
use crate::types::{Annotation, Board};

/// Les tableaux de rideaux qu'ouvre cette note.
pub(super) fn ouverts_par(note: &Annotation) -> impl Iterator<Item = &str> {
    let rideaux = match note {
        Annotation::Membrane { curtains, .. } => curtains.as_slice(),
        _ => &[],
    };
    rideaux.iter().filter_map(|c| c.board_id.as_deref())
}

/// **Le rang du premier onglet.** `sans_entree` : ces rideaux, que plus rien n'ouvre, passeraient pour des onglets.
pub(super) fn premier_onglet(boards: &[Board], sans_entree: &[&str]) -> Option<usize> {
    let onglet = (racines(boards).into_iter()).find(|r| !sans_entree.contains(&r.as_str()))?;
    boards.iter().position(|b| b.id == onglet)
}

/// La membrane enfermée dans un rideau qu'elle seule ouvre : le rang de son tableau, et le sien.
fn enfermee(boards: &[Board]) -> Option<(usize, usize)> {
    let libres = atteints(boards, &racines(boards));
    let perdus = (boards.iter().enumerate()).filter(|(_, b)| !libres.contains(&b.id));
    for (rang, b) in perdus {
        let ouvre_le_sien = |note: &Annotation| {
            ouverts_par(note).any(|r| atteints(boards, &[r.to_string()]).contains(&b.id))
        };
        if let Some(i) = b.annotations.iter().position(ouvre_le_sien) {
            return Some((rang, i));
        }
    }
    None
}

impl Store {
    /// **L'onglet où accueillir une membrane** ; s'il n'en reste aucun, un neuf, que rend le second.
    pub(super) fn un_onglet(&mut self, sans_entree: &[&str]) -> (usize, Option<Board>) {
        if let Some(rang) = premier_onglet(&self.project.boards, sans_entree) {
            return (rang, None);
        }
        let neuf = Board::new(self.generate_id("board"), "Board 1");
        self.project.boards.push(neuf.clone());
        (self.project.boards.len() - 1, Some(neuf))
    }

    /// **Un document que ce défaut a touché** retrouve l'entrée de ses rideaux à l'ouverture. Hors du journal, comme tout ce
    /// qui se remet d'aplomb là ; chaque tour en libère une, et il n'y en a pas plus que de tableaux.
    pub(super) fn raccrocher_les_rideaux(&mut self) {
        for _ in 0..self.project.boards.len() {
            let Some((rang, i)) = enfermee(&self.project.boards) else {
                break;
            };
            let note = self.project.boards[rang].annotations.remove(i);
            let siens: Vec<&str> = ouverts_par(&note).collect();
            let (ou, _) = self.un_onglet(&siens);
            self.project.boards[ou].annotations.push(note);
        }
        let actif = &self.project.active_board_id;
        if !self.project.boards.iter().any(|b| b.id == *actif) {
            if let Some(ou) = premier_onglet(&self.project.boards, &[]) {
                self.project.active_board_id = self.project.boards[ou].id.clone();
            }
        }
    }
}
