//! **🐞 140 — deux flèches ne suivent jamais le même trait** (fiche 381).
//!
//! # Ce qu'il a vu
//!
//! *« parfois il y a 2 flèches au même endroit, ce serait bien de jamais en avoir et faire en
//! sorte de les décoller légèrement »* (sa note du 16/12, sur son téléphone). Deux flèches qui
//! contournent le même bloc passent par ses mêmes coins ([`super::itineraire`] : le plus court
//! chemin tourne aux coins des boîtes gonflées de l'[`ECART`]) : entre deux coins communs, leurs
//! tronçons sont **le même segment**, au bit près. On n'en voit plus qu'une.
//!
//! # Ce que font les logiciels de schémas
//!
//! libavoid (Dunnart, `orthogonal.cpp`, son « nudging ») et yFiles font de même, après coup :
//! les chemins trouvés, chaque couloir partagé se répartit entre ceux qui l'empruntent, rangés
//! pour ne pas se croiser — par l'ordre de leurs bouts —, à un écart idéal que l'étroitesse du
//! couloir réduit. Les deux ne dépendent que de la géométrie, jamais du zoom.
//!
//! # Ici
//!
//! * **Un faisceau** : les tronçons portés par la même droite et qui se chevauchent. Chacun y
//!   prend sa voie, décalée perpendiculairement.
//! * **L'ordre des voies est celui d'un plan de métro** : on suit les deux chemins au-delà du
//!   faisceau, tant qu'ils restent ensemble ; celui qui tourne d'un côté là où ils se séparent
//!   prend la voie de ce côté ([`comparer`]). Le même ordre vaut donc sur tout un couloir de
//!   plusieurs tronçons : rien ne s'y croise.
//! * **Aucune constante de plus** : un faisceau de `n` flèches occupe la largeur de l'`ECART`,
//!   centré sur le chemin le plus court — voies écartées de `ECART / (n − 1)`. Chaque voie reste
//!   ainsi à la moitié de l'`ECART` au moins du bloc qu'elle longe : elle ne le touche jamais.
//! * **Les bouts ne bougent pas, ni les coudes que la main a posés** (COUDE-2) : seuls les coins
//!   trouvés par la recherche se déplacent ([`coin`]).

#[cfg(test)]
mod tests;

use super::{Point, ECART};
use std::cmp::Ordering;
use std::collections::HashMap;

/// Ce qui est « le même point » ou « la même droite » : les coins communs sont des copies
/// exactes ; seul un tronçon qui passe par un coin aligné porte une erreur d'arrondi.
const PRES: f64 = 1e-6;

/// **Un chemin à écarter** : tous ses points, bouts compris, et ceux que la main a posés.
pub struct Chemin<'c> {
    pub points: &'c [Point],
    pub coudes: &'c [Point],
}

/// Un tronçon dans son faisceau : le chemin, son rang dans le chemin, et s'il est parcouru à
/// rebours de l'orientation du faisceau.
#[derive(Clone, Copy)]
struct Troncon {
    chemin: usize,
    rang: usize,
    rebours: bool,
}

/// **Un chemin tel que la recherche l'a rendu** : sa flèche, ses deux bouts de recherche
/// ([`super::super::Itineraire`]), ses étapes, les coudes de la main, et s'il est courbe.
pub struct Retenu<'r> {
    pub fleche: &'r str,
    pub depart: Point,
    pub etapes: &'r [Point],
    pub arrivee: Point,
    pub coudes: &'r [Point],
    pub courbe: bool,
}

/// Pour chaque flèche écartée : ses étapes cherchées, et les mêmes sur leur voie.
pub type Repartition = HashMap<String, (Vec<Point>, Vec<Point>)>;

/// **La répartition des voies** de ces chemins, tous ceux d'un cadre — **le seul calcul** : le
/// rendu et le contrôleur des agents l'appellent tous deux (🐞 146, fiche 382).
/// Une flèche courbe ne s'écarte pas (son trait n'est pas sa ligne brisée), ni une flèche droite
/// (aucun coin à déplacer). L'ordre des identifiants départage deux voies que rien d'autre ne range.
pub fn repartir(mut retenus: Vec<Retenu<'_>>) -> Repartition {
    retenus.retain(|r| !r.courbe && !r.etapes.is_empty());
    retenus.sort_unstable_by(|a, b| a.fleche.cmp(b.fleche));
    let points: Vec<Vec<Point>> = (retenus.iter())
        .map(|r| {
            let mut p = Vec::with_capacity(r.etapes.len() + 2);
            p.push(r.depart);
            p.extend_from_slice(r.etapes);
            p.push(r.arrivee);
            p
        })
        .collect();
    let chemins: Vec<Chemin<'_>> = (retenus.iter().zip(&points))
        .map(|(r, p)| Chemin {
            points: p,
            coudes: r.coudes,
        })
        .collect();
    let dedans = |v: &[Point]| v[1..v.len() - 1].to_vec();
    (retenus.iter().zip(ecarter(&chemins)))
        .filter_map(|(r, e)| Some((r.fleche.to_string(), (r.etapes.to_vec(), dedans(&e?)))))
        .collect()
}

/// **Les paires de chemins qui partagent un trait** — un tronçon porté par la même droite qu'un
/// tronçon de l'autre, et qui le chevauche : ce que l'œil prend pour une seule flèche. Les mêmes
/// faisceaux que la répartition ; chaque paire une fois, dans l'ordre des chemins.
pub fn superposes(chemins: &[Chemin<'_>]) -> Vec<(usize, usize)> {
    let mut paires: Vec<(usize, usize)> = Vec::new();
    for faisceau in faisceaux(chemins) {
        for (i, a) in faisceau.iter().enumerate() {
            for b in &faisceau[i + 1..] {
                if a.chemin != b.chemin {
                    paires.push((a.chemin.min(b.chemin), a.chemin.max(b.chemin)));
                }
            }
        }
    }
    paires.sort_unstable();
    paires.dedup();
    paires
}

/// **Les chemins écartés** : pour chacun, ses points déplacés — `None` s'il ne partage rien.
pub fn ecarter(chemins: &[Chemin<'_>]) -> Vec<Option<Vec<Point>>> {
    let mut decalages: Vec<Vec<f64>> = chemins
        .iter()
        .map(|c| vec![0.0; c.points.len().saturating_sub(1)])
        .collect();
    for faisceau in faisceaux(chemins) {
        let n = faisceau.len();
        let pas = ECART / (n - 1) as f64;
        for (voie, t) in faisceau.into_iter().enumerate() {
            let d = (voie as f64 - (n - 1) as f64 / 2.0) * pas;
            decalages[t.chemin][t.rang] = if t.rebours { -d } else { d };
        }
    }
    chemins
        .iter()
        .zip(&decalages)
        .map(|(c, d)| d.iter().any(|&x| x != 0.0).then(|| decaler(c, d)))
        .collect()
}

/// Un tronçon orienté d'un sens fixe : sa direction et son angle, sa droite, son étendue le long
/// de sa direction.
#[derive(Clone, Copy)]
struct Trait {
    troncon: Troncon,
    u: Point,
    angle: f64,
    droite: f64,
    debut: f64,
    fin: f64,
}

/// **Les faisceaux**, chacun rangé dans l'ordre de ses voies : les tronçons d'une même droite
/// qui se chevauchent, venus d'au moins deux chemins.
fn faisceaux(chemins: &[Chemin<'_>]) -> Vec<Vec<Troncon>> {
    let mut tous: Vec<Trait> = Vec::new();
    for (k, c) in chemins.iter().enumerate() {
        for (rang, s) in c.points.windows(2).enumerate() {
            let rebours = (s[1].0, s[1].1) < (s[0].0, s[0].1);
            let (p, q) = if rebours { (s[1], s[0]) } else { (s[0], s[1]) };
            let long = (q.0 - p.0).hypot(q.1 - p.1);
            if long <= PRES {
                continue;
            }
            let u = ((q.0 - p.0) / long, (q.1 - p.1) / long);
            let troncon = Troncon {
                chemin: k,
                rang,
                rebours,
            };
            tous.push(Trait {
                troncon,
                u,
                angle: u.1.atan2(u.0),
                droite: croix(u, p),
                debut: point(u, p),
                fin: point(u, p) + long,
            });
        }
    }
    // Même direction, même droite : voisins une fois triés.
    tous.sort_unstable_by(|a, b| {
        a.angle
            .total_cmp(&b.angle)
            .then(a.droite.total_cmp(&b.droite))
    });
    let mut sortie = Vec::new();
    let mut i = 0;
    while i < tous.len() {
        let mut j = i + 1;
        while j < tous.len() && meme_droite(&tous[j - 1], &tous[j]) {
            j += 1;
        }
        tous[i..j].sort_unstable_by(|a, b| a.debut.total_cmp(&b.debut));
        chevauchements(&tous[i..j], chemins, &mut sortie);
        i = j;
    }
    sortie
}

fn meme_droite(a: &Trait, b: &Trait) -> bool {
    croix(a.u, b.u).abs() <= PRES && (a.droite - b.droite).abs() <= PRES
}

/// Sur une droite, les tronçons triés par leur début : chaque suite qui se chevauche est un
/// faisceau, s'il réunit deux chemins au moins.
fn chevauchements(droite: &[Trait], chemins: &[Chemin<'_>], sortie: &mut Vec<Vec<Troncon>>) {
    let mut i = 0;
    while i < droite.len() {
        let mut fin = droite[i].fin;
        let mut j = i + 1;
        while j < droite.len() && droite[j].debut < fin - PRES {
            fin = fin.max(droite[j].fin);
            j += 1;
        }
        let mut faisceau: Vec<Troncon> = droite[i..j].iter().map(|t| t.troncon).collect();
        if faisceau.iter().any(|t| t.chemin != faisceau[0].chemin) {
            let u = droite[i].u;
            faisceau.sort_by(|a, b| comparer(chemins, u, *a, *b));
            sortie.push(faisceau);
        }
        i = j;
    }
}

/// **L'ordre de deux voies** : du côté négatif de la droite (orientée par `u`) au côté positif.
/// On suit les deux chemins au-delà du tronçon, en avant, tant qu'ils vont ensemble ; à leur
/// séparation, celui qui tourne vers le côté positif y prend sa voie. Ensemble jusqu'au bout,
/// on regarde en arrière de la même façon ; puis l'ordre des chemins, pour qu'il soit total.
fn comparer(chemins: &[Chemin<'_>], u: Point, a: Troncon, b: Troncon) -> Ordering {
    let avant = |t: Troncon| suite(chemins[t.chemin].points, t, true);
    let arriere = |t: Troncon| suite(chemins[t.chemin].points, t, false);
    separation(u, avant(a), avant(b))
        .then_with(|| separation((-u.0, -u.1), arriere(a), arriere(b)).reverse())
        .then(a.chemin.cmp(&b.chemin))
        .then(a.rang.cmp(&b.rang))
}

/// **Les points d'un chemin depuis le bout d'un tronçon**, dans un sens — sans les copier : la
/// comparaison se fait des milliers de fois par répartition.
#[derive(Clone, Copy)]
struct Suite<'c> {
    points: &'c [Point],
    depuis: usize,
    rebours: bool,
}

impl Suite<'_> {
    fn get(&self, k: usize) -> Option<Point> {
        match self.rebours {
            true => self.depuis.checked_sub(k).map(|i| self.points[i]),
            false => self.points.get(self.depuis + k).copied(),
        }
    }
}

/// La suite d'un tronçon dans le sens du faisceau (`avant`), ou à rebours.
fn suite(points: &[Point], t: Troncon, avant: bool) -> Suite<'_> {
    match avant != t.rebours {
        true => Suite {
            points,
            depuis: t.rang + 1,
            rebours: false,
        },
        false => Suite {
            points,
            depuis: t.rang,
            rebours: true,
        },
    }
}

/// Où deux suites qui partent dans la direction `u` se séparent, et laquelle tourne le plus
/// vers le côté positif. Une suite qui s'arrête, ou qui continue tout droit, ne tourne pas.
fn separation(u: Point, a: Suite<'_>, b: Suite<'_>) -> Ordering {
    let (Some(pa), Some(pb)) = (a.get(0), b.get(0)) else {
        return Ordering::Equal;
    };
    // Un chevauchement partiel : celle qui finit son tronçon la première tourne là, l'autre va
    // encore tout droit.
    let (ta, tb) = (point(u, pa), point(u, pb));
    if (ta - tb).abs() > PRES {
        let (court, depart, signe) = if ta < tb { (a, pa, 1.0) } else { (b, pb, -1.0) };
        let virage = court.get(1).map_or(0.0, |n| angle(u, depart, n));
        return (signe * virage).total_cmp(&0.0);
    }
    let (mut dir, mut v) = (u, pa);
    for k in 1.. {
        match (a.get(k), b.get(k)) {
            (Some(na), Some(nb)) if proche(na, nb) => {
                (dir, v) = (unite(v, na), na);
            }
            (na, nb) => {
                let va = na.map_or(0.0, |n| angle(dir, v, n));
                let vb = nb.map_or(0.0, |n| angle(dir, v, n));
                return va.total_cmp(&vb);
            }
        }
    }
    Ordering::Equal
}

/// **Les points d'un chemin décalés** : chaque coin cherché va à l'intersection des deux
/// tronçons décalés qui s'y rejoignent ; les bouts et les coudes de la main restent.
fn decaler(c: &Chemin<'_>, d: &[f64]) -> Vec<Point> {
    let p = c.points;
    let mut sortie = p.to_vec();
    for i in 1..p.len().saturating_sub(1) {
        if c.coudes.iter().any(|&k| proche(k, p[i])) || (d[i - 1] == 0.0 && d[i] == 0.0) {
            continue;
        }
        sortie[i] = coin(p[i - 1], p[i], p[i + 1], (d[i - 1], d[i]));
    }
    sortie
}

/// **Le coin `b` entre deux tronçons décalés** de `d` (vers leur normale positive).
///
/// * Un seul des deux est dans un faisceau : le coin glisse perpendiculairement à lui, l'autre
///   tronçon s'incline. Le prolonger jusqu'à la voie ferait passer l'entrée d'une voie
///   extérieure par le coin d'une voie intérieure — toutes visaient ce même coin.
/// * Les deux le sont (un couloir qui tourne) : l'intersection des deux voies ; ou, presque
///   alignées, si elle partait plus loin que la moitié du plus court des deux tronçons, la
///   moyenne des deux glissements — deux coins voisins ne se croisent ainsi jamais.
fn coin(a: Point, b: Point, c: Point, (d1, d2): (f64, f64)) -> Point {
    let (u1, u2) = (unite(a, b), unite(b, c));
    let (n1, n2) = (normale(u1), normale(u2));
    let p1 = (b.0 + n1.0 * d1, b.1 + n1.1 * d1);
    let p2 = (b.0 + n2.0 * d2, b.1 + n2.1 * d2);
    if d1 == 0.0 || d2 == 0.0 {
        return if d1 == 0.0 { p2 } else { p1 };
    }
    let det = croix(u1, u2);
    if det.abs() > PRES {
        // p1 + s·u1 = p2 + r·u2 : s = croix(p2 − p1, u2) / croix(u1, u2).
        let s = croix((p2.0 - p1.0, p2.1 - p1.1), u2) / det;
        let x = (p1.0 + s * u1.0, p1.1 + s * u1.1);
        let loin = (b.0 - a.0)
            .hypot(b.1 - a.1)
            .min((c.0 - b.0).hypot(c.1 - b.1))
            / 2.0;
        if (x.0 - b.0).hypot(x.1 - b.1) <= loin {
            return x;
        }
    }
    ((p1.0 + p2.0) / 2.0, (p1.1 + p2.1) / 2.0)
}

/// Le virage de `dir` vers `v → n`, de −π à π ; positif vers la normale positive.
fn angle(dir: Point, v: Point, n: Point) -> f64 {
    let w = (n.0 - v.0, n.1 - v.1);
    croix(dir, w).atan2(dir.0 * w.0 + dir.1 * w.1)
}

fn unite(a: Point, b: Point) -> Point {
    let l = (b.0 - a.0).hypot(b.1 - a.1).max(f64::MIN_POSITIVE);
    ((b.0 - a.0) / l, (b.1 - a.1) / l)
}

/// La normale positive : `croix(u, normale(u)) = 1`.
fn normale(u: Point) -> Point {
    (-u.1, u.0)
}

fn croix(a: Point, b: Point) -> f64 {
    a.0 * b.1 - a.1 * b.0
}

/// La position d'un point le long de la direction `u`.
fn point(u: Point, p: Point) -> f64 {
    u.0 * p.0 + u.1 * p.1
}

fn proche(a: Point, b: Point) -> bool {
    (a.0 - b.0).abs() <= PRES && (a.1 - b.1).abs() <= PRES
}
