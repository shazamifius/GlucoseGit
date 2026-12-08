//! **Ranger des boîtes sans les toucher** (🐞 59) : « Ordonner » sur des membranes. Une membrane
//! ne se redimensionne pas — son contenu la suit où elle va — : seules ses places changent.
//!
//! Les boîtes se lisent dans l'ordre où l'œil les trouve (de haut en bas, puis de gauche à droite),
//! se posent en rangées depuis le coin haut-gauche de leur bloc, et passent à la rangée suivante
//! après `colonnes` boîtes — la racine carrée du nombre de boîtes si on n'en dit rien.

use crate::geometry::Rect;

/// Le coin haut-gauche où va chaque boîte, dans l'ordre de lecture d'avant. `ecart` sépare les
/// boîtes ; `colonnes` à zéro laisse choisir ⌈√n⌉.
pub fn ranger_les_boites(
    boites: &[(String, Rect)],
    ecart: f64,
    colonnes: usize,
) -> Vec<(String, f64, f64)> {
    let Some(bloc) = boites.iter().map(|b| b.1).reduce(|a, b| a.union(b)) else {
        return Vec::new();
    };
    let par_rangee = match colonnes {
        0 => (boites.len() as f64).sqrt().ceil() as usize,
        n => n,
    }
    .max(1);
    let mut lues: Vec<&(String, Rect)> = boites.iter().collect();
    lues.sort_by(|a, b| {
        (a.1.top, a.1.left)
            .partial_cmp(&(b.1.top, b.1.left))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut places = Vec::with_capacity(lues.len());
    let mut y = bloc.top;
    for rangee in lues.chunks(par_rangee) {
        let mut x = bloc.left;
        for (id, r) in rangee {
            places.push((id.clone(), x, y));
            x += r.width + ecart;
        }
        y += rangee.iter().map(|b| b.1.height).fold(0.0, f64::max) + ecart;
    }
    places
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boite(id: &str, x: f64, y: f64, w: f64, h: f64) -> (String, Rect) {
        (id.to_string(), Rect::new(x, y, w, h))
    }

    /// Quatre boîtes éparses se rangent en deux rangées de deux, sans se recouvrir, dans l'ordre de
    /// lecture, chacune gardant sa taille ; le bloc garde son coin.
    #[test]
    fn test_59_des_boites_eparses_se_rangent_en_rangees_sans_se_recouvrir() {
        let boites = [
            boite("d", 500.0, 400.0, 50.0, 80.0),
            boite("a", 0.0, 0.0, 100.0, 60.0),
            boite("c", 10.0, 300.0, 70.0, 40.0),
            boite("b", 300.0, 20.0, 40.0, 90.0),
        ];
        let places = ranger_les_boites(&boites, 10.0, 0);
        let ids: Vec<&str> = places.iter().map(|p| p.0.as_str()).collect();
        assert_eq!(ids, ["a", "b", "c", "d"], "l'ordre de lecture");
        assert_eq!((places[0].1, places[0].2), (0.0, 0.0), "le coin du bloc");
        assert_eq!(
            (places[1].1, places[1].2),
            (110.0, 0.0),
            "à droite, avec l'écart"
        );
        assert_eq!(
            (places[2].1, places[2].2),
            (0.0, 100.0),
            "sous la plus haute de la rangée"
        );
        assert_eq!((places[3].1, places[3].2), (80.0, 100.0));
    }

    #[test]
    fn test_59_les_colonnes_demandees_font_la_rangee() {
        let boites: Vec<_> = (0..5)
            .map(|i| boite(&i.to_string(), f64::from(i) * 7.0, 0.0, 10.0, 10.0))
            .collect();
        let places = ranger_les_boites(&boites, 0.0, 3);
        assert_eq!(places[3].2, 10.0, "la quatrième ouvre la rangée suivante");
        assert!(ranger_les_boites(&[], 5.0, 0).is_empty());
    }
}
