//! **Les règles du retour**, sur les boîtes d'un même niveau, sans document :
//!
//! 1. chacun revient à sa place d'avant ;
//! 2. **ce qu'on a posé contre un poussé le suit**, du même pas — sauf contre un nœud resté là aussi, et
//!    sauf s'il devait en doubler un autre ;
//! 3. **une place prise repousse, elle ne retient pas** : l'obstacle écarte ceux qui reviennent comme le
//!    pousseur le faisait. Retenir un seul nœud d'une colonne la mélangerait ;
//! 4. **personne ne finit plus loin qu'il n'est** : repoussé au-delà, il reste où il est, et n'en bouge plus. Repoussé vers le
//!    haut, par le titre d'une membrane, de même : on ne va que vers le bas, donc on finit toujours.

use super::super::pousser::voisins_pousses;
use super::super::zones::ECART;
use super::vue::Noeud;
use crate::geometry::Rect;
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};

/// Un nœud du niveau, vu par les règles.
#[derive(Debug, Clone, Copy)]
pub(super) struct Place<'a> {
    pub(super) noeud: Noeud<'a>,
    /// Où il reviendrait, et depuis quel geste il en est parti ; rien pour qui reste.
    pub(super) origine: Option<(Rect, u64)>,
    /// Le dernier geste qui l'a mis là où il est.
    pub(super) depuis: Option<u64>,
    /// Sa main, et non une poussée, l'y a mis : il peut en suivre un autre.
    pub(super) pose: bool,
}

/// **Un nœud rendu** : son rang dans le niveau, où il va, et l'obstacle qui l'a repoussé en chemin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Rendu {
    pub(super) rang: usize,
    pub(super) vers: Rect,
    pub(super) obstacle: Option<usize>,
}

/// Ceux qui bougent, et où ils vont ; `depuis` manque à un suivant : il n'a jamais été là où il va.
#[derive(Clone, Copy)]
struct But {
    vers: Rect,
    depuis: Option<u64>,
}

/// **Où chacun finit.** Vide si rien ne doit bouger.
pub(super) fn rendre(places: &[Place<'_>]) -> Vec<Rendu> {
    let ici = Rangees::new(places.iter().map(|p| p.noeud.boite).collect());
    let mut refuses = vec![false; places.len()];
    loop {
        let buts = suivre(places, &ici, &refuses);
        let trop: Vec<usize> = mal_places(places, &buts);
        if trop.is_empty() {
            return repousser(places, &buts).unwrap_or_default();
        }
        trop.into_iter().for_each(|m| refuses[m] = true);
    }
}

/// L'espace entre deux boîtes qui se font face, au plus [`ECART`] ; un coin ne fait face à rien.
fn face(a: Rect, b: Rect) -> Option<f64> {
    let x = (a.left - b.right()).max(b.left - a.right());
    let y = (a.top - b.bottom()).max(b.top - a.bottom());
    let trou = x.max(y);
    (x.min(y) < 0.0 && (0.0..=ECART).contains(&trou)).then_some(trou)
}

/// Une clé qui range les nombres comme eux.
fn cle(v: f64) -> u64 {
    let bits = v.to_bits();
    if v.is_sign_negative() {
        !bits
    } else {
        bits | (1 << 63)
    }
}

/// **Qui revient, et qui le suit** : de proche en proche, le plus serré d'abord.
fn suivre(places: &[Place<'_>], ici: &Rangees, refuses: &[bool]) -> Vec<Option<But>> {
    let mut buts: Vec<Option<But>> = (places.iter())
        .map(|p| {
            p.origine.map(|(vers, depuis)| But {
                vers,
                depuis: Some(depuis),
            })
        })
        .collect();
    // Le départ du premier de la file, pour savoir ce qui a été posé contre lui depuis.
    let mut partis: Vec<u64> = places
        .iter()
        .map(|p| p.origine.map_or(0, |o| o.1))
        .collect();
    let mut file = BinaryHeap::new();
    let contre = |k: usize, file: &mut BinaryHeap<Reverse<(u64, usize, usize)>>| {
        ici.pres_de(places[k].noeud.boite, ECART, |m| {
            let suivable = places[m].pose && places[m].origine.is_none() && !refuses[m];
            if !suivable || places[m].noeud.mur {
                return;
            }
            if let Some(trou) = face(places[m].noeud.boite, places[k].noeud.boite) {
                file.push(Reverse((cle(trou), m, k)));
            }
        });
    };
    (0..places.len())
        .filter(|&k| places[k].origine.is_some())
        .for_each(|k| contre(k, &mut file));
    while let Some(Reverse((_, m, k))) = file.pop() {
        let posee_depuis = |n: usize| places[n].pose && places[n].depuis > Some(partis[k]);
        if buts[m].is_some() || !posee_depuis(m) || reste_contre(places, ici, m, &posee_depuis) {
            continue;
        }
        let Some(but) = buts[k] else { continue };
        let (la, moi) = (places[k].noeud.boite, places[m].noeud.boite);
        buts[m] = Some(But {
            vers: Rect {
                left: moi.left + (but.vers.left - la.left),
                top: moi.top + (but.vers.top - la.top),
                ..moi
            },
            depuis: None,
        });
        partis[m] = partis[k];
        contre(m, &mut file);
    }
    buts
}

/// `m` est-il aussi contre un nœud qui n'a pas bougé depuis ? Celui-là gagne : `m` reste avec lui.
fn reste_contre(
    places: &[Place<'_>],
    ici: &Rangees,
    m: usize,
    posee_depuis: &impl Fn(usize) -> bool,
) -> bool {
    let boite = places[m].noeud.boite;
    let mut reste = false;
    ici.pres_de(boite, ECART, |k| {
        reste |= k != m
            && places[k].origine.is_none()
            && !posee_depuis(k)
            && face(boite, places[k].noeud.boite).is_some();
    });
    reste
}

/// Les suivants qui arriveraient sur un autre nœud qui bouge, ou qui en doubleraient un.
fn mal_places(places: &[Place<'_>], buts: &[Option<But>]) -> Vec<usize> {
    let mouvants: Vec<(usize, But)> = (buts.iter().enumerate())
        .filter_map(|(i, b)| Some((i, (*b)?)))
        .collect();
    let colonne = |a: Rect, b: Rect| a.left < b.right() && b.left < a.right();
    let mal = |m: usize, but: But| {
        mouvants.iter().any(|&(k, autre)| {
            let (moi, lui) = (places[m].noeud.boite, places[k].noeud.boite);
            let double = colonne(moi, lui)
                && colonne(but.vers, autre.vers)
                && (moi.top - lui.top) * (but.vers.top - autre.vers.top) < 0.0;
            k != m && (autre.vers.overlaps(but.vers) || double)
        })
    };
    (mouvants.iter())
        .filter(|&&(m, but)| but.depuis.is_none() && mal(m, but))
        .map(|&(m, _)| m)
        .collect()
}

/// **Une place prise repousse** : chaque obstacle, le plus haut d'abord, écarte par la loi de l'écriture ceux
/// qu'il recouvre, comme s'il venait de grandir là, et jamais plus loin qu'ils ne sont. `None` si la loi ne sait pas.
///
/// **Cela finit** : chacun ne fait que descendre, jusqu'à sa place d'aujourd'hui, où il reste. Sans cela, un titre qui repousse
/// vers le haut et un obstacle vers le bas se le renvoyaient sans fin, et Glucose se figeait.
fn repousser(places: &[Place<'_>], buts: &[Option<But>]) -> Option<Vec<Rendu>> {
    let fixes: Vec<usize> = (0..places.len()).filter(|&i| buts[i].is_none()).collect();
    let obstacles = Rangees::new(fixes.iter().map(|&i| places[i].noeud.encre()).collect());
    let mouvants: Vec<usize> = (0..places.len()).filter(|&i| buts[i].is_some()).collect();
    let mut noeuds: Vec<Noeud<'_>> = (mouvants.iter())
        .filter_map(|&i| {
            let boite = buts[i]?.vers;
            Some(Noeud {
                boite,
                ..places[i].noeud
            })
        })
        .collect();
    // Deux nœuds déjà l'un sur l'autre avant la poussée n'ont pas à s'écarter au retour.
    let depuis: Vec<Option<u64>> = (mouvants.iter())
        .map(|&i| buts[i].and_then(|b| b.depuis))
        .collect();
    let arrive_depuis = |f: usize, j: usize| depuis[j].is_none() || places[f].depuis > depuis[j];
    let mut par: Vec<Option<usize>> = vec![None; mouvants.len()];
    let mut a_voir: Vec<usize> = (0..mouvants.len()).collect();
    let mut prises: BTreeSet<(u64, usize)> = BTreeSet::new();
    loop {
        for j in a_voir.drain(..) {
            let encre = noeuds[j].encre();
            obstacles.pres_de(encre, 0.0, |r| {
                if obstacles.boites[r].overlaps(encre) && arrive_depuis(fixes[r], j) {
                    prises.insert((cle(obstacles.boites[r].top), fixes[r]));
                }
            });
        }
        let Some((_, f)) = prises.pop_first() else {
            break;
        };
        let bouges = ecarter(places[f].noeud, &noeuds, |j| arrive_depuis(f, j))?;
        for (j, boite) in bouges {
            let ici = places[mouvants[j]].noeud.boite;
            let reste = boite.top > ici.top || boite.top < noeuds[j].boite.top;
            let boite = if reste { ici } else { boite };
            par[j] = Some(f);
            if boite != noeuds[j].boite {
                noeuds[j].boite = boite;
                a_voir.push(j);
            }
        }
    }
    let fin: Vec<Rendu> = (mouvants.iter().zip(&noeuds).zip(&par))
        .map(|((&rang, n), &obstacle)| Rendu {
            rang,
            vers: n.boite,
            obstacle,
        })
        .collect();
    tient(places, buts, &fin).then_some(fin)
}

/// L'obstacle écarte les nœuds qu'il recouvre, et eux ceux qu'ils rencontrent. `None` si la loi ne sait pas
/// les écarter.
fn ecarter(
    obstacle: Noeud<'_>,
    noeuds: &[Noeud<'_>],
    arrive_depuis: impl Fn(usize) -> bool,
) -> Option<Vec<(usize, Rect)>> {
    let plein = obstacle.encre();
    let concernes: Vec<usize> = (0..noeuds.len())
        .filter(|&j| arrive_depuis(j) || !noeuds[j].encre().overlaps(plein))
        .collect();
    if !(concernes.iter()).any(|&j| noeuds[j].encre().overlaps(plein)) {
        return Some(Vec::new());
    }
    let plat = Rect {
        height: 0.0,
        ..obstacle.boite
    };
    let mut niveau = vec![Noeud {
        boite: plat,
        ..obstacle
    }];
    niveau.extend(concernes.iter().map(|&j| noeuds[j]));
    let bouges: Vec<(usize, Rect)> = (voisins_pousses(&niveau, obstacle.id, obstacle.boite)
        .into_iter())
    .map(|(r, boite)| (concernes[r - 1], boite))
    .collect();
    (!bouges.is_empty()).then_some(bouges)
}

/// **Le dernier regard** : ceux qui bougent n'en recouvrent aucun autre qu'ils ne recouvraient pas, aujourd'hui ou avant la
/// poussée.
fn tient(places: &[Place<'_>], buts: &[Option<But>], fin: &[Rendu]) -> bool {
    let arrivees = Rangees::new(fin.iter().map(|r| r.vers).collect());
    // Là d'où la poussée l'a pris ; rien pour un suivant, qui n'a jamais été là où il va.
    let origine = |r: &Rendu| buts[r.rang].filter(|b| b.depuis.is_some()).map(|b| b.vers);
    (fin.iter().enumerate()).all(|(i, r)| {
        let mut libre = true;
        arrivees.pres_de(r.vers, 0.0, |j| {
            let autre = &fin[j];
            let deja = places[r.rang]
                .noeud
                .boite
                .overlaps(places[autre.rang].noeud.boite)
                || (origine(r).zip(origine(autre))).is_some_and(|(a, b)| a.overlaps(b));
            libre &= j == i || deja || !r.vers.overlaps(autre.vers);
        });
        libre
    })
}

/// **Des boîtes rangées par leur haut** : qui est près d'une autre, sans les lire toutes.
struct Rangees {
    boites: Vec<Rect>,
    /// `(haut, rang)`, et le plus bas des bas de toutes celles d'avant.
    ordre: Vec<(f64, usize)>,
    bas: Vec<f64>,
}

impl Rangees {
    fn new(boites: Vec<Rect>) -> Self {
        let mut ordre: Vec<(f64, usize)> = (boites.iter().enumerate())
            .map(|(i, b)| (b.top, i))
            .collect();
        ordre.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut plus_bas = f64::NEG_INFINITY;
        let bas = (ordre.iter())
            .map(|&(_, i)| {
                plus_bas = plus_bas.max(boites[i].bottom());
                plus_bas
            })
            .collect();
        Self { boites, ordre, bas }
    }

    /// Chaque boîte à `marge` ou moins de celle-ci, bords compris.
    fn pres_de(&self, r: Rect, marge: f64, mut f: impl FnMut(usize)) {
        let fin = (self.ordre).partition_point(|&(haut, _)| haut <= r.bottom() + marge);
        for k in (0..fin).rev() {
            if self.bas[k] < r.top - marge {
                break;
            }
            let (_, i) = self.ordre[k];
            let b = self.boites[i];
            let large = b.left <= r.right() + marge && r.left <= b.right() + marge;
            if large && b.bottom() >= r.top - marge {
                f(i);
            }
        }
    }
}

#[cfg(test)]
#[path = "regles_tests.rs"]
mod tests;
