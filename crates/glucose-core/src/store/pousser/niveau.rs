//! **Le niveau rangé une fois par geste** (🐞 194, option B du chef, fiche 427 § 4) : les voisins
//! d'un pousseur, vus de chaque côté et rangés par haut la première fois qu'on pousse de ce
//! côté, gardés pour les poussées suivantes du même geste — les pas des dichotomies du mur en
//! font vingt-huit par ligne. Une poussée ne lit plus que ce que sa boîte recouvre et ce que son
//! balayage atteint (la portée, `cotes.rs`). La loi est celle de [`super::cotes`], mot pour mot :
//! l'épreuve d'équivalence (`portee_tests.rs`) la compare à la loi qui range à chaque poussée.
use super::colonnes::colonne_de;
use super::cotes::{cle, cote_du_recouvert, derouler, Cote};
use crate::geometry::Rect;
use std::cell::OnceCell;
use std::collections::HashMap;

/// Un côté du niveau : ses voisins vus de ce côté, rangés par haut, et la largeur des colonnes.
struct CoteRange {
    vus: Vec<(usize, Rect)>,
    ordre: Vec<(u64, usize)>,
    colonne: f64,
}

/// **Les voisins d'un pousseur**, rangés à la demande.
pub(in crate::store) struct Niveau {
    voisins: Vec<(usize, Rect)>,
    cotes: [OnceCell<CoteRange>; 4],
    /// Les poussées déjà faites de chaque côté : un côté ne se range qu'à sa deuxième — un geste
    /// d'une seule poussée (une ligne loin de tout mur, un pas de la poignée) ne paie pas un tri du
    /// niveau entier qu'il ne relira pas.
    poussees: [std::cell::Cell<u32>; 4],
    /// La plus haute des boîtes : ce qu'une boîte recouvre a son haut à moins de cela d'elle.
    hauteur_max: f64,
}

impl Niveau {
    pub(in crate::store) fn new(voisins: Vec<(usize, Rect)>) -> Self {
        let hauteur_max = voisins.iter().map(|v| v.1.height).fold(0.0, f64::max);
        Self {
            voisins,
            cotes: Default::default(),
            poussees: Default::default(),
            hauteur_max,
        }
    }

    fn cote(&self, k: usize) -> &CoteRange {
        self.cotes[k].get_or_init(|| {
            let cote = Cote::TOUS[k];
            let vus: Vec<(usize, Rect)> = (self.voisins.iter())
                .map(|&(r, c)| (r, cote.vue(c)))
                .collect();
            let mut ordre: Vec<(u64, usize)> = (vus.iter().enumerate())
                .map(|(i, v)| (cle(v.1.top), i))
                .collect();
            ordre.sort_unstable();
            CoteRange {
                colonne: colonne_de(&vus),
                vus,
                ordre,
            }
        })
    }

    /// **Ce que la boîte neuve recouvre de neuf, et le côté où chacun s'écarte** : seuls ceux dont
    /// le haut est entre le haut de `neuve` moins la plus haute des boîtes et son bas peuvent la
    /// chevaucher (le côté du bas voit les boîtes telles quelles).
    fn recouverts(&self, cadre: Rect, neuve: Rect) -> HashMap<usize, Cote> {
        let Some(bas) = self.cotes[0].get() else {
            return (self.voisins.iter().enumerate())
                .filter_map(|(i, v)| Some((i, cote_du_recouvert(cadre, neuve, v.1)?)))
                .collect();
        };
        let haut_de = |&(_, i): &(u64, usize)| bas.vus[i].1.top;
        let debut = (bas.ordre).partition_point(|v| haut_de(v) + self.hauteur_max <= neuve.top);
        let fin = (bas.ordre).partition_point(|v| haut_de(v) < neuve.bottom());
        (bas.ordre[debut..fin.max(debut)].iter())
            .filter_map(|&(_, i)| Some((i, cote_du_recouvert(cadre, neuve, self.voisins[i].1)?)))
            .collect()
    }

    /// **La loi de poussée** ([`super::cotes::pousser_les_voisins`]) sur ce niveau : le pousseur
    /// passe de `cadre` à `neuve` ; rend le rang de chaque voisin qui bouge et sa boîte neuve.
    pub(in crate::store) fn pousser(&self, cadre: Rect, neuve: Rect) -> Vec<(usize, Rect)> {
        let (haut, bas) = (cadre.top.max(neuve.top), cadre.bottom().min(neuve.bottom()));
        let bande = Rect::new(neuve.left, haut, neuve.width, (bas - haut).max(0.0));
        let confies = self.recouverts(cadre, neuve);
        let mut pousses: Vec<(usize, Rect)> = Vec::new();
        let mut place: HashMap<usize, usize> = HashMap::new();
        for (k, cote) in Cote::TOUS.into_iter().enumerate() {
            let pousseur = cote.vue(if cote.de_travers() { bande } else { neuve });
            let depart = cote.vue(cadre);
            if pousseur.bottom() <= depart.bottom() {
                continue;
            }
            let choix = |i: usize| confies.get(&i).map(|&c| c == cote);
            let fois = self.poussees[k].replace(self.poussees[k].get() + 1);
            if fois == 0 && self.cotes[k].get().is_none() {
                // La première poussée de ce côté : ne ranger que ce qui peut bouger.
                let vus: Vec<(usize, Rect)> = (self.voisins.iter())
                    .map(|&(r, c)| (r, cote.vue(c)))
                    .collect();
                let mut ordre: Vec<(u64, usize)> = (vus.iter().enumerate())
                    .filter(|(i, v)| choix(*i).unwrap_or(v.1.top >= depart.bottom()))
                    .map(|(i, v)| (cle(v.1.top), i))
                    .collect();
                ordre.sort_unstable();
                let ordre = ordre.into_iter().map(|(_, i)| i);
                let colonne = colonne_de(&vus);
                let (faits, _) = derouler(&vus, ordre, (depart, pousseur), &choix, colonne, true);
                garder(cote, faits, &mut pousses, &mut place);
                continue;
            }
            let range = self.cote(k);
            // Ce que la garantie confie à ce côté et qui commence au-dessus du bas de départ, par
            // haut croissant ; puis ce qui est entièrement dessous, sauf ce qu'elle confie ailleurs.
            let mut avant: Vec<(u64, usize)> = (confies.iter())
                .filter(|&(&i, &c)| c == cote && range.vus[i].1.top < depart.bottom())
                .map(|(&i, _)| (cle(range.vus[i].1.top), i))
                .collect();
            avant.sort_unstable();
            let debut =
                (range.ordre).partition_point(|&(_, i)| range.vus[i].1.top < depart.bottom());
            let dessous = (range.ordre[debut..].iter())
                .map(|&(_, i)| i)
                .filter(|&i| choix(i) != Some(false));
            let ordre = avant.into_iter().map(|(_, i)| i).chain(dessous);
            let (faits, _) = derouler(
                &range.vus,
                ordre,
                (depart, pousseur),
                &choix,
                range.colonne,
                true,
            );
            garder(cote, faits, &mut pousses, &mut place);
        }
        pousses
    }
}

/// Ce qu'un côté a poussé, rendu au tableau : un voisin déjà poussé d'un autre côté ne bouge que
/// sur l'axe de celui-ci.
fn garder(
    cote: Cote,
    faits: Vec<(usize, Rect)>,
    pousses: &mut Vec<(usize, Rect)>,
    place: &mut HashMap<usize, usize>,
) {
    for (rang, v) in faits {
        let n = cote.rendue(v);
        match place.get(&rang) {
            Some(&j) if cote.de_travers() => pousses[j].1.left = n.left,
            Some(&j) => pousses[j].1.top = n.top,
            None => {
                place.insert(rang, pousses.len());
                pousses.push((rang, n));
            }
        }
    }
}
