//! **Qui a retiré ce que mon geste touchait** : `Ctrl+Z` sur le nœud qu'un autre a supprimé ne défait rien, et dit son nom.

use super::Participation;
use crate::store::journal::par_propriete::du_retire;
use crate::store::journal::partage::{EditionPartagee, GestePartage};
use crate::store::journal::{Main, Transaction};
use std::collections::{HashMap, HashSet};

/// Ce que les autres ont retiré ici, par son nom : le nœud, en mots (« du texte « Les courses » »), et qui.
#[derive(Debug, Clone, Default)]
pub(super) struct Partis(HashMap<String, (String, Main)>);

/// **Un pas de ma pile qui n'a plus rien à faire** : celui qui a retiré tout ce qu'il touchait, et ces nœuds en mots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasPerdu {
    pub par: Main,
    pub noeuds: Vec<String>,
}

impl Partis {
    /// Un geste d'un autre s'est posé ici.
    pub(super) fn suivre(&mut self, pas: &Transaction, par: &Main) {
        for e in &pas.edits {
            let Some((id, la)) = e.noeud() else {
                continue;
            };
            match du_retire(e).filter(|_| !la) {
                Some(mots) => self.0.insert(id.into(), (mots, par.clone())),
                None => self.0.remove(id),
            };
        }
    }

    /// Un seul a-t-il retiré tout ce que ce geste cherche ? Deux mains, ou un nœud dont on ne sait rien : personne à nommer.
    fn de(&self, absentes: &GestePartage) -> Option<PasPerdu> {
        let mut noms: Vec<&str> = absentes.editions.iter().flat_map(noms_de).collect();
        noms.sort_unstable();
        noms.dedup();
        let vus: Option<Vec<&(String, Main)>> = noms.iter().map(|n| self.0.get(*n)).collect();
        let vus = vus?;
        let par = vus.first()?.1.clone();
        let un_seul = vus.iter().all(|(_, m)| *m == par);
        un_seul.then(|| PasPerdu {
            par,
            noeuds: vus.iter().map(|(mots, _)| mots.clone()).collect(),
        })
    }
}

/// **Un nœud supprimé sans que son dernier changement ait été vu** (🐞 568) : son nom, ses premiers mots, et qui.
#[derive(Debug, Clone, PartialEq)]
pub struct Supprime {
    pub id: String,
    /// « du texte « … » ».
    pub mots: String,
    pub par: Main,
}

/// **Un nœud que j'avais supprimé, et qu'un autre a remis** (🐞 568) : ses mots que je n'avais pas lus le font revenir, ou il l'a voulu.
#[derive(Debug, Clone, PartialEq)]
pub struct Remis {
    pub id: String,
    pub par: Main,
    /// Il revient avec d'autres mots que ceux que j'avais supprimés.
    pub autres_mots: bool,
}

/// Les nœuds que ces gestes changent, sans les retirer.
pub(super) fn changes_par<'a>(gestes: impl Iterator<Item = &'a GestePartage>) -> HashSet<String> {
    let retire = |e: &EditionPartagee| match e {
        EditionPartagee::Telle(e) => e.noeud().is_some_and(|(_, la)| !la),
        EditionPartagee::Deplacement(_) => false,
    };
    (gestes.flat_map(|g| &g.editions))
        .filter(|e| !retire(e))
        .flat_map(noms_de)
        .map(str::to_string)
        .collect()
}

/// Ce que ce pas d'un autre retire de ces nœuds-là.
pub(super) fn retires_de<'a>(
    (pas, par): (&'a Transaction, &'a Main),
    changes: &'a HashSet<String>,
) -> impl Iterator<Item = Supprime> + 'a {
    pas.edits.iter().filter_map(move |e| {
        let (id, _) = e.noeud().filter(|(id, la)| !la && changes.contains(*id))?;
        Some(Supprime {
            id: id.into(),
            mots: du_retire(e)?,
            par: par.clone(),
        })
    })
}

fn noms_de(e: &EditionPartagee) -> Vec<&str> {
    match e {
        EditionPartagee::Deplacement(d) => (d.images.iter())
            .chain(&d.annotations)
            .chain(d.bouts.iter().map(|(n, _)| n))
            .chain(&d.folders)
            .map(String::as_str)
            .collect(),
        EditionPartagee::Telle(e) => e.noeud().map(|(id, _)| id).into_iter().collect(),
    }
}

impl Participation {
    /// Ce pas n'a rien trouvé à faire : ce qui en est dit, à lire une fois.
    pub(super) fn perdre_un_pas(&mut self, absentes: &GestePartage) {
        self.pas_perdu = self.partis.de(absentes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::journal::{Edit, Slot};
    use crate::types::BoardImage;

    fn photo(id: &str) -> BoardImage {
        BoardImage::new(id, 0.0, 0.0, 9.0, 9.0)
    }

    fn pas(slot: Slot<BoardImage>) -> Transaction {
        let board = "main".into();
        Transaction {
            edits: vec![Edit::Image { board, slot }],
        }
    }

    fn cherche(ids: &[&str]) -> GestePartage {
        let edition = |id: &&str| Edit::Image {
            board: "main".into(),
            slot: Slot::removed(0, photo(id)),
        };
        GestePartage {
            editions: (ids.iter().map(edition).map(EditionPartagee::Telle)).collect(),
        }
    }

    /// **Un nom ne se dit que s'il est sûr** : un seul a tout retiré, et rien n'est revenu depuis.
    #[test]
    fn partis_un_seul_nom_ou_personne() {
        let (bob, lea) = (Main::Agent("Bob".into()), Main::Agent("Léa".into()));
        let mut p = Partis::default();
        let retire = |id: &str| pas(Slot::removed(0, photo(id)));
        p.suivre(&retire("a"), &bob);
        p.suivre(&retire("b"), &bob);
        p.suivre(&retire("c"), &lea);
        let vu = |p: &Partis, ids: &[&str]| p.de(&cherche(ids)).map(|v| (v.par, v.noeuds.len()));
        assert_eq!(vu(&p, &["a", "b"]), Some((bob.clone(), 2)));
        assert_eq!(vu(&p, &["a", "c"]), None, "deux mains");
        assert_eq!(vu(&p, &["a", "d"]), None, "personne n'a retiré d");
        assert_eq!(vu(&p, &[]), None);
        p.suivre(&pas(Slot::inserted(0, photo("a"))), &lea);
        assert_eq!(vu(&p, &["a"]), None, "revenu");
    }
}
