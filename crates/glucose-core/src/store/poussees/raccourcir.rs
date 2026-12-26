//! **Raccourcir à la poignée, c'est rejouer la même poussée de moins loin** : le tirage part des places d'avant
//! la poussée, et non de celles d'aujourd'hui. La loi de l'écriture fait le reste — ce qui ne doit plus être
//! poussé revient, le reste avance de moins.

use super::super::Store;
use super::vue::Vue;
use super::Tableau;
use crate::geometry::Rect;
use crate::monde::meme_boite;
use std::collections::HashSet;

impl Store {
    /// **D'où ce nœud a poussé**, au moment où sa main prend la poignée : sa boîte d'alors, et la place d'avant de
    /// chacun de ceux qu'il tient encore, membranes grandies comprises. Vide s'il n'a rien poussé, ou si l'une de
    /// ces places a été prise depuis, ou si l'on a posé quelqu'un sur lui : le tirage part alors d'aujourd'hui.
    pub fn origines_de_la_poussee(&self, board_id: &str, id: &str) -> Vec<(String, Rect)> {
        let rien = Vec::new;
        let Some(table) = self.poussees.tableaux.get(board_id) else {
            return rien();
        };
        let Some(b) = self.project.boards.iter().find(|b| b.id == board_id) else {
            return rien();
        };
        if !table.pousses.contains_key(id) {
            return rien();
        }
        let vue = Vue::de(b);
        let tenus = tenus(&vue, table, id);
        let Some(premier) = tenus
            .iter()
            .filter(|t| t.pousseur == id)
            .min_by_key(|t| t.depuis)
        else {
            return rien();
        };
        if (tenus.iter()).any(|t| prise(&vue, table, &tenus, t) || couvert(&vue, &tenus, t)) {
            return rien();
        }
        let mut origines = vec![(id.to_string(), premier.pousseur_avant)];
        origines.extend(
            tenus
                .iter()
                .map(|t| (vue.noeuds[t.rang].id.to_string(), t.avant)),
        );
        origines
    }
}

/// Un nœud qu'un autre tient là où il l'a poussé.
struct Tenu<'a> {
    rang: usize,
    avant: Rect,
    depuis: u64,
    pousseur: &'a str,
    pousseur_avant: Rect,
}

/// Ceux que `id` tient, puis ceux que tient chaque membrane qu'il a fait grandir.
fn tenus<'a>(vue: &Vue<'_>, table: &'a Tableau, id: &'a str) -> Vec<Tenu<'a>> {
    let (mut tenus, mut vus, mut a_voir) = (Vec::new(), HashSet::new(), vec![id]);
    while let Some(pousseur) = a_voir.pop() {
        let Some(la) = vue.rang(pousseur).map(|r| vue.noeuds[r].boite) else {
            continue;
        };
        for qui in table.pousses.get(pousseur).into_iter().flatten() {
            let Some(rang) = vue.rang(qui).filter(|r| !vue.noeuds[*r].mur) else {
                continue;
            };
            let n = &vue.noeuds[rang];
            let lien = (table.lien(qui, (n.boite, n.membrane), u64::MAX))
                .filter(|l| l.pousseur == pousseur && meme_boite(l.pousseur_apres, la));
            let Some(l) = lien.filter(|_| vus.insert(rang)) else {
                continue;
            };
            if n.marge.is_some() {
                a_voir.push(qui);
            }
            tenus.push(Tenu {
                rang,
                avant: l.avant,
                depuis: l.depuis,
                pousseur,
                pousseur_avant: l.pousseur_avant,
            });
        }
    }
    tenus
}

/// La place d'avant de celui-ci est-elle à un autre, arrivé depuis ?
fn prise(vue: &Vue<'_>, table: &Tableau, tenus: &[Tenu<'_>], t: &Tenu<'_>) -> bool {
    let moi = &vue.noeuds[t.rang];
    (vue.noeuds.iter().enumerate()).any(|(r, n)| {
        n.membrane == moi.membrane
            && n.boite.overlaps(t.avant)
            && r != t.rang
            && n.id != t.pousseur
            && tenus.iter().all(|autre| autre.rang != r)
            && table.arrive(n) > Some(t.depuis)
    })
}

/// **Quelqu'un est-il posé sur la place que son pousseur a gagnée** ? Reparti de moins loin, il l'écarterait, quand une main
/// l'a mis là exprès.
fn couvert(vue: &Vue<'_>, tenus: &[Tenu<'_>], t: &Tenu<'_>) -> bool {
    let Some(rang) = vue.rang(t.pousseur) else {
        return false;
    };
    let lui = &vue.noeuds[rang];
    (vue.noeuds.iter().enumerate()).any(|(r, n)| {
        n.membrane == lui.membrane
            && r != rang
            && n.boite.overlaps(lui.boite)
            && !n.boite.overlaps(t.pousseur_avant)
            && tenus.iter().all(|autre| autre.rang != r)
    })
}
