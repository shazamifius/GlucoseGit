//! **Resserrer des blocs sans perdre leur ordre** (ORDRE-1, fiche 587) : le calcul de « Ranger », pur, pour un niveau.
//!
//! Un bloc a sa boîte d'avant, sa taille neuve, et l'air qu'il demande autour de lui ; entre deux blocs, le plus grand des deux
//! airs. Le résultat ne recouvre rien, ferme les grands vides, et garde qui est à gauche de qui, qui est au-dessus de qui.
//!
//! # La règle
//!
//! 1. **Une séparation par paire** : l'axe où les deux blocs sont le plus écartés, ou se recouvrent le moins. Sur l'autre axe,
//!    s'ils y étaient séparés aussi, leurs bords ne s'inversent pas.
//! 2. **Chacun au plus près du coin** que ces séparations permettent : le plus long chemin. Aucun autre placement qui les
//!    respecte n'est plus petit, dans aucun des deux sens.
//! 3. **Dans la place qui reste**, chacun revient vers où il était ; en hauteur, il s'aligne d'abord sur un bloc déjà posé.
//! 4. On recommence tant que la surface baisse : une paire écartée en biais peut changer d'axe.
//! 5. **Ce qui était côte à côte le reste** : deux voisins que cela éloignerait voyagent d'un bloc ([`voisins`]).
//!
//! # Ce qui est déjà rangé ne bouge pas
//!
//! Un niveau propre, où resserrer ne rendrait pas un dixième de la surface, garde ses places ; un bloc qui y a grandi écarte
//! seulement ce qu'il recouvrirait. Le résultat est toujours dans cet état : ranger deux fois ne bouge plus rien.
//!
//! Aucune boucle ne passe par toutes les paires : ce qui retient un bloc se lit dans un arbre ([`devant`], fiche 592).

mod devant;
mod voisins;

use crate::geometry::{Rect, RIEN};
use devant::{proches, Bords, Devant};

/// Un bloc à placer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ASerrer {
    pub avant: Rect,
    /// Sa taille neuve.
    pub taille: (f64, f64),
    /// L'écart qu'il demande avec ses voisins.
    pub air: f64,
}

/// Un bord déjà posé compte s'il tombe dans la place permise, à ce qu'une addition perd près.
const AU_BORD: f64 = 1e-6;
/// On ne dérange pas un niveau propre pour moins que cette part de sa surface. **Un nombre de ressenti** (0,1, seul essayé, le
/// 26/12) : au-dessus de zéro il en faut un, sans quoi chaque rangement en trouverait un autre à faire.
const VAUT_LA_PEINE: f64 = 0.1;
/// Une passe qui rend moins que cette part est la dernière : c'est ce qui fait finir la boucle, bien en dessous de ce qui vaut
/// de déranger.
const DERNIERE: f64 = 0.001;

type Boite = [f64; 4];

/// L'écart de deux boîtes sur un axe (négatif : elles s'y recouvrent), et si la première y vient d'abord.
fn separe(a: &Boite, b: &Boite, k: usize, a_d_abord: bool) -> (f64, bool) {
    let apres_a = b[k] - (a[k] + a[k + 2]);
    let apres_b = a[k] - (b[k] + b[k + 2]);
    match apres_a.total_cmp(&apres_b) {
        std::cmp::Ordering::Greater => (apres_a, true),
        std::cmp::Ordering::Less => (apres_b, false),
        std::cmp::Ordering::Equal => (apres_a, a_d_abord),
    }
}

/// L'écart de deux boîtes, sur l'axe où elles sont le plus écartées.
fn separe_de(a: &Boite, b: &Boite) -> f64 {
    separe(a, b, axe(a, b), true).0
}

/// L'axe où deux boîtes sont le plus écartées : 0, l'une à côté de l'autre ; 1, l'une sous l'autre. À égalité, à côté : deux
/// écarts posés égaux ne le sont qu'à ce qu'une addition perd près, et ce rien ferait changer d'axe au rangement suivant.
fn axe(a: &Boite, b: &Boite) -> usize {
    usize::from(separe(a, b, 1, true).0 > separe(a, b, 0, true).0 + RIEN)
}

#[derive(Clone)]
struct Niveau {
    boites: Vec<Boite>,
    airs: Vec<f64>,
}

impl Niveau {
    /// Les rangs dans l'ordre d'un axe, départagés par leur rang.
    fn dans_l_ordre(&self, cle: impl Fn(&Boite) -> f64) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.boites.len()).collect();
        v.sort_by(|&a, &b| (cle(&self.boites[a]).total_cmp(&cle(&self.boites[b]))).then(a.cmp(&b)));
        v
    }

    fn total(&self, k: usize) -> f64 {
        let debut = self.boites.iter().map(|b| b[k]).fold(f64::MAX, f64::min);
        let fin = (self.boites.iter())
            .map(|b| b[k] + b[k + 2])
            .fold(f64::MIN, f64::max);
        fin - debut
    }

    fn aire(&self) -> f64 {
        self.total(0) * self.total(1)
    }

    /// Le coin de l'ensemble ramené à l'origine.
    fn a_l_origine(mut self) -> Self {
        for k in 0..2 {
            let debut = self.boites.iter().map(|b| b[k]).fold(f64::MAX, f64::min);
            self.boites.iter_mut().for_each(|b| b[k] -= debut);
        }
        self
    }

    /// Chaque paire est séparée d'au moins son air.
    fn propre(&self) -> bool {
        let mut propre = true;
        proches(&self.boites, &self.airs, |_, _| {
            propre = false;
            false
        });
        propre
    }

    /// **Au plus près du coin** : le plus long chemin des séparations d'aujourd'hui, à ces tailles. `depuis` : personne ne
    /// recule de sa place, seul s'écarte ce qu'un bloc plus grand recouvrirait.
    fn serre(&self, tailles: &[(f64, f64)], depuis: bool) -> Self {
        let mut boites: Vec<Boite> = tailles.iter().map(|t| [0.0, 0.0, t.0, t.1]).collect();
        for k in 0..2 {
            // Une séparation va toujours du premier au second de cet ordre : aucune boucle.
            let ordre = self.dans_l_ordre(|b| 2.0 * b[k] + b[k + 2]);
            let mut devant = Devant::de(&self.boites, &self.airs, &self.boites, k);
            for &b in &ordre {
                let depart = if depuis { self.boites[b][k] } else { 0.0 };
                let (separe, suivi) = devant.retenu(b);
                let place = depart.max(separe).max(suivi);
                devant.poser(b, place + boites[b][k + 2], place);
                boites[b][k] = place;
            }
        }
        Self {
            boites,
            airs: self.airs.clone(),
        }
    }

    /// **Chacun vers où il était**, sans que l'ensemble grandisse : `self` est serré, `avant` dit les places d'avant.
    fn vers_leur_place(&self, avant: &Self) -> Self {
        let mut boites = self.boites.clone();
        for k in 0..2 {
            let ordre = self.dans_l_ordre(|b| b[k]);
            let places = self.revenir(avant, k, &ordre);
            for (b, place) in boites.iter_mut().zip(places) {
                b[k] = place;
            }
        }
        Self {
            boites,
            airs: self.airs.clone(),
        }
    }

    fn revenir(&self, avant: &Self, k: usize, ordre: &[usize]) -> Vec<f64> {
        let limite = self.total(k);
        let taille = |i: usize| self.boites[i][k + 2];
        let au_plus = self.au_plus_tard(avant, k, ordre);
        let large = avant.total(k);
        let mut places = vec![0.0; ordre.len()];
        let mut devant = Devant::de(&self.boites, &self.airs, &avant.boites, k);
        let mut bords = Bords::default();
        for &b in ordre {
            let (separe, suivi) = devant.retenu(b);
            let bas = separe.max(suivi).max(0.0);
            let haut = au_plus[b].max(bas);
            let jeu = large - avant.boites[b][k + 2];
            // Un bloc aussi large que l'ensemble n'a pas de jeu : rien à garder en proportion.
            let but = match jeu > RIEN {
                true => avant.boites[b][k] * ((limite - taille(b)) / jeu),
                false => 0.0,
            };
            let plus_pres = |x: f64, y: f64| match (x - but).abs() <= (y - but).abs() {
                true => x,
                false => y,
            };
            let bord = bords.plus_proche(but, (bas - AU_BORD, haut + AU_BORD));
            // En hauteur, s'aligner passe avant être au plus près ; en largeur, c'est un choix parmi d'autres.
            let bouts = plus_pres(bas, haut);
            places[b] = match k {
                1 => bord.unwrap_or(bouts),
                _ => bord.map_or(bouts, |p| plus_pres(bouts, p)),
            };
            devant.poser(b, places[b] + taille(b), places[b]);
            bords.poser(places[b]);
        }
        places
    }

    /// Jusqu'où chacun peut aller sans pousser ceux qui le suivent : la même question, le niveau retourné d'un demi-tour.
    fn au_plus_tard(&self, avant: &Self, k: usize, ordre: &[usize]) -> Vec<f64> {
        let limite = self.total(k);
        let (ici, la) = (demi_tour(&self.boites), demi_tour(&avant.boites));
        let mut derriere = Devant::de(&ici, &self.airs, &la, k);
        let mut places = vec![0.0; ordre.len()];
        for &a in ordre.iter().rev() {
            let taille = self.boites[a][k + 2];
            // Compté depuis la fin, un bloc commence par son bord de droite, et son bord de gauche est au bout.
            let (separe, suivi) = derriere.retenu(a);
            let bout = (separe + taille).max(suivi).max(taille);
            places[a] = limite - bout;
            derriere.poser(a, bout, bout);
        }
        places
    }

    /// Le niveau de ces blocs, tel qu'il est, et leurs tailles neuves.
    fn de(blocs: &[ASerrer]) -> (Self, Vec<(f64, f64)>) {
        let niveau = Self {
            boites: blocs.iter().map(|b| juste(en_boite(&b.avant))).collect(),
            airs: blocs.iter().map(|b| juste([b.air])[0]).collect(),
        };
        let tailles = blocs.iter().map(|b| juste([b.taille.0, b.taille.1]));
        (niveau, tailles.map(|t| (t[0], t[1])).collect())
    }

    fn coins(&self) -> Vec<(f64, f64)> {
        self.boites.iter().map(|b| (b[0], b[1])).collect()
    }

    /// Serré, chacun pour soi : deux voisins peuvent s'y éloigner ([`Self::range`] les retient).
    fn resserre(&self, tailles: &[(f64, f64)]) -> Self {
        let mut niveau = self.clone().a_l_origine();
        let mut aire = f64::MAX;
        loop {
            let serre = niveau.serre(tailles, false);
            if serre.aire() >= (1.0 - DERNIERE) * aire {
                return niveau;
            }
            // Chaque tour rend au moins un millième de cette surface-ci, quoi que fasse le retour vers leur place : la boucle
            // finit.
            aire = serre.aire();
            niveau = serre.vers_leur_place(&niveau).a_l_origine();
        }
    }

    /// Tout l'ensemble, d'un pas, pour que le dernier bloc soit au coin de `repere`.
    fn ramene_a(mut self, repere: &Boite) -> Self {
        let Some(la) = self.boites.last().copied() else {
            return self;
        };
        for k in 0..2 {
            self.boites
                .iter_mut()
                .for_each(|b| b[k] += repere[k] - la[k]);
        }
        self
    }

    /// **Chacun descend sous les murs qu'il couvrirait**, et pousse ceux qui le suivent. Le dernier bloc est un mur : il ne bouge
    /// pas. Descendre ne change ni qui est à gauche de qui, ni qui est au-dessus.
    fn contourne(&self, murs: &[(Boite, f64)]) -> Self {
        let mut boites = self.boites.clone();
        let mut devant = Devant::de(&self.boites, &self.airs, &self.boites, 1);
        for b in self.dans_l_ordre(|b| 2.0 * b[1] + b[3]) {
            if b + 1 == boites.len() {
                continue;
            }
            let (separe, suivi) = devant.retenu(b);
            let moi = &mut boites[b];
            moi[1] = moi[1].max(separe).max(suivi);
            let gene = |moi: &Boite, (m, air): &(Boite, f64)| {
                let air = air.max(self.airs[b]);
                (separe_de(moi, m) < air - RIEN).then_some(m[1] + m[3] + air)
            };
            while let Some(bas) = murs.iter().find_map(|m| gene(moi, m)) {
                moi[1] = bas;
            }
            devant.poser(b, moi[1] + moi[3], moi[1]);
        }
        Self {
            boites,
            airs: self.airs.clone(),
        }
    }
}

fn demi_tour(boites: &[Boite]) -> Vec<Boite> {
    let tourne = |b: &Boite| [-b[0] - b[2], -b[1] - b[3], b[2], b[3]];
    boites.iter().map(tourne).collect()
}

/// **Écarter ce qui se recouvre**, et rien d'autre : chacun garde sa place, ou s'éloigne du coin juste assez. Ceux qui se
/// recouvraient demandent `air` autour d'eux. Rien si personne ne se recouvre.
pub fn ecarter(boites: &[Rect], air: f64) -> Option<Vec<(f64, f64)>> {
    let mut airs = vec![0.0; boites.len()];
    couples_proches(boites, &vec![0.0; boites.len()], |a, b| {
        (airs[a], airs[b]) = (air, air);
    });
    if airs.iter().all(|a| *a == 0.0) {
        return None;
    }
    let niveau = Niveau {
        boites: boites.iter().map(en_boite).collect(),
        airs,
    };
    let tailles: Vec<(f64, f64)> = boites.iter().map(|b| (b.width, b.height)).collect();
    let ecarte = niveau.serre(&tailles, true);
    Some(ecarte.boites.iter().map(|b| (b[0], b[1])).collect())
}

/// Chaque couple plus proche que le plus grand de ses deux airs, dit une fois.
pub fn couples_proches(boites: &[Rect], airs: &[f64], mut dire: impl FnMut(usize, usize)) {
    let boites: Vec<Boite> = boites.iter().map(en_boite).collect();
    proches(&boites, airs, |a, b| {
        dire(a, b);
        true
    });
}

/// **Le calcul se fait au 1/1024 d'unité.** Toutes les places sont des sommes de celles qu'on reçoit : arrondies ainsi, ces sommes
/// sont exactes. Sans cela, déplacer un tableau changeait ses égalités d'un dix-billionième, un départage basculait, et un second
/// « Ranger » bougeait encore (🐞 610, fiche 753). Un demi-millième d'unité ne se voit pas, et compte pour rien ([`RIEN`]).
const GRAIN: f64 = 1_024.0;

fn juste<const N: usize>(nombres: [f64; N]) -> [f64; N] {
    nombres.map(|v| (v * GRAIN).round() / GRAIN)
}

fn en_boite(r: &Rect) -> Boite {
    [r.left, r.top, r.width, r.height]
}

/// **Le coin haut-gauche de chaque bloc**, dans l'ordre donné ; celui de l'ensemble est à l'origine, ou reste où il était si
/// le niveau était déjà rangé.
pub fn resserrer(blocs: &[ASerrer]) -> Vec<(f64, f64)> {
    let (depart, tailles) = Niveau::de(blocs);
    depart.range(&tailles).coins()
}

/// **[`resserrer`], sans toucher à ce qui ne bouge pas.** Le dernier bloc sert de repère : il garde sa place, et le reste vient
/// à lui. `murs` : ce que les autres contournent, chacun avec son air, en descendant sous lui. Rend les coins au tableau.
pub fn resserrer_autour(blocs: &[ASerrer], murs: &[(Rect, f64)]) -> Vec<(f64, f64)> {
    let (depart, tailles) = Niveau::de(blocs);
    let Some(repere) = depart.boites.last().copied() else {
        return Vec::new();
    };
    let mut murs: Vec<(Boite, f64)> = (murs.iter())
        .map(|(r, air)| (juste(en_boite(r)), juste([*air])[0]))
        .collect();
    murs.push((repere, depart.airs[blocs.len() - 1]));
    let descendu = depart.contourne(&murs);
    // Égaux au chiffre près : tout est au même grain ([`juste`]).
    let en_place = |(a, b): (&Boite, &Boite)| a[1] == b[1];
    let poser = |n: Niveau| n.ramene_a(&repere).contourne(&murs);
    let propre = depart.propre() && descendu.boites.iter().zip(&depart.boites).all(en_place);
    let mut ici = poser(match propre {
        true => depart.serre(&tailles, true),
        false => depart.range(&tailles),
    });
    // Contourner un mur rouvre un vide, qu'un tour de plus peut fermer : jusqu'à ce qu'il n'y ait plus de quoi déranger.
    loop {
        let suivant = poser(ici.range(&tailles));
        if suivant.aire() >= (1.0 - VAUT_LA_PEINE) * ici.aire() {
            return ici.coins();
        }
        ici = suivant;
    }
}

#[cfg(test)]
mod tests;
