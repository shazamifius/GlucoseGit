//! **Ce qui était côte à côte le reste** (🐞 610, fiche 753). Deux idées posées l'une sous l'autre, à l'écart : les éloigner, c'est
//! perdre la seule chose qu'on en ait dite.
//!
//! # La règle
//!
//! 1. **Deux blocs sont voisins quand chacun est le plus proche de l'autre.** Aucune distance n'est choisie : c'est le reste du
//!    niveau qui dit si cent unités sont près ou loin. Trois blocs à écarts égaux le sont deux à deux.
//! 2. **On ne les réunit que si le rangement les éloignerait.** Ailleurs, il fait ce qu'il a toujours fait.
//! 3. **Réunis, ils voyagent d'un bloc**, et l'on ôte entre eux les bandes où il n'y a rien, en largeur, puis en hauteur : aucun
//!    écart ne grandit, aucun bord commun ne se perd, et rien ne se recouvre ([`Niveau::sans_bandes`]).
//!
//! Deux blocs qui se **recouvraient** n'ont pas d'écart à garder : il faut les séparer, et un tiers passe parfois entre eux.

use super::{proches, separe_de, Boite, Niveau, RIEN, VAUT_LA_PEINE};
use crate::layout::reunis::Reunis;
use std::collections::HashSet;

/// **Au-delà de tant de blocs au même niveau**, chacun pour soi, comme avant : réunir des voisins refait le calcul plusieurs fois, et
/// « Ranger » passerait la seconde. Mesuré (`essai_ordre hasard=…`, fiche 753). Une dette : au millième et unième, des voisins se
/// séparent sans qu'on sache pourquoi. Chercher chaque couple dans son coin, et non dans tout le niveau, l'ôterait.
const BEAUCOUP: usize = 1_000;

/// Deux blocs voisins, et l'écart qui les sépare.
pub(super) type Couple = (usize, usize, f64);

/// Chaque couple dont chacun est le plus proche de l'autre, dit une fois.
pub(super) fn voisins(boites: &[Boite], airs: &[f64]) -> Vec<Couple> {
    let (pres, isoles) = au_plus_pres(boites, airs);
    let mut couples = Vec::new();
    let mut voir = |a: usize, b: usize| {
        let ecart = separe_de(&boites[a], &boites[b]);
        if ecart <= pres[a].min(pres[b]) + RIEN {
            couples.push((a.min(b), a.max(b), ecart));
        }
    };
    let seul: HashSet<usize> = isoles.iter().copied().collect();
    let rayon = |i: usize| match seul.contains(&i) {
        true => 0.0,
        false => pres[i].max(0.0) + 3.0 * RIEN,
    };
    let rayons: Vec<f64> = (0..boites.len()).map(rayon).collect();
    proches(boites, &rayons, |a, b| {
        voir(a, b);
        true
    });
    for &a in &isoles {
        (0..boites.len())
            .filter(|b| *b != a)
            .for_each(|b| voir(a, b));
    }
    couples.sort_by_key(|c| (c.0, c.1));
    couples.dedup_by_key(|c| (c.0, c.1));
    couples
}

/// **L'écart de chacun avec son plus proche**, et ceux qu'il a fallu comparer à tous. On cherche près, puis deux fois plus loin,
/// pour ceux qui n'ont encore trouvé personne ; quand il n'en reste que quelques-uns, loin de tout, on les compare à tous.
fn au_plus_pres(boites: &[Boite], airs: &[f64]) -> (Vec<f64>, Vec<usize>) {
    let n = boites.len();
    let mut pres = vec![f64::INFINITY; n];
    let mut rayons: Vec<f64> = airs.iter().map(|a| a.max(1.0)).collect();
    let mut restent: Vec<usize> = (0..n).collect();
    while restent.len() * restent.len() > n {
        proches(boites, &rayons, |a, b| {
            let ecart = separe_de(&boites[a], &boites[b]);
            pres[a] = pres[a].min(ecart);
            pres[b] = pres[b].min(ecart);
            true
        });
        let avant = restent.len();
        restent.retain(|i| pres[*i] >= rayons[*i] - RIEN);
        let seuls: HashSet<usize> = restent.iter().copied().collect();
        for (i, r) in rayons.iter_mut().enumerate() {
            *r = if seuls.contains(&i) { *r * 2.0 } else { 0.0 };
        }
        // Une place qui n'est pas un nombre ne se trouve pas de voisin.
        if avant == restent.len() && rayons.iter().any(|r| r.is_infinite()) {
            break;
        }
    }
    for &a in &restent {
        for b in (0..n).filter(|b| *b != a) {
            pres[a] = pres[a].min(separe_de(&boites[a], &boites[b]));
        }
    }
    (pres, restent)
}

/// Des blocs qui voyagent ensemble : leur boîte d'avant, et la place de chacun dans la neuve.
struct Groupe {
    avant: Boite,
    taille: (f64, f64),
    air: f64,
    membres: Vec<(usize, f64, f64)>,
}

impl Niveau {
    /// **La règle entière** : serré, ce qui était côte à côte encore côte à côte, et une seconde fois rien ne bouge.
    pub(super) fn range(&self, tailles: &[(f64, f64)]) -> Self {
        if self.propre() {
            let ecarte = self.serre(tailles, true);
            if ecarte.bien_range() {
                return ecarte;
            }
        }
        if self.boites.len() > BEAUCOUP {
            return self.resserre(tailles);
        }
        let couples = voisins(&self.boites, &self.airs);
        // Ceux qu'un tour de plus éloignerait se réunissent dès le départ. Chaque reprise en ajoute : elles finissent.
        let mut reunis: Vec<Couple> = Vec::new();
        loop {
            let mut ici = self.ensemble(tailles, &couples, &reunis);
            let perdus = loop {
                let Some(suivant) = ici.mieux() else {
                    return ici;
                };
                let mut perdus = suivant.eloignes(&couples);
                perdus.retain(|c| !reunis.contains(c));
                if !perdus.is_empty() {
                    break perdus;
                }
                ici = suivant;
            };
            reunis.extend(perdus);
        }
    }

    /// Propre, et trop peu à gagner pour déranger.
    fn bien_range(&self) -> bool {
        self.propre() && self.mieux().is_none()
    }

    /// **Le même niveau rangé une fois de plus**, s'il y a de quoi le déranger.
    ///
    /// Un seul serrage en juge d'abord, chacun pour soi : s'il ne gagne rien, retenir des voisins ne gagnerait rien non plus.
    fn mieux(&self) -> Option<Self> {
        let tailles: Vec<(f64, f64)> = self.boites.iter().map(|b| (b[2], b[3])).collect();
        let assez = (1.0 - VAUT_LA_PEINE) * self.aire();
        if self.serre(&tailles, false).aire() >= assez {
            return None;
        }
        let mieux = match self.boites.len() > BEAUCOUP {
            true => self.resserre(&tailles),
            false => self.ensemble(&tailles, &voisins(&self.boites, &self.airs), &[]),
        };
        (mieux.aire() < assez).then_some(mieux)
    }

    /// Ceux de ces couples qui sont ici plus loin l'un de l'autre qu'ils ne l'étaient, et que leur air.
    fn eloignes(&self, couples: &[Couple]) -> Vec<Couple> {
        let loin = |(a, b, ecart): &Couple| {
            let permis = ecart.max(self.airs[*a]).max(self.airs[*b]);
            separe_de(&self.boites[*a], &self.boites[*b]) > permis + RIEN
        };
        couples.iter().filter(|c| loin(c)).copied().collect()
    }

    /// **Serré** ; tant que cela éloigne deux voisins, on les réunit, avec ceux qui les touchent, et l'on recommence. `reunis` : ceux qui le sont d'avance.
    fn ensemble(&self, tailles: &[(f64, f64)], couples: &[Couple], reunis: &[Couple]) -> Self {
        let mut groupes = Reunis::de(self.boites.len());
        for (a, b, _) in reunis {
            groupes.joindre(*a, *b);
        }
        loop {
            let place = self.par_groupes(tailles, &mut groupes);
            // Ceux qui touchent un voisin perdu le suivent : sans eux, le tour d'après les découvrirait un par un.
            let perdus = place.eloignes(couples);
            let touches: HashSet<usize> = (perdus.iter())
                .filter(|(a, b, _)| groupes.tete(*a) != groupes.tete(*b))
                .flat_map(|(a, b, _)| [*a, *b])
                .collect();
            let mut un_de_plus = false;
            for (a, b, _) in couples {
                let touche = touches.contains(a) || touches.contains(b);
                if touche && groupes.tete(*a) != groupes.tete(*b) {
                    groupes.joindre(*a, *b);
                    un_de_plus = true;
                }
            }
            if !un_de_plus {
                return place;
            }
        }
    }

    /// Chaque groupe est un bloc ; les groupes se resserrent comme des blocs.
    fn par_groupes(&self, tailles: &[(f64, f64)], ensemble: &mut Reunis) -> Self {
        let mut membres: Vec<Vec<usize>> = vec![Vec::new(); self.boites.len()];
        for i in 0..self.boites.len() {
            membres[ensemble.tete(i)].push(i);
        }
        membres.retain(|m| !m.is_empty());
        let groupes: Vec<Groupe> = membres.iter().map(|m| self.un_groupe(m, tailles)).collect();
        let niveau = Self {
            boites: groupes.iter().map(|g| g.avant).collect(),
            airs: groupes.iter().map(|g| g.air).collect(),
        };
        let neuves: Vec<(f64, f64)> = groupes.iter().map(|g| g.taille).collect();
        let places = niveau.resserre(&neuves);
        let mut boites = self.boites.clone();
        for (g, coin) in groupes.iter().zip(&places.boites) {
            for (i, dx, dy) in &g.membres {
                let (l, h) = tailles[*i];
                boites[*i] = [coin[0] + dx, coin[1] + dy, l, h];
            }
        }
        Self {
            boites,
            airs: self.airs.clone(),
        }
    }

    fn un_groupe(&self, membres: &[usize], tailles: &[(f64, f64)]) -> Groupe {
        if let [seul] = membres {
            return Groupe {
                avant: self.boites[*seul],
                taille: tailles[*seul],
                air: self.airs[*seul],
                membres: vec![(*seul, 0.0, 0.0)],
            };
        }
        let siens = Self {
            boites: membres.iter().map(|i| self.boites[*i]).collect(),
            airs: membres.iter().map(|i| self.airs[*i]).collect(),
        };
        let leurs: Vec<(f64, f64)> = membres.iter().map(|i| tailles[*i]).collect();
        let dedans = siens.serre(&leurs, true).sans_bandes().a_l_origine();
        let [gauche, haut] = [0, 1].map(|k| {
            let debuts = siens.boites.iter().map(|b| b[k]);
            debuts.fold(f64::MAX, f64::min)
        });
        let places = membres.iter().zip(&dedans.boites);
        Groupe {
            avant: [gauche, haut, siens.total(0), siens.total(1)],
            taille: (dedans.total(0), dedans.total(1)),
            air: siens.airs.iter().copied().fold(0.0, f64::max),
            membres: places.map(|(i, b)| (*i, b[0], b[1])).collect(),
        }
    }

    /// **Sans ses bandes vides** : là où aucun bloc ne passe, d'un bord à l'autre, il ne reste que l'air. Chacun se déplace
    /// comme tout ce qui est à sa hauteur : ce qui était aligné le reste, et rien ne se rapproche au point de se toucher.
    fn sans_bandes(&self) -> Self {
        let air = self.airs.iter().copied().fold(0.0, f64::max);
        let mut boites = self.boites.clone();
        for k in 0..2 {
            let (mut fin, mut retire) = (f64::INFINITY, 0.0);
            for i in self.dans_l_ordre(|b| b[k]) {
                let b = &self.boites[i];
                retire += (b[k] - fin - air).max(0.0);
                boites[i][k] = b[k] - retire;
                fin = match fin.is_infinite() {
                    true => b[k] + b[k + 2],
                    false => fin.max(b[k] + b[k + 2]),
                };
            }
        }
        Self {
            boites,
            airs: self.airs.clone(),
        }
    }
}
