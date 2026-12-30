//! **Un champ, tel qu'on l'a montré du doigt** (🐞 508). Un champ n'a pas d'identifiant : son rang, et son nom. Une question sur « B »
//! retenait son rang ; un autre retirait « A » pendant qu'elle attendait, et la réponse effaçait « C », dans chaque case.

use super::super::Store;

/// Son rang, et les noms des champs de son storyboard quand on l'a choisi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChampVu {
    rang: usize,
    noms: Vec<String>,
}

impl Store {
    fn noms_des_champs(&self, (board, sb): (&str, &str)) -> Option<Vec<String>> {
        let storyboard = self.storyboard(board, sb)?;
        Some(storyboard.champs.iter().map(|c| c.nom.clone()).collect())
    }

    /// Le champ de ce rang, à retenir par son nom. `None` : il n'y en a pas.
    pub fn voir_le_champ(&self, ou: (&str, &str), rang: usize) -> Option<ChampVu> {
        let noms = self.noms_des_champs(ou)?;
        (rang < noms.len()).then_some(ChampVu { rang, noms })
    }

    /// **Son rang d'à présent.** La liste n'a pas bougé : le même. Sinon celui de son nom, si ce nom n'en désigne qu'un, alors comme
    /// à présent. `None` : il n'est plus là, ou rien ne dit lequel des homonymes c'était.
    pub fn retrouver_le_champ(&self, ou: (&str, &str), vu: &ChampVu) -> Option<usize> {
        let noms = self.noms_des_champs(ou)?;
        if noms == vu.noms {
            return Some(vu.rang);
        }
        let nom = vu.noms.get(vu.rang)?;
        let seul = |noms: &[String]| {
            let mut rangs = (noms.iter().enumerate()).filter(|(_, n)| *n == nom);
            let premier = rangs.next().map(|(r, _)| r);
            premier.filter(|_| rangs.next().is_none())
        };
        seul(&vu.noms)?;
        seul(&noms)
    }
}

#[cfg(test)]
#[path = "champ_vu_tests.rs"]
mod tests;
