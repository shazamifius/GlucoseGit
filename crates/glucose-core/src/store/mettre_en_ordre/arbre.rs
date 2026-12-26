//! **Le tableau, lu une fois** : chaque nœud qui se range, sa boîte, qui le porte, et ce qui ne bouge pas.

use crate::geometry::Rect;
use crate::store::cadre::encre_de;
use crate::types::{Annotation, Board, MembraneMode};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sorte {
    Texte,
    Photo,
    /// Un post-it, un dossier.
    Autre,
    Membrane,
    Minimisee,
}

impl Sorte {
    pub(super) fn porte(self) -> bool {
        matches!(self, Self::Membrane | Self::Minimisee)
    }
}

pub(super) struct Noeud<'a> {
    pub(super) id: &'a str,
    pub(super) boite: Rect,
    pub(super) sorte: Sorte,
    pub(super) titre: Option<&'a str>,
    pub(super) parent: Option<usize>,
    pub(super) enfants: Vec<usize>,
    /// Une photo verrouillée, ou une membrane qui en porte une.
    pub(super) mur: bool,
    /// Une membrane étirée suit son contenu : elle se resserre aussi quand rien n'y a bougé.
    pub(super) etiree: bool,
}

pub(super) struct Arbre<'a> {
    pub(super) noeuds: Vec<Noeud<'a>>,
    /// Ce qui n'est dans aucune membrane.
    pub(super) racines: Vec<usize>,
    rangs: HashMap<&'a str, usize>,
}

impl<'a> Arbre<'a> {
    pub(super) fn de(board: &'a Board) -> Self {
        let mut lus: Vec<(Noeud<'a>, Option<&'a str>)> = Vec::new();
        for a in &board.annotations {
            let sorte = match a {
                Annotation::Arrow { .. } => continue,
                Annotation::Text { .. } => Sorte::Texte,
                Annotation::Membrane { mode, .. } if *mode == MembraneMode::Minimized => {
                    Sorte::Minimisee
                }
                Annotation::Membrane { .. } => Sorte::Membrane,
                _ => Sorte::Autre,
            };
            let mut n = noeud(a.id(), a.bounds(), sorte);
            n.titre = a.titre_de_membrane();
            n.etiree =
                matches!(a, Annotation::Membrane { mode, .. } if *mode == MembraneMode::Stretched);
            lus.push((n, a.membrane_id()));
        }
        for i in &board.images {
            // Penchée, elle prend la place de la boîte qui l'englobe.
            let mut n = noeud(&i.id, i.bounds(), Sorte::Photo);
            n.mur = i.locked;
            lus.push((n, i.membrane_id.as_deref()));
        }
        for d in &board.folders {
            lus.push((noeud(&d.id, d.rect(), Sorte::Autre), None));
        }
        Self::relier(lus)
    }

    fn relier(lus: Vec<(Noeud<'a>, Option<&'a str>)>) -> Self {
        let rangs: HashMap<&str, usize> = (lus.iter().enumerate())
            .map(|(i, (n, _))| (n.id, i))
            .collect();
        let porteuse = |m: Option<&str>| {
            let i = *rangs.get(m?)?;
            lus[i].0.sorte.porte().then_some(i)
        };
        let parents: Vec<Option<usize>> = lus.iter().map(|(_, m)| porteuse(*m)).collect();
        let mut noeuds: Vec<Noeud<'a>> = lus.into_iter().map(|(n, _)| n).collect();
        let mut racines = Vec::new();
        for (i, parent) in parents.into_iter().enumerate() {
            noeuds[i].parent = parent;
            match parent {
                Some(p) => noeuds[p].enfants.push(i),
                None => racines.push(i),
            }
        }
        for i in 0..noeuds.len() {
            let mut porteur = noeuds[i].parent.filter(|_| noeuds[i].mur);
            // Déjà un mur : ce qui le porte l'est aussi, et une boucle s'arrête.
            while let Some(p) = porteur.filter(|p| !noeuds[*p].mur) {
                noeuds[p].mur = true;
                porteur = noeuds[p].parent;
            }
        }
        Self {
            noeuds,
            racines,
            rangs,
        }
    }

    pub(super) fn rang(&self, id: &str) -> Option<usize> {
        self.rangs.get(id).copied()
    }

    /// Les membranes qui le portent, de la plus proche à la plus lointaine. Une boucle ne se suit qu'une fois.
    pub(super) fn porteurs(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.noeuds[i].parent, |p| self.noeuds[*p].parent)
            .take_while(move |p| *p != i)
            .take(self.noeuds.len())
    }

    /// Ce que l'œil voit d'un nœud : sa boîte, et la bande de son titre.
    pub(super) fn encre(&self, i: usize) -> Rect {
        encre_de(self.noeuds[i].boite, self.noeuds[i].titre)
    }

    /// Ce que porte cette membrane, ou le tableau.
    pub(super) fn niveau(&self, dans: Option<usize>) -> &[usize] {
        match dans {
            Some(m) => &self.noeuds[m].enfants,
            None => &self.racines,
        }
    }

    /// Tout ce qui est dessous, à toute profondeur. Une boucle de membranes ne se suit qu'une fois.
    pub(super) fn dessous(&self, dans: Option<usize>) -> Vec<usize> {
        let mut vus: HashSet<usize> = dans.into_iter().collect();
        let mut tous: Vec<usize> = Vec::new();
        let mut file: Vec<usize> = self.niveau(dans).to_vec();
        while let Some(i) = file.pop() {
            if vus.insert(i) {
                tous.push(i);
                file.extend(&self.noeuds[i].enfants);
            }
        }
        tous
    }
}

fn noeud(id: &str, boite: Rect, sorte: Sorte) -> Noeud<'_> {
    Noeud {
        id,
        boite,
        sorte,
        titre: None,
        parent: None,
        enfants: Vec::new(),
        mur: false,
        etiree: false,
    }
}
