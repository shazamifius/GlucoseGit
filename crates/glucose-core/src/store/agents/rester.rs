//! **DEPLACER-4 — rester où l'on est ne bouge personne** (fiche 596).
//!
//! Une IA qui range redit la place de tout le monde, celle de ce qui ne bouge pas comprise. Or un tableau porte souvent un
//! désordre d'avant : le titre d'une très grande membrane monte de plusieurs centaines d'unités ([`crate::membrane_titre`]),
//! sur sa voisine ou dans la marge de sa mère. La place demandée passait alors pour prise, et `revue-code` descendait de 289
//! points avec tout ce qu'elle portait, parce qu'on lui avait demandé de rester là.
//!
//! **On ne juge que ce que l'appel change** : ce qu'un nœud recouvrait déjà ne le chasse pas de chez lui, et un cadre ne
//! grandit pas pour ce qui y débordait déjà autant. Celui qui grandit chez lui y reste : ses voisins neufs s'écartent.

use super::deplacer::Deplacement;
use super::place::{Maison, Place};
use super::Refus;
use crate::geometry::{Rect, RIEN};
use crate::membrane_space::MARGE_DE_MEMBRANE;
use crate::store::Store;
use std::collections::HashMap;

/// Ce que l'œil voit d'un nœud, son cadre, et la membrane qui le porte.
struct Vu {
    vue: Rect,
    cadre: Rect,
    chez: Option<String>,
    /// La minimisée dont le dedans le porte.
    monde: Option<String>,
}

/// **Le tableau d'avant l'appel.**
pub(super) struct Avant(HashMap<String, Vu>);

/// **Ce qu'un nœud faisait déjà d'où il part** : la surface qu'il recouvrait de chacun, d'où il part, et de combien il débordait
/// de sa membrane. Rien, pour un nœud neuf. « Davantage » se compte voisin par voisin : moins sur l'un ne paie pas plus sur un
/// autre.
#[derive(Default)]
pub(super) struct Deja {
    aires: HashMap<String, f64>,
    pub(super) ici: Option<(f64, f64)>,
    pub(super) debord: Option<[f64; 4]>,
}

impl Deja {
    pub(super) fn aire(&self, id: &str) -> f64 {
        self.aires.get(id).copied().unwrap_or(0.0)
    }

    /// Celui qui grandit sans bouger peut recouvrir davantage ce qu'il recouvrait : il est chez lui.
    fn chez_lui(mut self) -> Self {
        self.aires.values_mut().for_each(|a| *a = f64::INFINITY);
        self
    }
}

impl Avant {
    /// `vue` : ce que l'œil voit de lui, là où il est ; `m` : la membrane où il vivra, si elle est dite ; `monde` : la minimisée
    /// dont le dedans le portera. Dans une minimisée, une place se lit dans son cadre à elle : rien ne s'y compare au reste.
    pub(super) fn deja(
        &self,
        id: &str,
        vue: Rect,
        (m, monde): (Option<&str>, Option<&str>),
    ) -> Deja {
        let du_meme = |v: &&Vu| v.monde.as_deref() == monde;
        let Some(lui) = self.0.get(id).filter(du_meme) else {
            return Deja::default();
        };
        let commun = |(autre, v): (&String, &Vu)| {
            let aire = v.vue.commun(lui.vue);
            (autre != id && aire > 0.0).then(|| (autre.clone(), aire + RIEN))
        };
        Deja {
            aires: (self.0.iter().filter(|(_, v)| du_meme(v)).filter_map(commun)).collect(),
            ici: Some((vue.left, vue.top)),
            debord: m.and_then(|m| self.debords(id, m)),
        }
    }

    /// De combien il débordait de la marge de `m`, à gauche, en haut, à droite et en bas ; rien s'il vivait ailleurs.
    pub(super) fn debords(&self, id: &str, m: &str) -> Option<[f64; 4]> {
        let lui = self.0.get(id).filter(|v| v.chez.as_deref() == Some(m))?;
        Some(debords(lui.vue, self.0.get(m)?.cadre))
    }
}

/// De combien `vue` déborde de la marge de `cadre`, de chaque côté ; négatif, elle y tient.
fn debords(vue: Rect, cadre: Rect) -> [f64; 4] {
    [
        cadre.left + MARGE_DE_MEMBRANE - vue.left,
        cadre.top + MARGE_DE_MEMBRANE - vue.top,
        vue.right() + MARGE_DE_MEMBRANE - cadre.right(),
        vue.bottom() + MARGE_DE_MEMBRANE - cadre.bottom(),
    ]
}

/// `vue`, sans ce qu'elle débordait `deja` de ce cadre : ce qu'il a encore à tenir.
pub(super) fn sans_debord(vue: Rect, cadre: Rect, deja: [f64; 4]) -> Rect {
    let de_trop = debords(vue, cadre);
    let [g, h, d, b] = std::array::from_fn(|k| match de_trop[k] <= deja[k] + RIEN {
        true => de_trop[k].max(0.0),
        false => 0.0,
    });
    Rect::new(
        vue.left + g,
        vue.top + h,
        (vue.width - g - d).max(0.0),
        (vue.height - h - b).max(0.0),
    )
}

impl Store {
    pub(super) fn avant_l_appel(&self, board_id: &str) -> Result<Avant, Refus> {
        let cadres = self.cadres(board_id)?;
        let vu = |r: super::reperes::Repere<'_>| {
            let vu = Vu {
                vue: r.vue(),
                cadre: r.boite,
                chez: r.membrane.map(str::to_string),
                monde: cadres.membrane(cadres.du_rang(r.rang)).map(str::to_string),
            };
            (r.id.to_string(), vu)
        };
        Ok(Avant(self.reperes(board_id)?.into_iter().map(vu).collect()))
    }

    /// **Il grandit là où il est, et il y reste** : ses voisins neufs s'écartent, sa membrane le suit. Le nœud, premier de
    /// `bougent`, est la sélection. Aucune réponse s'il part, ou si une photo verrouillée est sur son chemin : sa place se cherche.
    pub(super) fn grandir_chez_lui(
        &mut self,
        board_id: &str,
        (v, avant): (&Deplacement<'_>, &Avant),
        bougent: &[&str],
    ) -> Result<Option<Place>, Refus> {
        let la = self.boite_a_deplacer(board_id, v.id)?;
        let ici = la.est_en(v.ou.unwrap_or((la.left, la.top)));
        let chez = self.maison_de(board_id, v.id);
        if !ici || v.dans.is_some_and(|m| chez.as_deref() != Some(m)) {
            return Ok(None);
        }
        if v.dans.is_none() && v.ou.is_some() {
            self.rattacher_la_selection(board_id);
            if self.maison_de(board_id, v.id) != chez {
                return Ok(None);
            }
        }
        let vue = self.boite_et_titre(board_id, v.id)?;
        let monde = self.minimisee_autour(board_id, v.id)?;
        let ou = (chez.as_deref(), monde.as_deref());
        let deja = avant.deja(v.id, vue, ou).chez_lui();
        let maison = chez.as_deref().map_or(Maison::Aucune, Maison::Dite);
        if !self.tient_la(board_id, vue, maison, (bougent, &deja))? {
            let etait = avant.0.get(v.id).map_or(la, |a| a.cadre);
            self.ecarter_ce_qu_il_recouvre(board_id, v.id, (etait.width, etait.height));
            // Une photo verrouillée ne s'écarte pas : c'est lui qui cherche une place.
            if !self.tient_la(board_id, vue, maison, (bougent, &deja))? {
                return Ok(None);
            }
        }
        if let Some(m) = &chez {
            let tenue = self.sans_son_debord(board_id, (v.id, vue), m, avant);
            self.agrandir_la_membrane_pour(board_id, m, tenue)?;
        }
        Ok(Some(Place {
            x: la.left,
            y: la.top,
            libre: true,
        }))
    }

    /// **Il vient de grandir là où il est** : les voisins qu'il recouvre de neuf s'écartent, et sa membrane le suit. `etait` : sa
    /// taille d'avant. Ce qu'il recouvrait déjà ne bouge pas (la loi de poussée, [`Store::pousser_en_ecrivant`]).
    pub fn ecarter_ce_qu_il_recouvre(&mut self, board_id: &str, id: &str, etait: (f64, f64)) {
        if let Ok(la) = self.boite_d_un_noeud(board_id, id) {
            let avant = Rect::new(la.left, la.top, etait.0, etait.1);
            self.pousser_en_ecrivant(board_id, &mut vec![(id.to_string(), avant)], id);
        }
    }

    /// `vue`, sans ce dont elle débordait déjà de la membrane `m` : ce que son cadre a encore à tenir.
    pub(super) fn sans_son_debord(
        &self,
        board_id: &str,
        (id, vue): (&str, Rect),
        m: &str,
        avant: &Avant,
    ) -> Rect {
        match (avant.debords(id, m), self.boite_d_un_noeud(board_id, m)) {
            (Some(deja), Ok(cadre)) => sans_debord(vue, cadre, deja),
            _ => vue,
        }
    }

    /// **Le cadre `voulue` d'une membrane qui reste où elle est**, agrandi pour ce qu'il ne tiendrait plus
    /// ([`cadre_tenu`](Self::cadre_tenu)) — jamais pour ce qui en débordait déjà : sa seule hauteur demandée ne fait pas monter
    /// son bord du haut.
    pub fn cadre_tenu_sur_place(
        &self,
        board_id: &str,
        membrane: &str,
        voulue: Rect,
    ) -> Result<Rect, Refus> {
        let Ok(cadre) = self.boite_d_un_noeud(board_id, membrane) else {
            return self.cadre_tenu(board_id, membrane, voulue);
        };
        if self.est_minimisee(board_id, membrane) {
            return Ok(voulue);
        }
        let tenus = (self.reperes(board_id)?.into_iter())
            .filter(|d| d.membrane == Some(membrane))
            .map(|d| sans_debord(d.vue(), voulue, debords(d.vue(), cadre)));
        Ok(tenus.fold(voulue, |c, vue| c.union(Store::cadre_autour(vue))))
    }
}

#[cfg(test)]
#[path = "rester_tests.rs"]
mod tests;
