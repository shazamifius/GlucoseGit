//! **Ce qui retient chaque bloc, sans regarder toutes les paires** (ORDRE-1, fiche 592).
//!
//! Sur un axe, un bloc doit sa place à ceux qui le précèdent : à ceux dont cet axe le sépare, leur bord et l'air ; aux autres
//! qu'il suivait déjà, leur bord de départ. Il n'a besoin que du **plus exigeant** de chaque sorte. Or « cet axe nous sépare »
//! se dit par deux inégalités, chacune entre un nombre du premier et un nombre du second :
//!
//! ```text
//! écart ici ≥ écart là, dans un sens    fin là(a) − fin ici(a)   ≥  début là(b) − début ici(b)
//! écart ici ≥ écart là, dans l'autre    fin ici(a) + début là(a) ≤  début ici(b) + fin là(b)
//! ```
//!
//! Le plus exigeant se lit donc dans un arbre rangé par ces deux nombres, au lieu de se chercher parmi tous. Le résultat est
//! celui des paires, prises une à une : les épreuves comparent les deux.

use super::{axe, separe, Boite, AU_BORD, RIEN};

/// Un maximum qui ne porte encore rien.
const RIEN_ENCORE: f64 = f64::NEG_INFINITY;

/// Le plus grand des nombres posés jusqu'ici, parmi ceux dont la clé est assez petite (un arbre de Fenwick).
struct Prefixe<const N: usize> {
    cles: Vec<f64>,
    plus_grands: Vec<[f64; N]>,
}

impl<const N: usize> Prefixe<N> {
    fn de(mut cles: Vec<f64>) -> Self {
        cles.sort_by(f64::total_cmp);
        let plus_grands = vec![[RIEN_ENCORE; N]; cles.len() + 1];
        Self { cles, plus_grands }
    }

    fn poser(&mut self, cle: f64, valeurs: [f64; N]) {
        let mut i = self.cles.partition_point(|c| *c < cle) + 1;
        while i < self.plus_grands.len() {
            garder(&mut self.plus_grands[i], valeurs);
            i += i.isolate_lowest_one();
        }
    }

    fn jusqu_a(&self, cle: f64, trouve: &mut [f64; N]) {
        let mut i = self.cles.partition_point(|c| *c <= cle);
        while i > 0 {
            garder(trouve, self.plus_grands[i]);
            i &= i - 1;
        }
    }
}

fn garder<const N: usize>(ici: &mut [f64; N], autres: [f64; N]) {
    for (x, y) in ici.iter_mut().zip(autres) {
        *x = x.max(y);
    }
}

/// Le même, sur deux clés : la première assez grande, la seconde assez petite. Chaque élément y a sa place dès le départ.
struct DeuxCles {
    premieres: Vec<f64>,
    /// Le rang de chaque élément parmi les premières clés, et sa seconde.
    ou: Vec<(usize, f64)>,
    etages: Vec<Prefixe<2>>,
}

impl DeuxCles {
    fn de(cles: &[(f64, f64)]) -> Self {
        let mut ordre: Vec<usize> = (0..cles.len()).collect();
        ordre.sort_by(|&a, &b| cles[b].0.total_cmp(&cles[a].0));
        let mut ou = vec![(0, 0.0); cles.len()];
        let mut secondes = vec![Vec::new(); cles.len() + 1];
        for (rang, &e) in ordre.iter().enumerate() {
            ou[e] = (rang + 1, cles[e].1);
            let mut i = rang + 1;
            while i < secondes.len() {
                secondes[i].push(cles[e].1);
                i += i.isolate_lowest_one();
            }
        }
        Self {
            premieres: ordre.iter().map(|&e| cles[e].0).collect(),
            ou,
            etages: secondes.into_iter().map(Prefixe::de).collect(),
        }
    }

    fn poser(&mut self, element: usize, valeurs: [f64; 2]) {
        let (mut i, seconde) = self.ou[element];
        while i < self.etages.len() {
            self.etages[i].poser(seconde, valeurs);
            i += i.isolate_lowest_one();
        }
    }

    fn trouver(&self, (premiere, seconde): (f64, f64)) -> [f64; 2] {
        let mut trouve = [RIEN_ENCORE; 2];
        let mut i = self.premieres.partition_point(|p| *p >= premiere);
        while i > 0 {
            self.etages[i].jusqu_a(seconde, &mut trouve);
            i &= i - 1;
        }
        trouve
    }
}

/// **Ceux qui précèdent**, sur l'axe `k` : on les pose dans l'ordre, et chaque suivant demande jusqu'où ils le retiennent.
pub(super) struct Devant<'a> {
    k: usize,
    boites: &'a [Boite],
    airs: &'a [f64],
    separes: DeuxCles,
    /// Les boîtes d'avant : qui était tout entier devant qui.
    avant: &'a [Boite],
    suivis: Prefixe<1>,
}

impl<'a> Devant<'a> {
    pub(super) fn de(boites: &'a [Boite], airs: &'a [f64], avant: &'a [Boite], k: usize) -> Self {
        let autre = 1 - k;
        let cles: Vec<(f64, f64)> = (boites.iter())
            .map(|b| {
                let fin = b[k] + b[k + 2];
                (b[autre] + b[autre + 2] - fin, fin + b[autre])
            })
            .collect();
        Self {
            k,
            boites,
            airs,
            separes: DeuxCles::de(&cles),
            avant,
            suivis: Prefixe::de(avant.iter().map(|b| b[k] + b[k + 2]).collect()),
        }
    }

    /// Celui-ci est posé : ceux que cet axe en sépare commencent après `fin` et l'air ; à ceux qui le suivaient, il dit `bord`.
    pub(super) fn poser(&mut self, a: usize, fin: f64, bord: f64) {
        self.separes.poser(a, [fin + self.airs[a], fin]);
        let b = &self.avant[a];
        self.suivis.poser(b[self.k] + b[self.k + 2], [bord]);
    }

    /// Où celui-ci peut commencer au plus tôt d'après ceux que cet axe en sépare, et le plus grand bord que lui disent ceux
    /// qu'il suivait. Moins l'infini si personne ne le retient.
    pub(super) fn retenu(&self, b: usize) -> (f64, f64) {
        let (k, autre) = (self.k, 1 - self.k);
        // À égalité, l'axe est la largeur (`axe`) ; ce qu'une addition perd met une paire sur les deux axes, jamais sur aucun.
        let marge = match k {
            0 => RIEN,
            _ => AU_BORD - RIEN,
        };
        let x = &self.boites[b];
        let premiere = x[autre] - x[k] - marge;
        let seconde = x[k] + x[autre] + x[autre + 2] + marge;
        let [avec_l_air, sans] = self.separes.trouver((premiere, seconde));
        let mut suivi = [RIEN_ENCORE];
        self.suivis.jusqu_a(self.avant[b][k], &mut suivi);
        (avec_l_air.max(sans + self.airs[b]), suivi[0])
    }
}

/// **Les places déjà prises**, rangées : la plus proche d'un but se trouve sans les parcourir.
#[derive(Default)]
pub(super) struct Bords {
    /// Chaque place, et combien il y en avait avant elle.
    places: Vec<(f64, usize)>,
}

impl Bords {
    pub(super) fn poser(&mut self, place: f64) {
        let i = self.places.partition_point(|p| p.0 < place);
        if self.places.get(i).is_none_or(|p| p.0 != place) {
            self.places.insert(i, (place, self.places.len()));
        }
    }

    /// La plus proche de `but` entre ces deux bornes ; à égalité, la première posée.
    pub(super) fn plus_proche(&self, but: f64, (bas, haut): (f64, f64)) -> Option<f64> {
        let i = self.places.partition_point(|p| p.0 < but.clamp(bas, haut));
        let apres = self.places.get(i).filter(|p| p.0 <= haut);
        let avant = i.checked_sub(1).map(|i| &self.places[i]);
        let deux = [avant.filter(|p| p.0 >= bas), apres];
        (deux.into_iter().flatten())
            .min_by(|a, b| ((a.0 - but).abs().total_cmp(&(b.0 - but).abs())).then(a.1.cmp(&b.1)))
            .map(|p| p.0)
    }
}

/// **Chaque couple plus proche que son air**, dit une fois ; `dire` rend faux pour s'arrêter. Un balai suit le grand côté : il
/// ne compare que ceux qu'il croise en même temps.
pub(super) fn proches(boites: &[Boite], airs: &[f64], mut dire: impl FnMut(usize, usize) -> bool) {
    let etendue = |k: usize| {
        let debut = boites.iter().map(|b| b[k]).fold(f64::MAX, f64::min);
        let fins = boites.iter().map(|b| b[k] + b[k + 2]);
        fins.fold(f64::MIN, f64::max) - debut
    };
    let k = usize::from(etendue(1) > etendue(0));
    let large = airs.iter().copied().fold(0.0, f64::max);
    let mut ordre: Vec<usize> = (0..boites.len()).collect();
    ordre.sort_by(|&a, &b| boites[a][k].total_cmp(&boites[b][k]));
    let mut croises: Vec<usize> = Vec::new();
    for b in ordre {
        let y = &boites[b];
        croises.retain(|&a| boites[a][k] + boites[a][k + 2] + large > y[k]);
        for &a in &croises {
            let x = &boites[a];
            let ecart = separe(x, y, axe(x, y), true).0;
            if ecart < airs[a].max(airs[b]) - RIEN && !dire(a, b) {
                return;
            }
        }
        croises.push(b);
    }
}
