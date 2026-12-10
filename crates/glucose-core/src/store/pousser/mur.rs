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

/// La boîte de départ du nœud `id` et les murs du tableau (leur rang, leur boîte) — `None` s'il n'y
/// a pas de mur, ou pas de nœud : rien à payer sans photo verrouillée.
fn les_murs<B: Boite>(depart: &[B], id: &str) -> Option<(Rect, Vec<(usize, Rect)>)> {
    let murs: Vec<(usize, Rect)> = (depart.iter().enumerate())
        // Une photo verrouillée de son propre contenu n'arrête pas une membrane qui grandit vers elle.
        .filter(|(_, a)| a.mur() && a.id() != id && a.membrane_id() != Some(id))
        .filter_map(|(rang, a)| Some((rang, a.rect()?)))
        .collect();
    let cadre = (depart.iter().find(|a| a.id() == id)).and_then(Boite::rect)?;
    (!murs.is_empty()).then_some((cadre, murs))
}

/// **Les murs que la boîte `r` du nœud `id` recouvrirait**, elle ou ce qu'elle pousse
/// ([`pousser_en_ecrivant`]) : leurs rangs dans `depart`. Une seule loi : contre un mur, on s'arrête
/// à l'écart habituel entre deux nœuds poussés — le mur compte `ECART` de plus de chaque côté pour
/// ce qui arrive ; ce qui le recouvrait déjà (le vrai mur) n'est pas gelé.
fn murs_sous<B: Boite>(
    depart: &[B],
    id: &str,
    (cadre, murs): (Rect, &[(usize, Rect)]),
    r: Rect,
) -> Vec<usize> {
    let gros = |m: &Rect| Rect {
        left: m.left - ECART,
        top: m.top - ECART,
        width: m.width + 2.0 * ECART,
        height: m.height + 2.0 * ECART,
    };
    let mut sous: Vec<usize> = Vec::new();
    let mut voir = |avant: Option<Rect>, apres: Rect| {
        for (rang, m) in murs {
            let neuf =
                se_recouvrent(apres, gros(m)) && !avant.is_some_and(|a| se_recouvrent(a, *m));
            if neuf && !sous.contains(rang) {
                sous.push(*rang);
            }
        }
    };
    voir(Some(cadre), r);
    for (rang, n) in pousser_en_ecrivant(depart, id, r) {
        voir(depart[rang].rect(), n);
    }
    sous
}

/// **Les murs qui arrêtent `neuve`** (l'avertissement de Mary, le chef, 10/12) : les photos
/// verrouillées que la boîte `neuve` du nœud `id`, ou ce qu'elle pousse, recouvrirait — leurs
/// identifiants ; vide si rien ne l'arrête.
pub fn murs_qui_arretent<B: Boite>(depart: &[B], id: &str, neuve: Rect) -> Vec<String> {
    let Some((cadre, murs)) = les_murs(depart, id) else {
        return Vec::new();
    };
    (murs_sous(depart, id, (cadre, &murs), neuve).into_iter())
        .map(|rang| depart[rang].id().to_string())
        .collect()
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
    let Some((cadre, murs)) = les_murs(depart, id) else {
        return neuve;
    };
    let bute = |r: Rect| !murs_sous(depart, id, (cadre, &murs), r).is_empty();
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

    /// **Les murs qui arrêtent la membrane `membrane`** (l'avertissement de Mary ; étirée ou
    /// classique, fiche 315) : les photos verrouillées que sa boîte voulue, ou ce qu'elle pousserait,
    /// recouvrirait. Vide si elle contient son contenu, ou si rien ne l'arrête.
    pub fn murs_d_une_membrane(&self, board_id: &str, membrane: &str) -> Vec<String> {
        let Some(voulue) = self.boite_qui_contient(board_id, membrane) else {
            return Vec::new();
        };
        let Some(b) = (self.project.boards.iter().find(|b| b.id == board_id))
            .filter(|b| b.images.iter().any(|i| i.locked))
        else {
            return Vec::new();
        };
        murs_qui_arretent(&a_l_origine(b, &[]), membrane, voulue)
    }
}
