//! **Les pousseurs rangés par colonnes** (🐞 69, fiche 299) — extrait de `pousser.rs` (cliquet : 600 lignes).

use super::ECART;
use crate::geometry::Rect;

/// **Les pousseurs d'un balayage, rangés par colonnes** : la largeur d'une colonne est la largeur
/// moyenne des voisins (elle vient des données, aucune constante) ; une boîte qui couvre plus de
/// huit colonnes vit à part et se lit toujours.
pub(super) struct Pousseurs {
    colonne: f64,
    par_colonne: std::collections::HashMap<i64, Vec<(Rect, Rect)>>,
    grands: Vec<(Rect, Rect)>,
    /// Les pousseurs relus, tous voisins confondus : le travail du balayage.
    pub(super) lectures: std::cell::Cell<u64>,
}

impl Pousseurs {
    pub(super) fn new(colonne: f64) -> Self {
        Self {
            colonne,
            par_colonne: std::collections::HashMap::new(),
            grands: Vec::new(),
            lectures: std::cell::Cell::new(0),
        }
    }

    /// Les colonnes que couvre l'étendue en x de `r`.
    fn colonnes(&self, r: Rect) -> std::ops::RangeInclusive<i64> {
        let c = |x: f64| (x / self.colonne).floor() as i64;
        c(r.left)..=c(r.right())
    }

    pub(super) fn ajouter(&mut self, depart: Rect, neuve: Rect) {
        let cols = self.colonnes(neuve);
        if cols.end() - cols.start() > 8 {
            self.grands.push((depart, neuve));
            return;
        }
        for c in cols {
            self.par_colonne.entry(c).or_default().push((depart, neuve));
        }
    }

    /// Le haut que les pousseurs de ses colonnes donnent à `c` (le sien, s'ils ne l'atteignent pas).
    pub(super) fn haut_pour(&self, c: Rect) -> f64 {
        let cols = self.colonnes(c);
        let dans_la_largeur = cols.end() - cols.start() <= 8;
        let lus: Box<dyn Iterator<Item = &(Rect, Rect)>> = if dans_la_largeur {
            Box::new(
                cols.filter_map(|k| self.par_colonne.get(&k))
                    .flatten()
                    .chain(self.grands.iter()),
            )
        } else {
            Box::new(
                self.par_colonne
                    .values()
                    .flatten()
                    .chain(self.grands.iter()),
            )
        };
        let compte = &self.lectures;
        lus.inspect(|_| compte.set(compte.get() + 1))
            .filter(|(p, n)| n.left < c.right() && c.left < n.right() && p.bottom() <= c.top)
            .map(|(p, n)| n.bottom() + ECART.min(c.top - p.bottom()))
            .fold(c.top, f64::max)
    }
}

/// **La largeur d'une colonne** : la largeur moyenne des voisins, au moins 1.
pub(super) fn colonne_de(voisins: &[(usize, Rect)]) -> f64 {
    let somme: f64 = voisins.iter().map(|v| v.1.width).sum();
    (somme / voisins.len().max(1) as f64).max(1.0)
}
