//! **Où va chaque nœud** (ORDRE-2) : le dedans d'une membrane d'abord, puis son niveau, jusqu'au tableau. Pur : il lit un tableau
//! et rend des places ; le geste est à l'appelant.

use super::arbre::{Arbre, Sorte};
use super::fils::{colonne, fils, Reunis};
use super::murs::colonne_tenue;
use super::EnOrdre;
use crate::geometry::{Rect, RIEN};
use crate::layout::resserrer::{couples_proches, ecarter, resserrer, resserrer_autour, ASerrer};
use crate::membrane_space::MARGE_DE_MEMBRANE as MARGE;
use crate::membrane_titre::{elevation, porte_un_titre};
use crate::store::Store;
use crate::types::{Annotation, Board};
use std::collections::{HashMap, HashSet};

/// Qui a écrit chaque texte, et ce qu'une main a sorti de son fil.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Savoir {
    /// Le nom de la main ; un texte absent est de l'humain d'ici.
    pub mains: HashMap<String, String>,
    /// Le jour où chaque nœud est né ; absent, personne ne le sait.
    pub naissances: HashMap<String, i64>,
    pub dehors: HashSet<String>,
}

/// Des nœuds qui se déplacent ensemble : chacun, et sa place dans le bloc.
pub(super) struct Bloc {
    pub(super) membres: Vec<(usize, (f64, f64))>,
    a_placer: ASerrer,
}

pub(super) struct Plan<'a> {
    pub(super) arbre: Arbre<'a>,
    /// Les fils, rangés par le niveau qui les porte.
    fils: HashMap<Option<usize>, Vec<Vec<usize>>>,
    dans_un_fil: HashSet<usize>,
    /// Les flèches entre deux nœuds, par le rang de leurs bouts.
    liens: Vec<(usize, usize)>,
    tailles: Vec<(f64, f64)>,
    /// La place neuve de chaque nœud, depuis le coin de ce qui le porte.
    depuis: HashMap<usize, (f64, f64)>,
    /// Les fils rangés pour de bon, et les membranes qu'un nœud verrouillé retient.
    ranges: Vec<Vec<usize>>,
}

/// **Le rangement de ce tableau**, ou de ces membranes seules. Rien s'il n'y a rien à ranger : une membrane qui n'existe pas,
/// ou qui porte une photo verrouillée.
pub fn calculer(board: &Board, savoir: &Savoir, dans: &[String]) -> Option<EnOrdre> {
    if dans.is_empty() {
        return Some(d_une_racine(board, savoir, None));
    }
    let arbre = Arbre::de(board);
    let rangs: Vec<usize> = (dans.iter().filter_map(|id| arbre.rang(id)))
        .filter(|i| arbre.noeuds[*i].sorte.porte() && !arbre.noeuds[*i].mur)
        .collect();
    let choisies: HashSet<usize> = rangs.iter().copied().collect();
    // Celle qu'une autre porte déjà se range avec elle.
    let seules =
        (choisies.iter().copied()).filter(|i| !arbre.porteurs(*i).any(|p| choisies.contains(&p)));
    let mut seules: Vec<usize> = seules.collect();
    seules.sort_unstable();
    let ordres = seules
        .into_iter()
        .map(|m| d_une_racine(board, savoir, Some(m)));
    ordres.reduce(|mut tout, un| {
        tout.places.extend(un.places);
        tout.retournees.extend(un.retournees);
        tout.membranes.extend(un.membranes);
        tout.fils += un.fils;
        tout.en_fil.extend(un.en_fil);
        tout.a_cheval += un.a_cheval;
        tout.tenus += un.tenus;
        tout
    })
}

fn d_une_racine(board: &Board, savoir: &Savoir, racine: Option<usize>) -> EnOrdre {
    let arbre = Arbre::de(board);
    let porte: HashSet<usize> = arbre.dessous(racine).into_iter().collect();
    let tous: Vec<Vec<usize>> = (fils(board, &arbre, savoir).into_iter())
        .filter(|f| f.iter().any(|i| porte.contains(i)))
        .collect();
    // Un fil à cheval sur deux membranes reste où il est : changer un nœud de membrane, c'est changer son sujet.
    let (bons, a_cheval): (Vec<_>, Vec<_>) = (tous.into_iter()).partition(|f| {
        let chez = |i: &usize| arbre.noeuds[*i].parent;
        f.iter().all(|i| chez(i) == chez(&f[0]))
    });
    let mut plan = Plan {
        liens: liens(board, &arbre),
        dans_un_fil: bons.iter().flatten().copied().collect(),
        fils: HashMap::new(),
        tailles: (arbre.noeuds.iter())
            .map(|n| (n.boite.width, n.boite.height))
            .collect(),
        depuis: HashMap::new(),
        ranges: Vec::new(),
        arbre,
    };
    for f in bons.iter().cloned() {
        let chez = plan.arbre.noeuds[f[0]].parent;
        plan.fils.entry(chez).or_default().push(f);
    }
    // Du plus profond au tableau, sans pile : une membrane range son dedans avant de prendre sa place.
    for m in plan.membranes_a_ranger(racine).into_iter().rev() {
        plan.ranger(Some(m));
    }
    plan.ranger(racine);
    let ranges: HashSet<usize> = plan.ranges.iter().map(|f| f[0]).collect();
    let tenu = |f: &&Vec<usize>| !ranges.contains(&f[0]) && colonne(&plan.arbre, f).len() < f.len();
    EnOrdre {
        tenus: bons.iter().filter(tenu).count(),
        retournees: a_retourner(board, &plan.arbre, &plan.ranges),
        places: plan.places(racine),
        fils: plan.ranges.len(),
        en_fil: (plan.ranges.iter().flatten())
            .map(|i| plan.arbre.noeuds[*i].id.to_string())
            .collect(),
        a_cheval: a_cheval.len(),
        membranes: (racine.into_iter())
            .map(|m| {
                (
                    plan.arbre.noeuds[m].id.to_string(),
                    plan.arbre.noeuds[m].boite,
                )
            })
            .collect(),
    }
}

fn liens(board: &Board, arbre: &Arbre<'_>) -> Vec<(usize, usize)> {
    let bout = |id: &Option<String>| arbre.rang(id.as_deref()?);
    (board.annotations.iter())
        .filter_map(|a| match a {
            Annotation::Arrow {
                source_id,
                target_id,
                ..
            } => Some((bout(source_id)?, bout(target_id)?)),
            _ => None,
        })
        .collect()
}

/// **Les flèches qui remonteraient leur fil** : leurs bouts s'échangent, et elles descendent. Une relation (« contredit »,
/// « hérite de ») a un sens : elle garde le sien.
fn a_retourner(board: &Board, arbre: &Arbre<'_>, fils: &[Vec<usize>]) -> Vec<String> {
    let mut rangs: HashMap<usize, (usize, usize)> = HashMap::new();
    for (f, membres) in fils.iter().enumerate() {
        rangs.extend(membres.iter().enumerate().map(|(k, i)| (*i, (f, k))));
    }
    let place = |id: &Option<String>| rangs.get(&arbre.rang(id.as_deref()?)?).copied();
    let remonte = |a: &&Annotation| match a {
        Annotation::Arrow {
            source_id,
            target_id,
            predicate: None,
            ..
        } => matches!((place(source_id), place(target_id)),
                (Some((f, de)), Some((g, vers))) if f == g && de > vers),
        _ => false,
    };
    (board.annotations.iter().filter(remonte))
        .map(|a| a.id().to_string())
        .collect()
}

impl Plan<'_> {
    /// Les membranes sous celle-ci qui se rangent, chacune avant ce qu'elle porte. Ce qui porte une photo verrouillée reste
    /// comme il est, tout entier.
    fn membranes_a_ranger(&self, racine: Option<usize>) -> Vec<usize> {
        let mut vues: HashSet<usize> = racine.into_iter().collect();
        let mut toutes = Vec::new();
        let mut file = self.arbre.niveau(racine).to_vec();
        while let Some(i) = file.pop() {
            let n = &self.arbre.noeuds[i];
            if n.sorte.porte() && !n.mur && vues.insert(i) {
                toutes.push(i);
                file.extend(&n.enfants);
            }
        }
        toutes
    }

    /// Range ce niveau : le dedans de ses membranes l'est déjà.
    fn ranger(&mut self, dans: Option<usize>) {
        let sans_rien = !self.fils.contains_key(&dans)
            && !(self.arbre.niveau(dans).iter()).any(|i| self.arbre.noeuds[*i].sorte.porte());
        // Une membrane de notes seules est un schéma, une frise, une carte : rien n'y bouge.
        if dans.is_some() && sans_rien {
            return;
        }
        // Une membrane qui porte un nœud verrouillé ne se range pas : il n'y en a qu'au tableau.
        if (self.arbre.niveau(dans).iter()).any(|i| self.arbre.noeuds[*i].mur) {
            return self.ranger_autour_des_murs(dans);
        }
        let blocs = self.blocs(dans);
        let siens = self.fils.remove(&dans).unwrap_or_default();
        self.ranges.extend(siens);
        let a_placer: Vec<ASerrer> = blocs.iter().map(|b| b.a_placer).collect();
        let mut coins = resserrer(&a_placer);
        match dans {
            Some(m) => self.encadrer(m, &a_placer, &mut coins),
            None => self.ancrer(&blocs, &mut coins),
        }
        self.noter(&blocs, &coins);
    }

    /// **Ce niveau porte un nœud verrouillé** (ORDRE-3, `murs.rs`) : le plus grand mur sert de repère, le reste contourne les
    /// autres.
    fn ranger_autour_des_murs(&mut self, dans: Option<usize>) {
        let mur = |i: &usize| self.arbre.noeuds[*i].mur;
        let siens = self.fils.remove(&dans).unwrap_or_default();
        let (tiennent, libres): (Vec<_>, Vec<_>) =
            siens.into_iter().partition(|f| f.iter().any(mur));
        self.fils.insert(dans, libres);
        let mut colonnes: Vec<(Vec<usize>, _)> = (tiennent.into_iter())
            .filter_map(|f| Some((f.clone(), colonne_tenue(&self.arbre, &self.un_fil(&f))?)))
            .collect();
        let murs = loop {
            let tenus: HashSet<usize> = colonnes.iter().flat_map(|c| c.0.clone()).collect();
            let libres = self.fils.get(&dans).into_iter().flatten().flatten();
            self.dans_un_fil = tenus.iter().chain(libres).copied().collect();
            let places = colonnes.iter().map(|c| c.1.clone()).collect();
            match self.autour_des_murs(self.blocs(dans), places) {
                Ok(murs) => break murs,
                Err(k) => drop(colonnes.remove(k)),
            }
        };
        let retenus = murs.retenus();
        self.rendre_tels_quels(&retenus);
        let siens = self.fils.remove(&dans).unwrap_or_default();
        let ranges = siens.into_iter().filter(|f| !retenus.contains(&f[0]));
        self.ranges
            .extend(ranges.chain(colonnes.into_iter().map(|c| c.0)));
        for (i, b) in murs.colonnes.iter().flatten() {
            self.depuis.insert(*i, (b.left, b.top));
        }
        let mut autres = self.a_contourner(&murs.fixes, &murs.colonnes);
        let aire = |(r, _): &(Rect, f64)| r.width * r.height;
        let repere =
            (0..autres.len()).max_by(|&a, &b| aire(&autres[a]).total_cmp(&aire(&autres[b])));
        let Some(repere) = repere else { return };
        let (boite, air) = autres.swap_remove(repere);
        let mut a_placer: Vec<ASerrer> = murs.libres.iter().map(|b| b.a_placer).collect();
        a_placer.push(ASerrer {
            avant: boite,
            taille: (boite.width, boite.height),
            air,
        });
        let coins = resserrer_autour(&a_placer, &autres);
        self.noter(&murs.libres, &coins);
    }

    /// Une membrane retenue par un nœud verrouillé garde son dedans d'avant.
    fn rendre_tels_quels(&mut self, retenus: &HashSet<usize>) {
        for &m in retenus {
            let dessous = match self.arbre.noeuds[m].sorte.porte() {
                true => self.arbre.dessous(Some(m)),
                false => Vec::new(),
            };
            for i in dessous.iter().copied().chain([m]) {
                let b = self.arbre.noeuds[i].boite;
                self.tailles[i] = (b.width, b.height);
                self.depuis.remove(&i);
            }
            self.ranges.retain(|f| !dessous.contains(&f[0]));
        }
    }

    fn noter(&mut self, blocs: &[Bloc], coins: &[(f64, f64)]) {
        for (b, (x, y)) in blocs.iter().zip(coins) {
            let places = b.membres.iter().map(|(i, (dx, dy))| (*i, (x + dx, y + dy)));
            self.depuis.extend(places);
        }
    }

    /// **Au tableau, le plus grand bloc ne bouge pas** : le reste vient à lui.
    fn ancrer(&self, blocs: &[Bloc], coins: &mut [(f64, f64)]) {
        let aire = |b: &Bloc| b.a_placer.taille.0 * b.a_placer.taille.1;
        let ancre = (0..blocs.len()).max_by(|&a, &b| aire(&blocs[a]).total_cmp(&aire(&blocs[b])));
        let Some(k) = ancre else { return };
        let avant = blocs[k].a_placer.avant;
        let (dx, dy) = (avant.left - coins[k].0, avant.top - coins[k].1);
        coins.iter_mut().for_each(|c| *c = (c.0 + dx, c.1 + dy));
    }

    /// **La membrane suit ce qu'elle porte**. Déjà rangée et assez grande, elle garde sa taille, et son contenu ses places ;
    /// sinon il part de sa marge, et elle le contient juste.
    fn encadrer(&mut self, m: usize, blocs: &[ASerrer], coins: &mut [(f64, f64)]) {
        let cadre = self.arbre.noeuds[m].boite;
        let etendue = |coins: &[(f64, f64)]| {
            (blocs.iter().zip(coins))
                .map(|(b, c)| Rect::new(c.0, c.1, b.taille.0, b.taille.1))
                .reduce(|a, b| a.union(b))
        };
        let Some(tout) = etendue(coins) else { return };
        let reste = (blocs.iter().zip(coins.iter()))
            .any(|(b, c)| (b.avant.left - c.0).abs() < RIEN && (b.avant.top - c.1).abs() < RIEN);
        // La loi du cadre, une seule (GROUPER-1).
        let juste = Store::cadre_autour(tout);
        let dans_ses_bords = juste.left >= cadre.left - RIEN && juste.top >= cadre.top - RIEN;
        // Un fil qui vient de se mettre en colonne laisse un vide : la membrane se referme sur lui.
        let retreci = blocs
            .iter()
            .any(|b| b.taille.0 < b.avant.width - RIEN || b.taille.1 < b.avant.height - RIEN);
        let (coin, taille) = if reste && dans_ses_bords && !retreci {
            let besoin = (juste.right() - cadre.left, juste.bottom() - cadre.top);
            // Il a pu l'agrandir exprès : elle garde sa taille. Une étirée suit toujours ce qu'elle porte.
            let garde = match self.arbre.noeuds[m].etiree {
                true => besoin,
                false => (cadre.width.max(besoin.0), cadre.height.max(besoin.1)),
            };
            ((cadre.left, cadre.top), garde)
        } else {
            ((juste.left, juste.top), (juste.width, juste.height))
        };
        for c in coins {
            *c = (c.0 - coin.0, c.1 - coin.1);
        }
        // Une minimisée garde sa boîte : son contenu s'y montre réduit.
        if self.arbre.noeuds[m].sorte == Sorte::Membrane {
            self.tailles[m] = taille;
        }
    }

    /// Les blocs de ce niveau : ses membranes, ses fils, et ses notes, celles qui se tiennent ensemble.
    fn blocs(&self, dans: Option<usize>) -> Vec<Bloc> {
        let siens = self.arbre.niveau(dans);
        let mut blocs: Vec<Bloc> = (siens.iter())
            .filter(|i| self.arbre.noeuds[**i].sorte.porte() && !self.arbre.noeuds[**i].mur)
            .map(|&i| self.une_membrane(i))
            .collect();
        let des_fils = self.fils.get(&dans).into_iter().flatten();
        blocs.extend(des_fils.map(|f| self.un_fil(f)));
        let notes: Vec<usize> = (siens.iter().copied())
            .filter(|i| {
                let n = &self.arbre.noeuds[*i];
                !self.dans_un_fil.contains(i) && (n.mur || !n.sorte.porte())
            })
            .collect();
        blocs.extend(self.notes(&notes));
        blocs
    }

    fn une_membrane(&self, i: usize) -> Bloc {
        let n = &self.arbre.noeuds[i];
        let (l, h) = self.tailles[i];
        let titre = match porte_un_titre(n.titre) {
            true => elevation(l, h),
            false => 0.0,
        };
        Bloc {
            membres: vec![(i, (0.0, titre))],
            a_placer: ASerrer {
                avant: self.arbre.encre(i),
                taille: (l, h + titre),
                // De loin, un écart se voit s'il est à la taille de ce qu'il sépare : la bande du titre l'est déjà.
                air: elevation(l, h).max(MARGE),
            },
        }
    }

    /// Un fil est une colonne : l'un sous l'autre, au même bord gauche.
    fn un_fil(&self, membres: &[usize]) -> Bloc {
        let mut bas = 0.0;
        let mut large: f64 = 0.0;
        let mut places = Vec::with_capacity(membres.len());
        for &i in membres {
            let (l, h) = self.tailles[i];
            places.push((i, (0.0, bas)));
            bas += h + MARGE;
            large = large.max(l);
        }
        // Déjà en colonne, sa place est celle de la colonne : un nœud neuf posé à côté n'y compte pas encore.
        let en_colonne = colonne(&self.arbre, membres);
        let vus = if en_colonne.is_empty() {
            membres
        } else {
            &en_colonne
        };
        Bloc {
            membres: places,
            a_placer: ASerrer {
                avant: self.etendue(vus.iter().copied()),
                taille: (large, bas - MARGE),
                // Deux fils côte à côte ne se lisent pas comme un seul.
                air: 2.0 * MARGE,
            },
        }
    }

    fn etendue(&self, membres: impl Iterator<Item = usize>) -> Rect {
        (membres.map(|i| self.arbre.encre(i)))
            .reduce(|a, b| a.union(b))
            .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0))
    }

    /// Les notes hors d'un fil. **Ce qui se tient ne se sépare pas** : un schéma relié par des flèches, une photo et sa légende,
    /// et tout ce qui est verrouillé. Dans un schéma, ce qui se recouvre s'écarte d'abord ; ce qui ne se tenait que par là se
    /// range alors à part — sans quoi un second « Ranger » le découvrirait.
    fn notes(&self, notes: &[usize]) -> Vec<Bloc> {
        let boites: Vec<Rect> = notes.iter().map(|i| self.arbre.noeuds[*i].boite).collect();
        let mut blocs = Vec::new();
        for g in self.qui_se_tiennent(notes, &boites) {
            let siens = |de: &[Rect]| -> Vec<Rect> { g.iter().map(|k| de[*k]).collect() };
            let rangs: Vec<usize> = g.iter().map(|k| notes[*k]).collect();
            let mur = rangs.iter().any(|i| self.arbre.noeuds[*i].mur);
            let mut places = siens(&boites);
            let ecartes = if mur { None } else { ecarter(&places, MARGE) };
            let Some(coins) = ecartes else {
                blocs.push(self.rigide(rangs.into_iter().zip(places).collect()));
                continue;
            };
            for (p, (x, y)) in places.iter_mut().zip(coins) {
                (p.left, p.top) = (x, y);
            }
            for sous in self.qui_se_tiennent(&rangs, &places) {
                blocs.push(self.rigide(sous.iter().map(|k| (rangs[*k], places[*k])).collect()));
            }
        }
        blocs
    }

    /// Ces nœuds, à ces places, par groupes de ceux qui se tiennent ; chacun par son rang dans la liste.
    fn qui_se_tiennent(&self, notes: &[usize], boites: &[Rect]) -> Vec<Vec<usize>> {
        let rang: HashMap<usize, usize> =
            (notes.iter().enumerate()).map(|(k, i)| (*i, k)).collect();
        let mut ensemble = Reunis::de(notes.len());
        for (a, b) in &self.liens {
            if let (Some(a), Some(b)) = (rang.get(a), rang.get(b)) {
                ensemble.joindre(*a, *b);
            }
        }
        let noeud = |k: usize| &self.arbre.noeuds[notes[k]];
        // Une photo et un texte plus proches que la marge : sa légende. À la marge juste, c'est « Ranger » qui les a mis là.
        couples_proches(boites, &vec![MARGE; notes.len()], |a, b| {
            let sortes = [noeud(a).sorte, noeud(b).sorte];
            if sortes.contains(&Sorte::Photo) && sortes.contains(&Sorte::Texte) {
                ensemble.joindre(a, b);
            }
        });
        let mut groupes: Vec<Vec<usize>> = vec![Vec::new(); notes.len()];
        for k in 0..notes.len() {
            groupes[ensemble.tete(k)].push(k);
        }
        groupes.retain(|g| !g.is_empty());
        groupes
    }

    /// Des nœuds qui gardent leur disposition, à ces places.
    fn rigide(&self, membres: Vec<(usize, Rect)>) -> Bloc {
        // L'encre déborde de la boîte : le titre d'une membrane verrouillée.
        let encre = |(i, place): &(usize, Rect)| {
            let (e, b) = (self.arbre.encre(*i), self.arbre.noeuds[*i].boite);
            let (dx, dy) = (place.left - b.left, place.top - b.top);
            Rect::new(e.left + dx, e.top + dy, e.width, e.height)
        };
        let avant = (membres.iter().map(encre))
            .reduce(|a, b| a.union(b))
            .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
        let places = (membres.iter()).map(|(i, p)| (*i, (p.left - avant.left, p.top - avant.top)));
        Bloc {
            membres: places.collect(),
            a_placer: ASerrer {
                avant,
                taille: (avant.width, avant.height),
                air: MARGE,
            },
        }
    }

    /// La boîte d'avant et la boîte neuve de chaque nœud qui en change.
    fn places(&self, racine: Option<usize>) -> Vec<(String, Rect, Rect)> {
        let mut places = Vec::new();
        let mut file: Vec<(usize, (f64, f64))> = Vec::new();
        let mut vus: HashSet<usize> = racine.into_iter().collect();
        let depart = match racine {
            Some(m) => {
                let b = self.arbre.noeuds[m].boite;
                let neuve = Rect::new(b.left, b.top, self.tailles[m].0, self.tailles[m].1);
                self.changee(m, neuve, &mut places);
                (b.left, b.top)
            }
            None => (0.0, 0.0),
        };
        let pousser = |dans: Option<usize>, coin, file: &mut Vec<(usize, (f64, f64))>| {
            file.extend(self.arbre.niveau(dans).iter().map(|i| (*i, coin)));
        };
        pousser(racine, depart, &mut file);
        while let Some((i, (x, y))) = file.pop() {
            if !vus.insert(i) {
                continue;
            }
            let n = &self.arbre.noeuds[i];
            let neuve = match self.depuis.get(&i) {
                Some((dx, dy)) => (x + dx, y + dy),
                // Rien n'a bougé autour de lui : il suit ce qui le porte.
                None => match n.parent {
                    Some(p) => {
                        let b = self.arbre.noeuds[p].boite;
                        (x + n.boite.left - b.left, y + n.boite.top - b.top)
                    }
                    None => (n.boite.left, n.boite.top),
                },
            };
            let (l, h) = self.tailles[i];
            self.changee(i, Rect::new(neuve.0, neuve.1, l, h), &mut places);
            pousser(Some(i), neuve, &mut file);
        }
        places
    }

    fn changee(&self, i: usize, neuve: Rect, places: &mut Vec<(String, Rect, Rect)>) {
        let n = &self.arbre.noeuds[i];
        let ecarts = [
            n.boite.left - neuve.left,
            n.boite.top - neuve.top,
            n.boite.width - neuve.width,
            n.boite.height - neuve.height,
        ];
        if ecarts.iter().any(|e| e.abs() >= RIEN) {
            places.push((n.id.to_string(), n.boite, neuve));
        }
    }
}
