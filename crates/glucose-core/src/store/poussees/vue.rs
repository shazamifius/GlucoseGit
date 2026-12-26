//! **Le tableau tel que le retour le lit** : chaque boîte, sa membrane, ce que la loi de la poussée en demande.
//! Une lecture, faite une fois : le calcul y pose ses résultats sans toucher au document.

use super::super::cadre::{encre_de, marge_de};
use super::super::pousser::Boite;
use crate::geometry::Rect;
use crate::types::Board;
use std::collections::HashMap;

/// Un nœud du tableau.
#[derive(Debug, Clone, Copy)]
pub(super) struct Noeud<'a> {
    pub(super) id: &'a str,
    pub(super) boite: Rect,
    pub(super) membrane: Option<&'a str>,
    pub(super) titre: Option<&'a str>,
    pub(super) marge: Option<f64>,
    /// Une photo verrouillée : rien ne la bouge.
    pub(super) mur: bool,
}

impl Noeud<'_> {
    /// Ce que l'œil en voit : sa boîte, et la bande de son titre.
    pub(super) fn encre(&self) -> Rect {
        encre_de(self.boite, self.titre)
    }
}

impl Boite for Noeud<'_> {
    fn id(&self) -> &str {
        self.id
    }
    fn rect(&self) -> Option<Rect> {
        Some(self.boite)
    }
    fn membrane_id(&self) -> Option<&str> {
        self.membrane
    }
    fn mur(&self) -> bool {
        self.mur
    }
    fn titre(&self) -> Option<&str> {
        self.titre
    }
    fn marge(&self) -> Option<f64> {
        self.marge
    }
}

/// Le tableau entier.
pub(super) struct Vue<'a> {
    pub(super) noeuds: Vec<Noeud<'a>>,
    rangs: HashMap<&'a str, usize>,
}

impl<'a> Vue<'a> {
    pub(super) fn de(b: &'a Board) -> Self {
        let annotations = b.annotations.iter().filter_map(|a| {
            Some(Noeud {
                id: a.id(),
                boite: a.rect()?,
                membrane: a.membrane_id(),
                titre: a.titre_de_membrane(),
                marge: marge_de(a),
                mur: false,
            })
        });
        let photos = b.images.iter().map(|i| Noeud {
            id: i.id.as_str(),
            boite: i.bounds(),
            membrane: i.membrane_id.as_deref(),
            titre: None,
            marge: None,
            mur: i.locked,
        });
        let noeuds: Vec<Noeud<'a>> = annotations.chain(photos).collect();
        let rangs = (noeuds.iter().enumerate())
            .map(|(r, n)| (n.id, r))
            .collect();
        Self { noeuds, rangs }
    }

    pub(super) fn rang(&self, id: &str) -> Option<usize> {
        self.rangs.get(id).copied()
    }

    /// Combien de membranes le contiennent. Une appartenance en boucle s'arrête d'elle-même.
    pub(super) fn profondeur(&self, membrane: Option<&str>) -> usize {
        let mut n = 0;
        let mut ici = membrane;
        while let Some(m) = ici.filter(|_| n <= self.noeuds.len()) {
            n += 1;
            ici = self.rang(m).and_then(|r| self.noeuds[r].membrane);
        }
        n
    }
}
