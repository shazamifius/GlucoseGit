//! **Déplier une lettre** : ses courbes en segments droits, assez fins pour que l'œil et le remplissage n'y voient qu'une courbe.
//!
//! *D'après `fontdue` (`math.rs`), modifié : voir [`super`].*

use ttf_parser::{Face, GlyphId, OutlineBuilder};

/// Le corps où les segments sont fins comme il faut, en pixels, et l'écart permis : ceux de `fontdue`.
const CORPS: f32 = 40.0;
const ECART: f32 = 3.0;

/// Aucune lettre connue ne dépasse quelques carrés de large. Un fichier abîmé peut en dire des milliers, et son image prendrait alors
/// des gigaoctets : au-delà, la lettre est vide.
const CARRES: f32 = 32.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Point(pub f32, pub f32);

/// La boîte de l'encre, dans les unités de la police, l'ordonnée vers le haut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Boite {
    pub x: f32,
    pub y: f32,
    pub l: f32,
    pub h: f32,
}

/// D'un point à l'autre, depuis le coin haut gauche de la boîte, l'ordonnée vers le bas.
pub(super) type Segment = (Point, Point);

/// **Une lettre dépliée.** Un segment couché ne couvre rien : il n'y est pas.
pub(super) struct Contour {
    /// Ceux qui tombent droit, puis les autres : deux remplissages, dans cet ordre.
    pub droits: Vec<Segment>,
    pub penches: Vec<Segment>,
    pub boite: Boite,
}

/// Une espace, ou ce qui ne se lit pas.
pub(super) static VIDE: Contour = vide();

const fn vide() -> Contour {
    Contour {
        droits: Vec::new(),
        penches: Vec::new(),
        boite: Boite {
            x: 0.0,
            y: 0.0,
            l: 0.0,
            h: 0.0,
        },
    }
}

pub(super) fn deplier(face: &Face<'_>, glyphe: GlyphId, par_em: f32) -> Contour {
    let origine = Point(0.0, 0.0);
    let mut trace = Trace {
        droits: Vec::new(),
        penches: Vec::new(),
        bas: Point(f32::MAX, f32::MAX),
        haut: Point(f32::MIN, f32::MIN),
        depart: origine,
        ici: origine,
        aire: 0.0,
        aire_permise: ECART * 2.0 * (par_em / CORPS),
    };
    face.outline_glyph(glyphe, &mut trace);
    trace.finir(CARRES * par_em)
}

struct Trace {
    droits: Vec<Segment>,
    penches: Vec<Segment>,
    bas: Point,
    haut: Point,
    /// Où ce tour de la lettre a commencé, et où en est la plume.
    depart: Point,
    ici: Point,
    /// Son signe dit dans quel sens la lettre tourne.
    aire: f32,
    aire_permise: f32,
}

impl Trace {
    fn poser(&mut self, de: Point, a: Point) {
        // Exactement à la même hauteur, pas « presque » : c'est la division du remplissage qui en dépend.
        if de.1.to_bits() == a.1.to_bits() {
            return;
        }
        self.aire += (a.1 - de.1) * (a.0 + de.0);
        match de.0.to_bits() == a.0.to_bits() {
            true => self.droits.push((de, a)),
            false => self.penches.push((de, a)),
        }
        for p in [de, a] {
            self.bas = Point(self.bas.0.min(p.0), self.bas.1.min(p.1));
            self.haut = Point(self.haut.0.max(p.0), self.haut.1.max(p.1));
        }
    }

    /// **Une courbe se coupe en deux tant que le triangle de son milieu est trop gros.** L'ordre des morceaux est celui de `fontdue`,
    /// le dernier d'abord : il décide de l'ordre des additions.
    fn courber(&mut self, fin: Point, courbe: impl Fn(f32) -> Point) {
        let mut reste = vec![((self.ici, 0.0f32), (fin, 1.0f32))];
        while let Some((a, c)) = reste.pop() {
            let t = (a.1 + c.1) * 0.5;
            let (pa, pb, pc) = (a.0, courbe(t), c.0);
            let triangle = (pb.0 - pa.0) * (pc.1 - pa.1) - (pc.0 - pa.0) * (pb.1 - pa.1);
            if triangle.abs() > self.aire_permise {
                reste.push((a, (pb, t)));
                reste.push(((pb, t), c));
            } else {
                self.poser(pa, pc);
            }
        }
        self.ici = fin;
    }

    /// Les segments se rangent depuis le coin de leur boîte, tous tournés dans le même sens. Gardés longtemps, ils ne tiennent que leur place.
    fn finir(mut self, plus_grand: f32) -> Contour {
        self.droits.shrink_to_fit();
        self.penches.shrink_to_fit();
        let (bas, haut) = (self.bas, self.haut);
        let (l, h) = (haut.0 - bas.0, haut.1 - bas.1);
        // Vide, la boîte est encore à l'envers ; un nombre illisible ne passe pas non plus.
        let lisible = |v: f32| (0.0..=plus_grand).contains(&v);
        if !lisible(l) || !lisible(h) {
            return vide();
        }
        let retourner = self.aire > 0.0;
        let depuis_le_coin = |p: Point| Point(p.0 - bas.0, (p.1 - haut.1).abs());
        for (de, a) in self.droits.iter_mut().chain(&mut self.penches) {
            (*de, *a) = (depuis_le_coin(*de), depuis_le_coin(*a));
            if retourner {
                std::mem::swap(de, a);
            }
        }
        Contour {
            droits: self.droits,
            penches: self.penches,
            boite: Boite {
                x: bas.0,
                y: bas.1,
                l,
                h,
            },
        }
    }
}

impl OutlineBuilder for Trace {
    fn move_to(&mut self, x: f32, y: f32) {
        (self.depart, self.ici) = (Point(x, y), Point(x, y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.poser(self.ici, Point(x, y));
        self.ici = Point(x, y);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (a, b, c) = (self.ici, Point(x1, y1), Point(x, y));
        self.courber(c, |t| {
            let u = 1.0 - t;
            let (p, q, r) = (u * u, 2.0 * u * t, t * t);
            Point(p * a.0 + q * b.0 + r * c.0, p * a.1 + q * b.1 + r * c.1)
        });
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (a, b, c, d) = (self.ici, Point(x1, y1), Point(x2, y2), Point(x, y));
        self.courber(d, |t| {
            let u = 1.0 - t;
            let (p, q) = (u * u * u, 3.0 * (u * u) * t);
            let (r, s) = (3.0 * u * (t * t), t * t * t);
            Point(
                p * a.0 + q * b.0 + r * c.0 + s * d.0,
                p * a.1 + q * b.1 + r * c.1 + s * d.1,
            )
        });
    }

    fn close(&mut self) {
        if self.depart != self.ici {
            self.poser(self.ici, self.depart);
        }
        self.ici = self.depart;
    }
}
