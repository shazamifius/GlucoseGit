//! **Rendre leur place aux poussés**, quand leur pousseur s'en va.
//!
//! Le calcul ([`calculer`]) lit la table et une vue du tableau, étage par étage, l'intérieur d'abord : une
//! membrane qui avait grandi reprend sa boîte si son contenu y tient de nouveau, et ce qu'elle poussait
//! revient à son tour. Le geste ([`Store::rendre_les_places`]) l'écrit avant de se fermer : le même `Ctrl+Z`
//! défait le départ et les retours.

use super::super::cadre::{cadre_que_demande, encre_de, Cotes};
use super::super::pousser::Deplace;
use super::super::Store;
use super::lire::{habiller, lire, Touches};
use super::regles::{self, Place};
use super::suivre::pousses_par_la_loi;
use super::vue::Vue;
use super::{Lien, Tableau};
use crate::geometry::Rect;
use crate::monde::{meme_boite, meme_place, pareils};
use std::collections::{HashMap, HashSet};

/// **Un nœud que le retour écrit** : sa boîte neuve. `repousse` dit d'où il vient et quel obstacle l'a arrêté en
/// chemin : une poussée comme une autre, que la table retient. Arrêté là même où il est, il ne bouge pas, mais
/// c'est l'obstacle qui le tient désormais : `sur_place`.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Retour {
    pub(super) id: String,
    pub(super) sur_place: bool,
    pub(super) vers: Rect,
    pub(super) repousse: Option<Repousse>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Repousse {
    pub(super) obstacle: String,
    pub(super) boite: Rect,
    pub(super) origine: Rect,
    pub(super) depuis: u64,
}

/// **Ceux qui s'en vont dans ce geste** : retirés, ou déplacés sans changer de taille. Grandir n'est pas partir ;
/// être poussé non plus.
pub(super) fn partis(touches: &Touches, table: &Tableau) -> Vec<String> {
    let mut partis: Vec<String> = (touches.iter())
        .filter(|(id, _)| table.pousses.contains_key(*id))
        .filter(|(_, t)| match (&t.avant, &t.apres) {
            (Some(_), None) => true,
            (Some(a), Some(b)) => {
                !meme_place(a.boite, b.boite)
                    && pareils(a.boite.width, b.boite.width)
                    && pareils(a.boite.height, b.boite.height)
            }
            _ => false,
        })
        .map(|(id, _)| id.clone())
        .collect();
    if !partis.is_empty() {
        let pousses = pousses_par_la_loi(touches, table);
        partis.retain(|id| !pousses.contains_key(id));
    }
    partis.sort_unstable();
    partis
}

/// Un étage en cours de calcul.
struct Calcul<'v, 'b, 't> {
    vue: &'v mut Vue<'b>,
    table: &'t Tableau,
    /// Les nœuds que sa main vient de poser : le retour ne les touche pas.
    en_main: &'t dyn Fn(&str) -> bool,
    vus: HashSet<usize>,
    /// Ceux qui ont déjà appelé les leurs. Une fois chacun : deux nœuds retenus dans deux membranes se rappelaient sans fin.
    ont_appele: HashSet<usize>,
}

/// **Ce que le départ de `partis` fait revenir**, un étage après l'autre, l'intérieur d'abord.
pub(super) fn calculer(
    vue: &mut Vue<'_>,
    table: &Tableau,
    partis: &[String],
    en_main: &dyn Fn(&str) -> bool,
) -> Vec<Vec<Retour>> {
    let mut c = Calcul {
        vue,
        table,
        en_main,
        vus: HashSet::new(),
        ont_appele: HashSet::new(),
    };
    let mut attente: HashSet<usize> = partis.iter().flat_map(|p| c.pousses_de(p)).collect();
    let mut etages = Vec::new();
    while let Some(niveau) = c.le_plus_profond(&attente) {
        etages.push(c.etage(niveau.as_deref(), &mut attente));
    }
    etages.retain(|e| !e.is_empty());
    etages
}

impl Calcul<'_, '_, '_> {
    /// Ceux que ce nœud a poussés, encore sur le tableau, et que rien ne retient.
    fn pousses_de(&self, pousseur: &str) -> Vec<usize> {
        (self.table.pousses.get(pousseur).into_iter().flatten())
            .filter_map(|id| self.vue.rang(id))
            .filter(|&r| !self.vue.noeuds[r].mur && !(self.en_main)(self.vue.noeuds[r].id))
            .collect()
    }

    /// Le niveau le plus profond qui attend, par le nom de sa membrane.
    fn le_plus_profond(&self, attente: &HashSet<usize>) -> Option<Option<String>> {
        (attente.iter())
            .map(|&r| self.vue.noeuds[r].membrane)
            .max_by_key(|m| (self.vue.profondeur(*m), *m))
            .map(|m| m.map(str::to_string))
    }

    /// Les places d'avant de ces nœuds. Un lien vaut tant que son pousseur est à sa boîte — celle où il
    /// revient, s'il revient lui aussi : on relit donc jusqu'à ce que plus rien ne change.
    fn origines(&self, rangs: &[usize]) -> HashMap<usize, (Rect, u64)> {
        let mut origines: HashMap<usize, (Rect, u64)> = HashMap::new();
        for _ in 0..=rangs.len() {
            let pousse_encore = |l: &Lien| {
                let la = self
                    .vue
                    .rang(&l.pousseur)
                    .map(|r| origines.get(&r).map_or(self.vue.noeuds[r].boite, |o| o.0));
                la.is_some_and(|la| meme_boite(la, l.pousseur_apres))
            };
            let relues: HashMap<usize, (Rect, u64)> = (rangs.iter())
                .filter_map(|&r| {
                    let n = &self.vue.noeuds[r];
                    let ici = (n.boite, n.membrane);
                    Some((r, self.table.origine(n.id, ici, pousse_encore)?))
                })
                .collect();
            if relues == origines {
                return origines;
            }
            origines = relues;
        }
        HashMap::new()
    }

    /// **Un étage** : ses membranes qui avaient grandi, puis tous ceux qui reviennent.
    fn etage(&mut self, niveau: Option<&str>, attente: &mut HashSet<usize>) -> Vec<Retour> {
        let mut faits = Vec::new();
        loop {
            let mut rangs: Vec<usize> = (attente.iter().copied())
                .filter(|&r| self.vue.noeuds[r].membrane == niveau && !self.vus.contains(&r))
                .collect();
            rangs.sort_unstable();
            let origines = self.origines(&rangs);
            // Qui revient en tenait peut-être un autre : il s'en va, lui aussi.
            let connus = attente.len();
            for &r in origines.keys() {
                if self.ont_appele.insert(r) {
                    attente.extend(self.pousses_de(self.vue.noeuds[r].id));
                }
            }
            if attente.len() > connus {
                continue;
            }
            let grandie = |r: &usize| {
                let ici = self.vue.noeuds[*r].boite;
                (origines.get(r)).is_some_and(|o| {
                    !pareils(o.0.width, ici.width) || !pareils(o.0.height, ici.height)
                })
            };
            let Some(m) = rangs.iter().copied().find(grandie) else {
                faits.extend(self.revenir(niveau, &origines));
                attente.retain(|&r| self.vue.noeuds[r].membrane != niveau);
                return faits;
            };
            self.vus.insert(m);
            if let Some(vers) = self.cadre_repris(m, origines[&m].0) {
                self.vue.noeuds[m].boite = vers;
                let id = self.vue.noeuds[m].id.to_string();
                attente.extend(self.pousses_de(&id));
                faits.push(Retour {
                    id,
                    sur_place: false,
                    vers,
                    repousse: None,
                });
            }
        }
    }

    /// **La boîte qu'une membrane reprend** : celle d'avant la poussée, ou ce que son contenu lui demande encore,
    /// jamais plus grande que celle d'aujourd'hui.
    fn cadre_repris(&self, m: usize, avant: Rect) -> Option<Rect> {
        let (moi, id) = (&self.vue.noeuds[m], self.vue.noeuds[m].id);
        let partout = Cotes {
            gauche: true,
            haut: true,
            droite: true,
            bas: true,
        };
        let portes = (self.vue.noeuds.iter())
            .filter(|n| n.membrane == Some(id))
            .map(|n| (encre_de(n.boite, n.titre), partout));
        let voulu = cadre_que_demande(avant, moi.marge?, portes);
        let ici = moi.boite;
        let (g, h) = (voulu.left.max(ici.left), voulu.top.max(ici.top));
        let (d, b) = (
            voulu.right().min(ici.right()),
            voulu.bottom().min(ici.bottom()),
        );
        let repris = match meme_boite(voulu, avant) && ici.contains_rect(avant) {
            true => avant,
            false => Rect::new(g, h, d - g, b - h),
        };
        (d > g && b > h && !meme_boite(repris, ici)).then_some(repris)
    }

    /// Les nœuds de cet étage qui changent de place, par les règles du retour.
    fn revenir(
        &mut self,
        niveau: Option<&str>,
        origines: &HashMap<usize, (Rect, u64)>,
    ) -> Vec<Retour> {
        if origines.is_empty() {
            return Vec::new();
        }
        let etage: Vec<usize> = (0..self.vue.noeuds.len())
            .filter(|&r| self.vue.noeuds[r].membrane == niveau)
            .collect();
        let places: Vec<Place<'_>> = etage.iter().map(|&r| self.place(r, origines)).collect();
        let rendus = regles::rendre(&places);
        let faits: Vec<(usize, Retour)> = (rendus.iter())
            .map(|r| {
                let sur_place = meme_place(r.vers, places[r.rang].noeud.boite);
                let repousse = r
                    .obstacle
                    .zip(places[r.rang].origine)
                    .map(|(f, (la, depuis))| {
                        let obstacle = places[f].noeud;
                        Repousse {
                            obstacle: obstacle.id.to_string(),
                            boite: obstacle.boite,
                            origine: la,
                            depuis,
                        }
                    });
                let id = places[r.rang].noeud.id.to_string();
                let vers = r.vers;
                let retour = Retour {
                    id,
                    sur_place,
                    vers,
                    repousse,
                };
                (etage[r.rang], retour)
            })
            .filter(|(_, r)| !r.sur_place || r.repousse.is_some())
            .collect();
        (faits.into_iter())
            .map(|(r, retour)| {
                self.vue.noeuds[r].boite = retour.vers;
                retour
            })
            .collect()
    }

    /// Un nœud tel que les règles le lisent.
    fn place<'s>(&'s self, r: usize, origines: &HashMap<usize, (Rect, u64)>) -> Place<'s> {
        let noeud = self.vue.noeuds[r];
        let en_main = (self.en_main)(noeud.id);
        let pose = self.table.pose(noeud.id, noeud.boite);
        let arrive = self.table.arrive(&noeud);
        Place {
            noeud,
            origine: origines.get(&r).copied(),
            // Ce que ce geste a mis là, ou refermé jusque-là, est arrivé après toutes les poussées.
            depuis: match en_main || self.vus.contains(&r) {
                true => Some(u64::MAX),
                false => arrive,
            },
            pose: !en_main && pose.is_some() && pose == arrive && !self.table.rendu(noeud.id),
        }
    }
}

impl Store {
    /// **Ce que le geste ouvert fait revenir**, écrit dans ce même geste, juste avant qu'il se ferme.
    pub(in crate::store) fn rendre_les_places(&mut self) {
        let muet = std::mem::take(&mut self.poussees.sans_retour);
        self.suivre_les_poussees();
        if muet || self.poussees.vide() {
            return;
        }
        let Some((_, edits)) = self.journal.en_cours() else {
            return;
        };
        let Some(mut lu) = lire(&self.project, &[edits]).pop() else {
            return;
        };
        let mut a_ecrire: Vec<(String, Vec<Vec<Retour>>)> = Vec::new();
        for (board, touches) in &mut lu {
            let Some(table) = self.poussees.tableaux.get(board) else {
                continue;
            };
            let Some(b) = self.project.boards.iter().find(|b| &b.id == board) else {
                continue;
            };
            habiller(b, touches);
            let partis = partis(touches, table);
            if partis.is_empty() {
                continue;
            }
            let en_main = |id: &str| touches.contains_key(id);
            let etages = calculer(&mut Vue::de(b), table, &partis, &en_main);
            a_ecrire.push((board.clone(), etages));
        }
        for (board, etages) in a_ecrire {
            if etages.is_empty() {
                continue;
            }
            let avant = self.places_des_noeuds(&board);
            for etage in etages {
                let bouges = etage.into_iter().filter(|r| !r.sur_place);
                self.ecrire_les_poussees(&board, bouges.map(|r| (r.id, r.vers)).collect());
            }
            let revenus = self.deplaces_depuis(&board, &avant);
            self.poussees.revenus.push((board, revenus));
        }
    }

    /// **Ce qui est revenu de lui-même sur le tableau qu'on regarde** depuis le dernier appel, ses places d'avant et d'après : de quoi le
    /// faire glisser. Ce qui est revenu ailleurs s'oublie : personne ne le regardait.
    pub fn prendre_les_revenus(&mut self) -> Vec<Deplace> {
        (std::mem::take(&mut self.poussees.revenus).into_iter())
            .filter(|(board, _)| *board == self.project.active_board_id)
            .flat_map(|(_, revenus)| revenus)
            .collect()
    }
}
