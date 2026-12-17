//! **Ce que tiny-skia sait peindre** (🐞 180, fiche 410) : la seule porte par laquelle Glucose
//! lui remet un chemin à remplir ou à tracer.
//!
//! tiny-skia arrondit les bornes d'un chemin en `i32`, puis, pour l'anticrénelage, les décale de
//! son sur-échantillonnage (`scan/path_aa.rs`, `SUPERSAMPLE_SHIFT` = 2). Au-delà de ±2²⁹ pixels,
//! le décalage déborde : il écrivait hors de son tampon, et Glucose paniquait. Le monde de Glucose
//! (±2²³, fiche 409 § 3), vu à l'échelle la plus forte (2⁸), mesure 2³² pixels : un nœud aussi
//! grand que le monde y arrive.
//!
//! **Un chemin à portée passe tel quel** : aucun pixel ne change. Un chemin qui en sort est
//! **rabattu sur le bord du champ**, l'image grossie de ce que le trait peint hors du chemin :
//! chaque morceau qui sort d'un côté est écrasé sur ce côté. Dans le champ, le chemin ne change
//! pas (une courbe qui le traverse se coupe en deux par de Casteljau, exactement) ; dehors, ce qui
//! reste longe le bord, où rien ne se voit. Le remplissage garde son enroulement dans l'image, et
//! le trait n'y ajoute rien.
//!
//! Au-delà de la portée, un tireté perd sa phase : une forme de 2²⁹ pixels n'en montrait aucun
//! (tiny-skia refuse plus d'un million de tirets).

mod tirets;

use std::borrow::Cow;
use tiny_skia::{FillRule, Paint, Path, PathBuilder, PathSegment, Pattern, Pixmap, PixmapMut};
use tiny_skia::{PixmapPaint, PixmapRef, Point, SpreadMode, Stroke, Transform};

/// **La portée de tiny-skia**, en pixels : ce qu'un `i32` garde une fois décalé du
/// sur-échantillonnage de son anticrénelage (2 bits).
const PORTEE: f32 = (i32::MAX >> 2) as f32;

/// `fill_path`, `stroke_path` et `draw_pixmap`, à portée de tiny-skia — sans masque : Glucose
/// n'en pose aucun.
pub trait Portee {
    fn remplir(&mut self, chemin: &Path, paint: &Paint, regle: FillRule, ts: Transform);
    fn tracer(&mut self, chemin: &Path, paint: &Paint, trait_: &Stroke, ts: Transform);
    fn poser(&mut self, coin: (i32, i32), image: PixmapRef, paint: &PixmapPaint, ts: Transform);
    /// Un trait tireté (trait, vide), coupé à ce qui se voit, chaque morceau à sa phase (🐞 181).
    fn tracer_tirets(
        &mut self,
        chemin: &Path,
        paint: &Paint,
        trait_: &Stroke,
        tirets: (f32, f32),
        ts: Transform,
    );
}

impl Portee for PixmapMut<'_> {
    fn remplir(&mut self, chemin: &Path, paint: &Paint, regle: FillRule, ts: Transform) {
        let taille = (self.width(), self.height());
        if let Some(chemin) = a_portee(chemin, ts, taille, 0.0) {
            self.fill_path(&chemin, paint, regle, ts, None);
        }
    }

    fn tracer(&mut self, chemin: &Path, paint: &Paint, trait_: &Stroke, ts: Transform) {
        let taille = (self.width(), self.height());
        // Ce que le trait peint hors du chemin, à l'écran : sa demi-largeur, ses onglets.
        let deborde = trait_.width * trait_.miter_limit.max(1.0) / 2.0 * echelle(ts);
        if let Some(chemin) = a_portee(chemin, ts, taille, deborde) {
            self.stroke_path(&chemin, paint, trait_, ts, None);
        }
    }

    fn tracer_tirets(
        &mut self,
        chemin: &Path,
        paint: &Paint,
        trait_: &Stroke,
        tirets: (f32, f32),
        ts: Transform,
    ) {
        let ecran = (self.width() as f32, self.height() as f32);
        for (morceau, trait_) in tiretes(chemin, trait_, tirets, ts, (ecran, 0.0)) {
            self.tracer(&morceau, paint, &trait_, ts);
        }
    }

    /// Ce que fait `draw_pixmap` : le rectangle de l'image, rempli de son motif. Droite, l'image
    /// garde sa taille (tiny-skia la coupe à l'écran) ; transformée, son rectangle passe par
    /// [`Portee::remplir`] — tiny-skia le remplissait par `fill_path`, hors de la porte.
    fn poser(&mut self, (x, y): (i32, i32), image: PixmapRef, paint: &PixmapPaint, ts: Transform) {
        if ts.is_identity() {
            self.draw_pixmap(x, y, image, paint, ts, None);
            return;
        }
        let (l, h) = (image.width() as f32, image.height() as f32);
        let Some(rect) = tiny_skia::Rect::from_xywh(x as f32, y as f32, l, h) else {
            return;
        };
        let motif = Paint {
            shader: Pattern::new(
                image,
                SpreadMode::Pad,
                paint.quality,
                paint.opacity,
                Transform::from_translate(x as f32, y as f32),
            ),
            blend_mode: paint.blend_mode,
            anti_alias: false,
            force_hq_pipeline: false,
        };
        self.remplir(&PathBuilder::from_rect(rect), &motif, FillRule::Winding, ts);
    }
}

impl Portee for Pixmap {
    fn remplir(&mut self, chemin: &Path, paint: &Paint, regle: FillRule, ts: Transform) {
        self.as_mut().remplir(chemin, paint, regle, ts);
    }

    fn tracer(&mut self, chemin: &Path, paint: &Paint, trait_: &Stroke, ts: Transform) {
        self.as_mut().tracer(chemin, paint, trait_, ts);
    }

    fn tracer_tirets(
        &mut self,
        chemin: &Path,
        paint: &Paint,
        trait_: &Stroke,
        tirets: (f32, f32),
        ts: Transform,
    ) {
        self.as_mut()
            .tracer_tirets(chemin, paint, trait_, tirets, ts);
    }

    fn poser(&mut self, coin: (i32, i32), image: PixmapRef, paint: &PixmapPaint, ts: Transform) {
        self.as_mut().poser(coin, image, paint, ts);
    }
}

/// Le plus grand étirement de `ts`.
fn echelle(ts: Transform) -> f32 {
    let (sx, sy) = ts.get_scale();
    sx.max(sy)
}

/// Le chemin tel quel s'il est à portée ; sinon rabattu sur le champ d'une image `(w, h)`
/// grossie de `deborde` et d'un pixel d'anticrénelage, pris dans l'espace du chemin (avant `ts`).
/// `None` : rien ne s'en verrait.
fn a_portee(
    chemin: &Path,
    ts: Transform,
    (w, h): (u32, u32),
    deborde: f32,
) -> Option<Cow<'_, Path>> {
    let Some(b) = chemin.bounds().transform(ts) else {
        return Some(Cow::Borrowed(chemin)); // tiny-skia en juge, comme avant
    };
    let d = deborde + 1.0;
    if [b.left(), b.top(), b.right(), b.bottom()]
        .into_iter()
        .all(|v| a_portee_de(v, d))
    {
        return Some(Cow::Borrowed(chemin));
    }
    let champ = champ_de(ts, (w as f32, h as f32), d)?;
    rabattre(chemin, &Rabat::nouveau(champ, ts, d)).map(Cow::Owned)
}

/// **Le champ d'une image** `(w, h)` grossie de `d` pixels, pris dans l'espace du chemin (avant
/// `ts`) : gauche, haut, droite, bas. `None` : `ts` ne s'inverse pas.
fn champ_de(ts: Transform, (w, h): (f32, f32), d: f32) -> Option<[f64; 4]> {
    let (e, w, h) = (f64::from(d), f64::from(w), f64::from(h));
    let ecran = [(-e, -e), (w + e, -e), (w + e, h + e), (-e, h + e)];
    let inverse = ts.invert()?;
    let mut champ = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for (x, y) in ecran {
        let mut p = Point::from_xy(x as f32, y as f32);
        inverse.map_point(&mut p);
        let (x, y) = (f64::from(p.x), f64::from(p.y));
        champ = [
            champ[0].min(x),
            champ[1].min(y),
            champ[2].max(x),
            champ[3].max(y),
        ];
    }
    Some(champ)
}

/// **Un tireté (trait, vide), en morceaux que tiny-skia sait tireter** (🐞 181) : le chemin
/// entier à la phase 0 s'il tient dans l'écran `(w, h)` grossi de `deborde` ; sinon ses morceaux
/// visibles, chacun à la phase du motif à son départ ([`tirets::au_champ`]). Le trait de chaque
/// morceau garde tout de `trait_` sauf ses tirets.
pub(crate) fn tiretes<'a>(
    chemin: &'a Path,
    trait_: &Stroke,
    (t, v): (f32, f32),
    ts: Transform,
    (ecran, deborde): ((f32, f32), f32),
) -> Vec<(Cow<'a, Path>, Stroke)> {
    let deborde = deborde + trait_.width * trait_.miter_limit.max(1.0) / 2.0 * echelle(ts) + 1.0;
    let morceaux = match champ_de(ts, ecran, deborde) {
        Some(champ) => tirets::au_champ(chemin, t + v, champ, 0.25 / f64::from(echelle(ts))),
        None => vec![(Cow::Borrowed(chemin), 0.0)],
    };
    let avec = |phase| Stroke {
        dash: tiny_skia::StrokeDash::new(vec![t, v], phase),
        ..trait_.clone()
    };
    morceaux
        .into_iter()
        .map(|(m, phase)| (m, avec(phase)))
        .collect()
}

/// Une coordonnée d'écran, et ce que le trait peint autour, à portée de tiny-skia.
fn a_portee_de(v: f32, marge: f32) -> bool {
    v.abs() + marge < PORTEE
}

/// Ce qu'un rabat garde : les côtés du champ, la transformation vers l'écran et la marge du
/// trait (pour juger qu'une courbe est à portée), le grain sous lequel une courbe est une ligne.
struct Rabat {
    cotes: [Cote; 4],
    ts: Transform,
    marge: f32,
    grain: f64,
}

impl Rabat {
    fn nouveau(champ: [f64; 4], ts: Transform, marge: f32) -> Self {
        let cote = |axe, borne, sens| Cote { axe, borne, sens };
        Self {
            cotes: [
                cote(0, champ[0], -1.0),
                cote(1, champ[1], -1.0),
                cote(0, champ[2], 1.0),
                cote(1, champ[3], 1.0),
            ],
            ts,
            marge,
            // Un quart de pixel à l'écran : la tolérance de tiny-skia sur ses propres courbes.
            grain: 0.25 / f64::from(echelle(ts)),
        }
    }

    /// **Une courbe que tiny-skia sait peindre reste entière**, même si elle sort du champ : la
    /// couper l'aplatirait autrement, et son bord bougerait d'une fraction de pixel.
    fn tient(&self, points: &[P]) -> bool {
        points.iter().all(|&(x, y)| {
            let mut p = Point::from_xy(x as f32, y as f32);
            self.ts.map_point(&mut p);
            a_portee_de(p.x, self.marge) && a_portee_de(p.y, self.marge)
        })
    }
}

type P = (f64, f64);

#[derive(Clone, Copy, Debug)]
enum Morceau {
    Ligne(P, P),
    /// Une quadratique reste une quadratique : tiny-skia ne l'aplatit pas comme sa cubique.
    Quad(P, P, P),
    Courbe(P, P, P, P),
}

/// Un côté du champ : `axe` (0 pour x, 1 pour y) ne dépasse pas `borne` dans le sens `sens`.
#[derive(Clone, Copy)]
struct Cote {
    axe: usize,
    borne: f64,
    sens: f64,
}

impl Cote {
    fn de(p: P, axe: usize) -> f64 {
        if axe == 0 {
            p.0
        } else {
            p.1
        }
    }

    fn dehors(self, p: P) -> bool {
        self.sens * (Self::de(p, self.axe) - self.borne) > 0.0
    }

    /// Le point écrasé sur ce côté s'il le dépasse.
    fn ecraser(self, p: P) -> P {
        match (self.dehors(p), self.axe) {
            (false, _) => p,
            (true, 0) => (self.borne, p.1),
            (true, _) => (p.0, self.borne),
        }
    }
}

/// Le chemin rabattu sur le champ de `rabat`.
fn rabattre(chemin: &Path, rabat: &Rabat) -> Option<Path> {
    let pt = |p: Point| (f64::from(p.x), f64::from(p.y));
    let mut pb = PathBuilder::new();
    let mut contour = Vec::new();
    let (mut depart, mut ici) = ((0.0, 0.0), (0.0, 0.0));
    for segment in chemin.segments() {
        match segment {
            PathSegment::MoveTo(p) => {
                poser(&mut pb, &mut contour, rabat, false);
                (depart, ici) = (pt(p), pt(p));
            }
            PathSegment::LineTo(p) => contour.push(Morceau::Ligne(ici, pt(p))),
            PathSegment::QuadTo(c, p) => contour.push(Morceau::Quad(ici, pt(c), pt(p))),
            PathSegment::CubicTo(a, b, p) => {
                contour.push(Morceau::Courbe(ici, pt(a), pt(b), pt(p)));
            }
            PathSegment::Close => {
                poser(&mut pb, &mut contour, rabat, true);
                ici = depart;
                continue;
            }
        }
        if let Some(Morceau::Ligne(_, p) | Morceau::Quad(_, _, p) | Morceau::Courbe(_, _, _, p)) =
            contour.last()
        {
            ici = *p;
        }
    }
    poser(&mut pb, &mut contour, rabat, false);
    pb.finish()
}

/// Rabat un contour côté après côté, puis le pose dans `pb`.
fn poser(pb: &mut PathBuilder, contour: &mut Vec<Morceau>, rabat: &Rabat, ferme: bool) {
    if contour.is_empty() {
        return;
    }
    let mut morceaux = std::mem::take(contour);
    for &cote in &rabat.cotes {
        let mut plies = Vec::with_capacity(morceaux.len());
        for m in morceaux {
            plier(m, cote, rabat, &mut plies);
        }
        morceaux = plies;
    }
    let f = |v: f64| v as f32;
    let mut ici = None;
    for m in morceaux {
        // Une courbe gardée entière part de son vrai point, le morceau d'avant du point écrasé :
        // le pas de l'un à l'autre est perpendiculaire au côté, hors du champ.
        let (Morceau::Ligne(a, _) | Morceau::Quad(a, ..) | Morceau::Courbe(a, ..)) = m;
        match ici {
            None => pb.move_to(f(a.0), f(a.1)),
            Some(p) if p != a => pb.line_to(f(a.0), f(a.1)),
            Some(_) => {}
        }
        let fin = match m {
            Morceau::Ligne(_, p) => {
                pb.line_to(f(p.0), f(p.1));
                p
            }
            Morceau::Quad(_, c, p) => {
                pb.quad_to(f(c.0), f(c.1), f(p.0), f(p.1));
                p
            }
            Morceau::Courbe(_, a, b, p) => {
                pb.cubic_to(f(a.0), f(a.1), f(b.0), f(b.1), f(p.0), f(p.1));
                p
            }
        };
        ici = Some(fin);
    }
    if ferme {
        pb.close();
    }
}

/// Un morceau rabattu sur un côté : ce qui le dépasse y est écrasé. Une courbe qui chevauche
/// le côté se coupe jusqu'à tenir d'un côté, ou à portée, ou sous le grain — une ligne, hors de
/// l'image.
fn plier(m: Morceau, c: Cote, rabat: &Rabat, sortie: &mut Vec<Morceau>) {
    match m {
        Morceau::Ligne(a, b) => match (c.dehors(a), c.dehors(b)) {
            (false, false) => sortie.push(m),
            (true, true) => sortie.push(Morceau::Ligne(c.ecraser(a), c.ecraser(b))),
            _ => {
                let (va, vb) = (Cote::de(a, c.axe), Cote::de(b, c.axe));
                let t = (c.borne - va) / (vb - va);
                let q = (a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1));
                let q = if c.axe == 0 {
                    (c.borne, q.1)
                } else {
                    (q.0, c.borne)
                };
                sortie.push(Morceau::Ligne(c.ecraser(a), q));
                sortie.push(Morceau::Ligne(q, c.ecraser(b)));
            }
        },
        Morceau::Quad(p0, q, p2) => {
            let points = [p0, q, p2];
            if points.iter().all(|p| c.dehors(*p)) {
                sortie.push(Morceau::Ligne(c.ecraser(p0), c.ecraser(p2)));
            } else if points.iter().all(|p| !c.dehors(*p)) || rabat.tient(&points) {
                sortie.push(m);
            } else {
                // Coupée, elle devient la cubique qu'elle est, exactement.
                let vers = |a: P| (a.0 + 2.0 / 3.0 * (q.0 - a.0), a.1 + 2.0 / 3.0 * (q.1 - a.1));
                plier(
                    Morceau::Courbe(p0, vers(p0), vers(p2), p2),
                    c,
                    rabat,
                    sortie,
                );
            }
        }
        Morceau::Courbe(p0, p1, p2, p3) => {
            let points = [p0, p1, p2, p3];
            let dehors = points.iter().filter(|p| c.dehors(**p)).count();
            if dehors == 4 {
                sortie.push(Morceau::Ligne(c.ecraser(p0), c.ecraser(p3)));
            } else if dehors == 0 || rabat.tient(&points) {
                sortie.push(m);
            } else if etendue(&points) <= rabat.grain {
                plier(Morceau::Ligne(p0, p3), c, rabat, sortie);
            } else {
                let (gauche, droite) = couper(points);
                plier(gauche, c, rabat, sortie);
                plier(droite, c, rabat, sortie);
            }
        }
    }
}

/// Le plus grand côté de la boîte des points de contrôle.
fn etendue(points: &[P; 4]) -> f64 {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in points {
        (x0, y0, x1, y1) = (x0.min(p.0), y0.min(p.1), x1.max(p.0), y1.max(p.1));
    }
    (x1 - x0).max(y1 - y0)
}

/// Une cubique coupée en son milieu (de Casteljau) : deux moitiés, la même courbe.
fn couper([a, b, c, d]: [P; 4]) -> (Morceau, Morceau) {
    let mi = |p: P, q: P| ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0);
    let (ab, bc, cd) = (mi(a, b), mi(b, c), mi(c, d));
    let (abc, bcd) = (mi(ab, bc), mi(bc, cd));
    let m = mi(abc, bcd);
    (
        Morceau::Courbe(a, ab, abc, m),
        Morceau::Courbe(m, bcd, cd, d),
    )
}

#[cfg(test)]
#[path = "portee_tests.rs"]
mod tests;
