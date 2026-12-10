//! **Le mur** (🐞 78) : la poignée qu'on tire bute sur une photo verrouillée, et rien de ce qu'elle
//! pousse ne finit dessous. Hors de l'écriture, qui ne refuse pas une lettre.

use super::{a_l_origine, pousser_en_ecrivant, Boite};
use crate::geometry::Rect;
use crate::store::zones::ECART;
use crate::store::Store;

/// Deux boîtes se recouvrent-elles d'une surface (se toucher par un bord ne compte pas) ?
pub(super) fn se_recouvrent(a: Rect, b: Rect) -> bool {
    a.left < b.right() && b.left < a.right() && a.top < b.bottom() && b.top < a.bottom()
}

/// **La poignée bute sur le mur** (🐞 78, la règle du chef du 10/12) : une photo verrouillée ne bouge
/// jamais, et **une chaîne de poussée qui l'atteint s'arrête** — rien ne finit sous un mur. Rend la
/// plus grande boîte, de `cadre` (la boîte de départ du nœud `id`) vers `neuve`, dont la poussée
/// ([`pousser_en_ecrivant`]) ne met aucun nœud — le nôtre, un voisin poussé, une membrane qui
/// grandit — sur un mur où il n'était pas. `neuve` elle-même si rien ne touche un mur. La poussée
/// croît avec la boîte : une dichotomie sur la part du chemin suffit, et elle ne se lance que si la
/// boîte voulue touche un mur (rien à payer sans photo verrouillée). L'écriture ne passe pas par
/// ici : une lettre ne se refuse pas, le texte qui grandit contre un mur le recouvre.
pub fn jusqu_au_mur<B: Boite>(depart: &[B], id: &str, neuve: Rect) -> Rect {
    let murs: Vec<Rect> = (depart.iter())
        .filter(|a| a.mur() && a.id() != id)
        .filter_map(Boite::rect)
        .collect();
    let Some(cadre) = (depart.iter().find(|a| a.id() == id)).and_then(Boite::rect) else {
        return neuve;
    };
    if murs.is_empty() {
        return neuve;
    }
    // Une seule loi : contre un mur, on s'arrête à l'écart habituel entre deux nœuds poussés — le
    // mur compte `ECART` de plus de chaque côté pour ce qui arrive ; ce qui le recouvrait déjà
    // (le vrai mur) n'est pas gelé.
    let gros = |m: &Rect| Rect {
        left: m.left - ECART,
        top: m.top - ECART,
        width: m.width + 2.0 * ECART,
        height: m.height + 2.0 * ECART,
    };
    let sur_un_mur = |avant: Option<Rect>, apres: Rect| {
        (murs.iter())
            .any(|m| se_recouvrent(apres, gros(m)) && !avant.is_some_and(|a| se_recouvrent(a, *m)))
    };
    let bute = |r: Rect| {
        sur_un_mur(Some(cadre), r)
            || pousser_en_ecrivant(depart, id, r)
                .into_iter()
                .any(|(rang, n)| sur_un_mur(depart[rang].rect(), n))
    };
    if !bute(neuve) {
        return neuve;
    }
    let entre = |t: f64| Rect {
        left: cadre.left + (neuve.left - cadre.left) * t,
        top: cadre.top + (neuve.top - cadre.top) * t,
        width: cadre.width + (neuve.width - cadre.width) * t,
        height: cadre.height + (neuve.height - cadre.height) * t,
    };
    let (mut libre, mut mur) = (0.0_f64, 1.0_f64);
    for _ in 0..24 {
        let milieu = (libre + mur) / 2.0;
        if bute(entre(milieu)) {
            mur = milieu;
        } else {
            libre = milieu;
        }
    }
    entre(libre)
}

impl Store {
    /// **La boîte que la poignée peut atteindre sans mettre rien sous un mur** ([`jusqu_au_mur`]) :
    /// `origines` est celui du geste (la boîte d'origine de ce qu'il a poussé), `neuve` ce que la
    /// main demande. `neuve` telle quelle s'il n'y a pas de mur, ou si le nœud n'existe pas.
    pub fn borner_au_mur(
        &self,
        board_id: &str,
        origines: &[(String, Rect)],
        id: &str,
        neuve: Rect,
    ) -> Rect {
        let Some(b) = self.project.boards.iter().find(|b| b.id == board_id) else {
            return neuve;
        };
        if !b.images.iter().any(|i| i.locked) {
            return neuve;
        }
        jusqu_au_mur(&a_l_origine(b, origines), id, neuve)
    }
}
