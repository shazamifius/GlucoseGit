//! **Un rideau s'ouvre depuis une membrane, sur un vrai onglet** (🐞 314). Quand l'onglet où elle était est retiré, elle revient
//! ailleurs, et jamais dans le rideau qu'elle ouvre : il n'aurait plus d'entrée, et le ménage d'après l'emporterait.

use super::boards::{atteints, racines};
use super::journal::{Edit, Slot};
use super::noms_de_tableaux::rideau_dit;
use super::rideau_ouvert::fiches_de;
use super::Store;
use crate::types::{Annotation, Board, Project};

/// Les tableaux de rideaux qu'ouvre cette note.
fn ouverts_par(note: &Annotation) -> impl Iterator<Item = &str> {
    fiches_de(note).iter().filter_map(|c| c.board_id.as_deref())
}

/// **Le rang du premier onglet.** Un rideau que plus rien n'ouvre passerait pour un onglet : son nom dit que non, et `les_siens` le
/// dit pour ceux d'un document d'avant les noms.
fn premier_onglet(boards: &[Board], les_siens: &[&str]) -> Option<usize> {
    let mut onglets = racines(boards).into_iter();
    let onglet = onglets.find(|r| rideau_dit(r).is_none() && !les_siens.contains(&r.as_str()))?;
    boards.iter().position(|b| b.id == onglet)
}

/// **Cette membrane se pose sur son tableau, sinon sur le premier onglet**, sinon sur un neuf. Celui-ci porte le nom de la
/// membrane : chacun le fait naître de son côté, et c'est le même chez tous.
pub(super) fn poser(projet: &mut Project, tableau: Option<&str>, note: Annotation) -> Vec<Edit> {
    let les_siens: Vec<&str> = ouverts_par(&note).collect();
    let encore = projet
        .boards
        .iter()
        .position(|b| Some(b.id.as_str()) == tableau);
    let mut edits = Vec::new();
    let ou = encore
        .or_else(|| premier_onglet(&projet.boards, &les_siens))
        .unwrap_or_else(|| {
            let neuf = Board::new(format!("board-de-{}", note.id()), "Board 1");
            let rang = projet.boards.len();
            projet.boards.push(neuf.clone());
            edits.push(Edit::Board {
                slot: Slot::inserted(rang, neuf),
            });
            rang
        });
    let b = &mut projet.boards[ou];
    b.annotations.push(note.clone());
    edits.push(Edit::Annotation {
        board: b.id.clone(),
        slot: Slot::inserted(b.annotations.len() - 1, note),
    });
    edits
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
    /// **Un document que ce défaut a touché** retrouve l'entrée de ses rideaux à l'ouverture. Hors du journal, comme tout ce
    /// qui se remet d'aplomb là ; chaque tour en libère une, et il n'y en a pas plus que de tableaux. Rend si cela a changé quelque
    /// chose.
    pub(super) fn raccrocher_les_rideaux(&mut self) -> bool {
        let mut change = false;
        for _ in 0..self.project.boards.len() {
            let Some((rang, i)) = enfermee(&self.project.boards) else {
                break;
            };
            let note = self.project.boards[rang].annotations.remove(i);
            poser(&mut self.project, None, note);
            change = true;
        }
        let actif = &self.project.active_board_id;
        if !self.project.boards.iter().any(|b| b.id == *actif) {
            if let Some(ou) = premier_onglet(&self.project.boards, &[]) {
                self.project.active_board_id = self.project.boards[ou].id.clone();
                change = true;
            }
        }
        change
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curtain_model::{create_curtain, CurtainOwner};

    /// **Un document d'avant les noms** : le rideau enfermé s'y appelle comme un onglet, et vient le premier. Sa membrane va
    /// sur l'onglet, pas en lui.
    #[test]
    fn porte_314_un_rideau_d_avant_les_noms_n_est_pas_un_onglet() {
        let elle = CurtainOwner {
            id: "Alice".into(),
            name: "Alice".into(),
            color: "#ff0000".into(),
        };
        let mut rideau = create_curtain("r", elle, 0);
        rideau.board_id = Some("board-7".into());
        let mut porte = Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0);
        if let Annotation::Membrane { curtains, .. } = &mut porte {
            curtains.push(rideau);
        }
        let mut s = Store::new("x");
        let main = s.project.boards[0].id.clone();
        let mut enferme = s.project.clone();
        enferme.boards.insert(0, Board::new("board-7", "Rideau"));
        enferme.boards[0].annotations.push(porte);
        s.load_project(enferme);
        assert_eq!(s.membrane_du_rideau("board-7"), Some((main.as_str(), "m")));
    }
}
