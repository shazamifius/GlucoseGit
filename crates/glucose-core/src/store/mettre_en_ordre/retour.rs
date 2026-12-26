//! **Revenir d'un rangement quand d'autres ont écrit depuis** (REVENIR-2, fiche 595) : un geste neuf, jamais un geste défait au
//! milieu de la pile.
//!
//! Chaque nœud que personne n'a posé ailleurs depuis reprend sa place d'avant ; les autres restent où on les a mis, et suivent
//! la membrane qui les porte. **Poussé n'est pas posé** : une IA qui allonge un texte fait descendre ses voisins, et ceux-là
//! reviennent. Les flèches suivent les nœuds qu'elles tiennent ; celles que le rangement a retournées se retournent.
//!
//! **Rien ne se recouvre de neuf, et ce qu'une main a posé ne bouge pas** (fiche 596). Une note qu'une IA a posée là où un nœud
//! revient glisse à la place libre la plus proche (PLACE-1). Si une main l'a posée, c'est le nœud qui revient qui prend cette
//! place. Un texte qui a grandi pousse, sauf elle ; et une membrane tient ce qu'elle porte.
//!
//! **Dans le doute, c'est une main** : la pile dit qu'un nœud a été déplacé, pas par qui. Ne s'écarte que ce qu'une IA a fait
//! naître, et que rien n'a déplacé depuis.
//!
//! Un cadre agrandi exprès garde ce qu'on lui a ajouté, autour de sa taille d'avant.

use super::arbre::{Arbre, Noeud, Sorte};
use super::depuis::Marges;
use super::{EnOrdre, SUR_PLACE};
use crate::geometry::{Rect, RIEN};
use crate::store::journal::{Etiquette, Placeur};
use crate::store::Store;
use crate::types::{Annotation, Board};
use std::collections::{BTreeSet, HashMap, HashSet};

/// Un nœud, de part et d'autre d'un rangement.
#[derive(Debug, Clone, PartialEq)]
struct Passage {
    avant: Rect,
    apres: Rect,
    dans: Option<String>,
    sorte: Sorte,
}

/// **Ce qu'un rangement a fait**, lu sur le tableau et non dans son calcul : ce qu'il a poussé y est aussi.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fait {
    tableau: String,
    /// Tous les nœuds, même ceux qui n'ont pas bougé : un nœud absent d'ici a été posé depuis.
    noeuds: HashMap<String, Passage>,
    /// Les flèches retournées, et ce que leurs bouts tiennent depuis.
    retournees: Vec<(String, Bouts)>,
    en_fil: Vec<String>,
}

type Bouts = [Option<String>; 2];

impl Fait {
    /// Le tableau où ce rangement s'est fait.
    pub fn tableau(&self) -> &str {
        &self.tableau
    }
}

/// **Ce que le retour a donné.**
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Retour {
    /// Les nœuds revenus à leur place d'avant.
    pub revenus: usize,
    /// Ceux que le rangement avait déplacés, et qu'on a mis ailleurs depuis : ils y restent.
    pub laisses: usize,
    /// Ceux qu'une IA avait posés, et qui se sont écartés parce qu'un nœud revenait là.
    pub ecartes: usize,
    /// Ceux qui reviennent à côté de leur place d'avant : une main y a posé autre chose, ou un texte y a grandi.
    pub a_cote: usize,
    /// Les nœuds de fil revenus : ce qu'un écrit retient, pour que « Ranger » les reprenne.
    pub en_fil: Vec<String>,
}

/// Le retour, calculé : rien n'a encore bougé.
#[derive(Default)]
struct Plan {
    ordre: EnOrdre,
    /// Les textes et les cadres qui reviennent plus grands qu'ils n'étaient, et leur boîte d'avant.
    grandis: Vec<(String, Rect)>,
    /// Ce qui ne revient pas, sans ce qu'il porte.
    restent: Vec<String>,
    /// Les nœuds qui reprennent leur place, et cette place.
    reviennent: Vec<(String, Rect)>,
    retour: Retour,
}

impl Store {
    /// [`appliquer_l_ordre`](Self::appliquer_l_ordre), et de quoi en revenir. Rien si le tableau a changé pendant le calcul.
    pub fn appliquer_l_ordre_a_revenir(&mut self, board_id: &str, ordre: &EnOrdre) -> Option<Fait> {
        let avant: HashMap<String, Rect> = (Arbre::de(self.board(board_id)?).noeuds.iter())
            .map(|n| (n.id.to_string(), n.boite))
            .collect();
        if !self.appliquer_l_ordre(board_id, ordre) {
            return None;
        }
        let b = self.board(board_id)?;
        let arbre = Arbre::de(b);
        let passage = |n: &Noeud<'_>| Passage {
            avant: avant.get(n.id).copied().unwrap_or(n.boite),
            apres: n.boite,
            dans: chez(&arbre, n).map(str::to_string),
            sorte: n.sorte,
        };
        let retournees = (b.annotations.iter())
            .filter(|a| ordre.retournees.iter().any(|r| r == a.id()))
            .filter_map(|a| Some((a.id().to_string(), bouts(a)?)))
            .collect();
        Some(Fait {
            tableau: b.id.clone(),
            noeuds: (arbre.noeuds.iter())
                .map(|n| (n.id.to_string(), passage(n)))
                .collect(),
            retournees,
            en_fil: ordre.en_fil.clone(),
        })
    }

    /// **Revient de ce rangement en un geste neuf**, qu'un seul `Ctrl+Z` défait. `rang` : celui du rangement dans la pile
    /// ([`Store::rang_d_annulation`]). Rien si son tableau n'est plus là.
    pub fn revenir_d_un_ordre(&mut self, fait: &Fait, rang: u64) -> Option<Retour> {
        let b = self.board(&fait.tableau)?;
        let arbre = Arbre::de(b);
        let expres = self.poses_expres(rang, deplaces(&arbre, fait));
        let agrandis = self.cadres_agrandis(rang, cadres_changes(&arbre, fait));
        let mut plan = calculer_le_retour(b, fait, (&expres, &agrandis));
        let tenus = self.tenus(&plan.restent, fait, rang);
        let deja: Vec<HashSet<String>> = (plan.restent.iter())
            .map(|id| recouvre(&arbre, id))
            .collect();
        let choix = (
            self.selected_image_ids.clone(),
            self.selected_annotation_ids.clone(),
            self.selected_folder_ids.clone(),
        );
        if !self.ecrire_l_ordre(&fait.tableau, &plan.ordre)? {
            return Some(plan.retour);
        }
        for (id, avant) in &plan.grandis {
            let mut origines = vec![(id.clone(), *avant)];
            self.pousser_autour(&fait.tableau, &mut origines, id, &tenus);
        }
        plan.retour.ecartes = self.faire_place(&fait.tableau, &plan.restent, (&deja, &tenus));
        self.compter_les_retours(&fait.tableau, &mut plan);
        (
            self.selected_image_ids,
            self.selected_annotation_ids,
            self.selected_folder_ids,
        ) = choix;
        self.end_live_edit_etiquete(Etiquette::Place(Placeur::Revenir));
        Some(plan.retour)
    }

    /// **Parmi ceux qui restent, ce qu'une main a posé**, ou peut-être : tout, sauf ce qu'une IA a fait naître depuis et que
    /// rien n'a déplacé.
    fn tenus(&self, restent: &[String], fait: &Fait, rang: u64) -> HashSet<String> {
        let nes_d_une_ia =
            |id: &&String| !fait.noeuds.contains_key(*id) && self.journal.des_agents.contains(*id);
        let nes: Vec<String> = restent.iter().filter(nes_d_une_ia).cloned().collect();
        let deplaces = self.poses_expres(rang, nes.clone());
        let s_ecartent: HashSet<String> = (nes.into_iter())
            .filter(|id| !deplaces.contains(id))
            .collect();
        (restent.iter().filter(|id| !s_ecartent.contains(*id)))
            .cloned()
            .collect()
    }

    /// **Plus rien ne se recouvre de neuf** : `deja` dit ce que chaque nœud de `restent` recouvrait avant. Rend combien d'entre
    /// eux se sont écartés. Un cadre qui grandit autour d'un nœud écarté peut en recouvrir un autre : on regarde encore.
    fn faire_place(
        &mut self,
        board_id: &str,
        restent: &[String],
        (deja, tenus): (&[HashSet<String>], &HashSet<String>),
    ) -> usize {
        let mut ecartes: BTreeSet<String> = BTreeSet::new();
        for tour in 0..restent.len() + 2 {
            let mut a_bouge = false;
            for id in self.qui_s_ecarte(board_id, restent, (deja, tenus)) {
                // Une place libre l'est pour tous : celui qui s'écarte n'en couvre pas un autre.
                if self.ecarter(board_id, &id) {
                    a_bouge = true;
                    ecartes.insert(id);
                }
            }
            let portes: Vec<&String> = restent.iter().chain(&ecartes).collect();
            self.tenir_les_cadres(board_id, &portes, tenus);
            if !a_bouge && tour > 0 {
                break;
            }
        }
        restent.iter().filter(|id| ecartes.contains(*id)).count()
    }

    /// Sous un nœud que rien ne tient, c'est lui qui s'écarte ; sur un nœud tenu, c'est ce qui le recouvre.
    fn qui_s_ecarte(
        &self,
        board_id: &str,
        restent: &[String],
        (deja, tenus): (&[HashSet<String>], &HashSet<String>),
    ) -> BTreeSet<String> {
        let Some(b) = self.board(board_id) else {
            return BTreeSet::new();
        };
        let arbre = Arbre::de(b);
        let mut s_ecartent = BTreeSet::new();
        for (id, deja) in restent.iter().zip(deja) {
            let neufs = recouvre(&arbre, id);
            let mut neufs = neufs.difference(deja).peekable();
            if tenus.contains(id) {
                s_ecartent.extend(neufs.filter(|n| !tenus.contains(*n)).cloned());
            } else if neufs.peek().is_some() {
                s_ecartent.insert(id.clone());
            }
        }
        s_ecartent
    }

    /// Tout est posé : qui est à sa place d'avant, qui est à côté. Un cadre qui a grandi autour d'elle y est.
    fn compter_les_retours(&self, board_id: &str, plan: &mut Plan) {
        let Some(b) = self.board(board_id) else {
            return;
        };
        let arbre = Arbre::de(b);
        let y_est = |(id, voulue): &&(String, Rect)| {
            arbre.rang(id).is_some_and(|i| {
                let n = &arbre.noeuds[i];
                match n.sorte.porte() {
                    true => tient(*voulue, n.boite),
                    false => tient(
                        Rect {
                            width: 0.0,
                            height: 0.0,
                            ..n.boite
                        },
                        Rect {
                            width: 0.0,
                            height: 0.0,
                            ..*voulue
                        },
                    ),
                }
            })
        };
        plan.retour.revenus = plan.reviennent.iter().filter(y_est).count();
        plan.retour.a_cote = plan.reviennent.len() - plan.retour.revenus;
    }

    /// Chaque membrane qui porte un de ces nœuds grandit jusqu'à lui, et pousse ses voisines : la plus profonde d'abord.
    fn tenir_les_cadres(&mut self, board_id: &str, portes: &[&String], tenus: &HashSet<String>) {
        let Some(b) = self.board(board_id) else {
            return;
        };
        let arbre = Arbre::de(b);
        let mut membranes: Vec<(usize, String)> = (portes.iter())
            .filter_map(|id| arbre.noeuds[arbre.rang(id)?].parent)
            .map(|m| (arbre.porteurs(m).count(), arbre.noeuds[m].id.to_string()))
            .collect();
        membranes.sort_unstable_by(|a, b| b.cmp(a));
        membranes.dedup();
        for (_, m) in membranes {
            let Some(cadre) = (self.project.annotation(board_id, &m)).map(Annotation::bounds)
            else {
                continue;
            };
            let Ok(neuf) = self.cadre_tenu(board_id, &m, cadre) else {
                continue;
            };
            if neuf == cadre {
                continue;
            }
            self.update_annotation(board_id, &m, |a| {
                if let Annotation::Membrane {
                    x,
                    y,
                    width,
                    height,
                    ..
                } = a
                {
                    (*x, *y, *width, *height) = (neuf.left, neuf.top, neuf.width, neuf.height);
                }
            });
            self.pousser_autour(board_id, &mut vec![(m.clone(), cadre)], &m, tenus);
        }
    }
}

fn chez<'a>(arbre: &Arbre<'a>, n: &Noeud<'a>) -> Option<&'a str> {
    n.parent.map(|p| arbre.noeuds[p].id)
}

fn bouts(a: &Annotation) -> Option<Bouts> {
    match a {
        Annotation::Arrow {
            source_id,
            target_id,
            ..
        } => Some([source_id.clone(), target_id.clone()]),
        _ => None,
    }
}

/// Les voisins que ce nœud recouvre, dans la même membrane.
fn recouvre(arbre: &Arbre<'_>, id: &str) -> HashSet<String> {
    let Some(i) = arbre.rang(id) else {
        return HashSet::new();
    };
    let lui = arbre.encre(i);
    (arbre.niveau(arbre.noeuds[i].parent).iter())
        .filter(|j| **j != i && arbre.encre(**j).overlaps(lui))
        .map(|j| arbre.noeuds[*j].id.to_string())
        .collect()
}

/// `r` est dans `dans`, à l'arrondi près.
fn tient(r: Rect, dans: Rect) -> bool {
    Rect::new(
        dans.left - RIEN,
        dans.top - RIEN,
        dans.width + 2.0 * RIEN,
        dans.height + 2.0 * RIEN,
    )
    .contains_rect(r)
}

/// Les membranes dont le cadre n'a plus la taille que le rangement lui a donnée, et ce que chacune porte. Une étirée n'a pas de
/// cadre à elle : il suit son contenu.
fn cadres_changes(arbre: &Arbre<'_>, fait: &Fait) -> Vec<(String, HashSet<String>)> {
    let change = |n: &&Noeud<'_>| {
        let taille = |r: Rect| (r.width, r.height);
        let passage = fait.noeuds.get(n.id);
        n.sorte.porte() && !n.etiree && passage.is_some_and(|p| taille(p.apres) != taille(n.boite))
    };
    let porte =
        |n: &Noeud<'_>| (n.enfants.iter().map(|i| arbre.noeuds[*i].id.to_string())).collect();
    (arbre.noeuds.iter().filter(change))
        .map(|n| (n.id.to_string(), porte(n)))
        .collect()
}

/// Les nœuds qui ne sont plus où le rangement les a mis. Une membrane qui a grandi ou s'est resserrée est restée.
fn deplaces(arbre: &Arbre<'_>, fait: &Fait) -> Vec<String> {
    let parti = |n: &&Noeud<'_>| {
        fait.noeuds.get(n.id).is_some_and(|p| {
            let coin = (n.boite.left, n.boite.top) != (p.apres.left, p.apres.top);
            // Deux bords opposés partis du même côté : elle a glissé. Un bord tiré laisse l'autre en place.
            let glisse = [
                (
                    n.boite.left - p.apres.left,
                    n.boite.right() - p.apres.right(),
                ),
                (
                    n.boite.top - p.apres.top,
                    n.boite.bottom() - p.apres.bottom(),
                ),
            ]
            .iter()
            .any(|(a, b)| a.abs().min(b.abs()) > RIEN && (*a > 0.0) == (*b > 0.0));
            if n.sorte.porte() {
                glisse
            } else {
                coin
            }
        })
    };
    (arbre.noeuds.iter().filter(parti))
        .map(|n| n.id.to_string())
        .collect()
}

fn calculer_le_retour(
    b: &Board,
    fait: &Fait,
    (expres, agrandis): (&HashSet<String>, &HashMap<String, Marges>),
) -> Plan {
    let arbre = Arbre::de(b);
    let mut plan = Plan::default();
    // De chaque membrane déjà vue : son pas, et si elle revient. Le tableau revient toujours.
    let mut vues: HashMap<usize, ((f64, f64), bool)> = HashMap::new();
    let mut file = arbre.racines.clone();
    while let Some(i) = file.pop() {
        let n = &arbre.noeuds[i];
        let (pas, porteuse_revient) = (n.parent.and_then(|p| vues.get(&p)))
            .copied()
            .unwrap_or((SUR_PLACE, true));
        let passage = fait.noeuds.get(n.id);
        let revient = passage.filter(|p| {
            porteuse_revient
                && !n.mur
                && p.dans.as_deref() == chez(&arbre, n)
                && !expres.contains(n.id)
        });
        let neuve = match revient {
            Some(p) => {
                let comme_avant = n.sorte.porte() && p.sorte == n.sorte;
                let taille = if comme_avant { p.avant } else { n.boite };
                let [g, h, d, b] = agrandis.get(n.id).copied().unwrap_or_default();
                Rect::new(
                    p.avant.left - g,
                    p.avant.top - h,
                    taille.width + g + d,
                    taille.height + h + b,
                )
            }
            None if n.mur => n.boite,
            None => Rect {
                left: n.boite.left + pas.0,
                top: n.boite.top + pas.1,
                ..n.boite
            },
        };
        plan.noter(n, neuve, (passage, revient));
        if revient.is_none() && porteuse_revient && !n.mur {
            plan.restent.push(n.id.to_string());
        }
        let pas = (neuve.left - n.boite.left, neuve.top - n.boite.top);
        vues.insert(i, (pas, revient.is_some()));
        file.extend(&n.enfants);
    }
    let telle = |(id, tenus): &&(String, Bouts)| {
        (b.annotations.iter()).any(|a| a.id() == id && bouts(a).as_ref() == Some(tenus))
    };
    plan.ordre.retournees = (fait.retournees.iter().filter(telle))
        .map(|(id, _)| id.clone())
        .collect();
    let revenus: HashSet<&String> = plan.retour.en_fil.iter().collect();
    let en_fil = (fait.en_fil.iter().filter(|id| revenus.contains(id))).cloned();
    plan.retour.en_fil = en_fil.collect();
    plan
}

impl Plan {
    fn noter(
        &mut self,
        n: &Noeud<'_>,
        neuve: Rect,
        (passage, revient): (Option<&Passage>, Option<&Passage>),
    ) {
        let bouge = neuve != n.boite;
        if bouge {
            self.ordre.places.push((n.id.to_string(), n.boite, neuve));
        }
        let Some(p) = revient else {
            self.retour.laisses += usize::from(passage.is_some_and(|p| p.avant != p.apres));
            return;
        };
        if bouge {
            self.reviennent.push((n.id.to_string(), neuve));
        }
        self.retour.en_fil.push(n.id.to_string());
        let plus = |a: f64, b: f64| a > b + RIEN;
        if plus(neuve.width, p.avant.width) || plus(neuve.height, p.avant.height) {
            self.grandis.push((n.id.to_string(), p.avant));
        }
    }
}

#[cfg(test)]
#[path = "retour_tests.rs"]
mod tests;
