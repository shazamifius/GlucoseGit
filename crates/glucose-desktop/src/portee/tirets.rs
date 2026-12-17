//! **Un tireté coupé au champ, sa phase gardée** (🐞 181, fiche 416).
//!
//! tiny-skia refuse de tireter un chemin qui compterait plus d'un million de tirets
//! (`dash.rs`, `MAX_DASH_COUNT`) : il rend « rien », et le bord disparaissait sans un mot. Au
//! zoom, un bord tireté de 7 × 10⁶ pixels y arrive (une photo en chemin, un dossier), bien avant la
//! portée de la fiche 410 (2²⁹).
//!
//! Le remède ne retient pas ce million : **on ne tirète que ce qui se voit.** Un chemin qui tient
//! dans le champ de l'image passe tel quel, à la phase 0 : aucun pixel ne change. Un chemin qui en
//! sort est coupé à ce champ, et chaque morceau visible repart **à la phase où le motif en était
//! à cet endroit du chemin entier** — tiny-skia redémarre son motif à chaque contour, il suffit de
//! le lui dire. Les tirets tombent donc exactement où ils tombaient, et un morceau ne mesure jamais
//! plus que ce que l'écran montre.
//!
//! Une ligne se coupe au champ (Liang et Barsky) ; une courbe qui le touche reste entière, une
//! courbe qui ne le touche pas n'apporte que sa longueur. La longueur se compte en `f64` : à 2²⁹
//! pixels, un `f32` n'a plus le grain d'un tiret.

use super::P;
use std::borrow::Cow;
use tiny_skia::{Path, PathBuilder, PathSegment};

/// Les morceaux d'un tireté de période `periode` à confier à tiny-skia, et la phase de chacun :
/// le chemin entier à la phase 0 s'il tient dans `champ` (gauche, haut, droite, bas, dans
/// l'espace du chemin) ; sinon ses morceaux qui le touchent. `grain` : sous cette longueur, une
/// courbe se mesure comme sa corde.
pub(crate) fn au_champ(
    chemin: &Path,
    periode: f32,
    champ: [f64; 4],
    grain: f64,
) -> Vec<(Cow<'_, Path>, f32)> {
    let b = chemin.bounds();
    let dedans = f64::from(b.left()) >= champ[0]
        && f64::from(b.top()) >= champ[1]
        && f64::from(b.right()) <= champ[2]
        && f64::from(b.bottom()) <= champ[3];
    if dedans || periode <= 0.0 {
        return vec![(Cow::Borrowed(chemin), 0.0)];
    }
    let mut c = Coupe {
        champ,
        periode: f64::from(periode),
        grain,
        s: 0.0,
        debut: (0.0, 0.0),
        dernier: (0.0, 0.0),
        en_cours: None,
        morceaux: Vec::new(),
    };
    let point = |p: tiny_skia::Point| (f64::from(p.x), f64::from(p.y));
    for segment in chemin.segments() {
        match segment {
            PathSegment::MoveTo(p) => {
                c.finir();
                (c.s, c.debut, c.dernier) = (0.0, point(p), point(p));
            }
            PathSegment::LineTo(p) => c.ligne(point(p)),
            PathSegment::QuadTo(a, p) => c.courbe(&[c.dernier, point(a), point(p)]),
            PathSegment::CubicTo(a, b, p) => {
                c.courbe(&[c.dernier, point(a), point(b), point(p)]);
            }
            PathSegment::Close => c.ligne(c.debut),
        }
    }
    c.finir();
    c.morceaux
}

/// La coupe en cours : où on en est du contour (`s`, sa longueur parcourue), et le morceau
/// visible qu'on écrit.
struct Coupe<'a> {
    champ: [f64; 4],
    periode: f64,
    grain: f64,
    s: f64,
    debut: P,
    dernier: P,
    en_cours: Option<(PathBuilder, f32)>,
    morceaux: Vec<(Cow<'a, Path>, f32)>,
}

impl Coupe<'_> {
    /// Le morceau en cours, ouvert en `depart` à la longueur `s` du contour s'il ne l'était pas.
    fn ouvrir(&mut self, depart: P, s: f64) -> &mut PathBuilder {
        let periode = self.periode;
        &mut self
            .en_cours
            .get_or_insert_with(|| {
                let mut pb = PathBuilder::new();
                pb.move_to(depart.0 as f32, depart.1 as f32);
                (pb, s.rem_euclid(periode) as f32)
            })
            .0
    }

    fn finir(&mut self) {
        if let Some((pb, phase)) = self.en_cours.take() {
            if let Some(chemin) = pb.finish() {
                self.morceaux.push((Cow::Owned(chemin), phase));
            }
        }
    }

    fn ligne(&mut self, p: P) {
        let a = self.dernier;
        let (dx, dy) = (p.0 - a.0, p.1 - a.1);
        let l = dx.hypot(dy);
        match couper(a, (dx, dy), self.champ) {
            None => self.finir(),
            Some((t0, t1)) => {
                if t0 > 0.0 {
                    self.finir();
                }
                let s = self.s + t0 * l;
                let fin = (a.0 + t1 * dx, a.1 + t1 * dy);
                self.ouvrir((a.0 + t0 * dx, a.1 + t0 * dy), s)
                    .line_to(fin.0 as f32, fin.1 as f32);
                if t1 < 1.0 {
                    self.finir();
                }
            }
        }
        (self.s, self.dernier) = (self.s + l, p);
    }

    fn courbe(&mut self, points: &[P]) {
        let [x0, y0, x1, y1] = points.iter().fold(
            [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ],
            |[a, b, c, d], &(x, y)| [a.min(x), b.min(y), c.max(x), d.max(y)],
        );
        let k = self.champ;
        if x1 < k[0] || y1 < k[1] || x0 > k[2] || y0 > k[3] {
            self.finir();
        } else {
            let s = self.s;
            let f = |p: P| (p.0 as f32, p.1 as f32);
            let pb = self.ouvrir(points[0], s);
            match *points {
                [_, a, p] => pb.quad_to(f(a).0, f(a).1, f(p).0, f(p).1),
                [_, a, b, p] => pb.cubic_to(f(a).0, f(a).1, f(b).0, f(b).1, f(p).0, f(p).1),
                _ => {}
            }
        }
        self.s += longueur(points, self.grain, 0);
        self.dernier = points[points.len() - 1];
    }
}

/// **Liang et Barsky** : la part `[t0, t1]` du segment `a + t·d` (t de 0 à 1) dans `champ`.
fn couper(a: P, d: P, champ: [f64; 4]) -> Option<(f64, f64)> {
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (p, q) in [
        (-d.0, a.0 - champ[0]),
        (d.0, champ[2] - a.0),
        (-d.1, a.1 - champ[1]),
        (d.1, champ[3] - a.1),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else if p < 0.0 {
            t0 = t0.max(q / p);
        } else {
            t1 = t1.min(q / p);
        }
    }
    (t0 < t1).then_some((t0, t1))
}

/// **La longueur d'une courbe de Bézier** (de degré 2 ou 3) : coupée en deux (de Casteljau)
/// jusqu'à ce que sa corde et son polygone diffèrent de moins de `grain`, puis l'estimation de
/// Gravesen, `(2·corde + (n − 1)·polygone) / (n + 1)`.
fn longueur(points: &[P], grain: f64, profondeur: u32) -> f64 {
    let d = |a: P, b: P| (b.0 - a.0).hypot(b.1 - a.1);
    let corde = d(points[0], points[points.len() - 1]);
    let polygone: f64 = points.windows(2).map(|w| d(w[0], w[1])).sum();
    if polygone - corde <= grain || profondeur >= 24 {
        let n = (points.len() - 1) as f64;
        return (2.0 * corde + (n - 1.0) * polygone) / (n + 1.0);
    }
    let milieu = |a: P, b: P| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    // De Casteljau à t = 1/2 : les deux moitiés, chacune de même degré.
    let mut rangs = vec![points.to_vec()];
    while rangs[rangs.len() - 1].len() > 1 {
        let r = &rangs[rangs.len() - 1];
        rangs.push(r.windows(2).map(|w| milieu(w[0], w[1])).collect());
    }
    let gauche: Vec<P> = rangs.iter().map(|r| r[0]).collect();
    let droite: Vec<P> = rangs.iter().rev().map(|r| r[r.len() - 1]).collect();
    longueur(&gauche, grain, profondeur + 1) + longueur(&droite, grain, profondeur + 1)
}

#[cfg(test)]
#[path = "tirets_tests.rs"]
mod tests;
