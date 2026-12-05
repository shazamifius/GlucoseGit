//! Géométrie 2D PURE — 100% Rust Standard Library (0 dépendance).

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn distance_to(&self, other: Point) -> f64 {
        f64::hypot(other.x - self.x, other.y - self.y)
    }
}

/// **Le plus grand nombre que Glucose porte** : la moitié de ce que contient un `f32`, le nombre du
/// dessin. Au-delà, un bord (position + taille) sort de ce qu'on sait dessiner et son calcul peut
/// déborder en l'infini. Ce que lit le décodeur d'octets (un document, une lettre d'un autre
/// appareil) et ce que donne une IA s'y tient — un seul seuil, qui vient du dessin.
pub const BORNE_DU_MONDE: f64 = f32::MAX as f64 / 2.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const ZERO: Self = Self {
        left: 0.0,
        top: 0.0,
        width: 0.0,
        height: 0.0,
    };

    pub fn new(left: f64, top: f64, width: f64, height: f64) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    pub fn right(&self) -> f64 {
        self.left + self.width
    }

    pub fn bottom(&self) -> f64 {
        self.top + self.height
    }

    pub fn center(&self) -> Point {
        Point::new(self.left + self.width / 2.0, self.top + self.height / 2.0)
    }

    pub fn area(&self) -> f64 {
        (self.width * self.height).abs()
    }

    pub fn contains_point(&self, p: Point) -> bool {
        p.x >= self.left && p.x <= self.right() && p.y >= self.top && p.y <= self.bottom()
    }

    /// `other` tout entier dedans, ses bords compris.
    pub fn contains_rect(&self, other: Rect) -> bool {
        self.left <= other.left
            && other.right() <= self.right()
            && self.top <= other.top
            && other.bottom() <= self.bottom()
    }

    pub fn contains_center(&self, other: Rect) -> bool {
        self.contains_point(other.center())
    }

    pub fn overlaps(&self, other: Rect) -> bool {
        self.left < other.right()
            && other.left < self.right()
            && self.top < other.bottom()
            && other.top < self.bottom()
    }

    pub fn union(&self, other: Rect) -> Rect {
        let left = self.left.min(other.left);
        let top = self.top.min(other.top);
        let right = self.right().max(other.right());
        let bottom = self.bottom().max(other.bottom());
        Rect::new(left, top, right - left, bottom - top)
    }

    pub fn corners(&self) -> [(&'static str, Point); 4] {
        [
            ("tl", Point::new(self.left, self.top)),
            ("tr", Point::new(self.right(), self.top)),
            ("bl", Point::new(self.left, self.bottom())),
            ("br", Point::new(self.right(), self.bottom())),
        ]
    }
}

/// Point dans un rectangle ancré en haut-gauche.
pub fn in_rect(px: f64, py: f64, x: f64, y: f64, w: f64, h: f64) -> bool {
    px >= x && px <= x + w && py >= y && py <= y + h
}

/// Point dans un rectangle ancré au CENTRE et pivoté de `rot` radians.
pub fn in_rotated_box(px: f64, py: f64, cx: f64, cy: f64, w: f64, h: f64, rot: f64) -> bool {
    let mut dx = px - cx;
    let mut dy = py - cy;
    if rot != 0.0 {
        // cos est pair : seul le sinus change de signe quand on défait la rotation.
        let c = rot.cos();
        let s = -rot.sin();
        let rx = dx * c - dy * s;
        let ry = dx * s + dy * c;
        dx = rx;
        dy = ry;
    }
    dx.abs() <= w / 2.0 && dy.abs() <= h / 2.0
}

/// Point dans la BANDE de bord d'un rectangle (dedans ET dehors de `band` px).
pub fn on_rect_edge(px: f64, py: f64, x: f64, y: f64, w: f64, h: f64, band: f64) -> bool {
    let outer = px >= x - band && px <= x + w + band && py >= y - band && py <= y + h + band;
    if !outer {
        return false;
    }
    if w <= band * 2.0 || h <= band * 2.0 {
        return true;
    }
    let inner = px >= x + band && px <= x + w - band && py >= y + band && py <= y + h - band;
    !inner
}

/// Intersection de deux segments [p1, p2] et [p3, p4].
pub fn lines_intersect(p1: Point, p2: Point, p3: Point, p4: Point) -> bool {
    let det = (p2.x - p1.x) * (p4.y - p3.y) - (p2.y - p1.y) * (p4.x - p3.x);
    if det.abs() < 1e-9 {
        return false;
    }
    let lambda = ((p4.y - p3.y) * (p4.x - p1.x) + (p3.x - p4.x) * (p4.y - p1.y)) / det;
    let gamma = ((p1.y - p2.y) * (p4.x - p1.x) + (p2.x - p1.x) * (p4.y - p1.y)) / det;
    (0.0..1.0).contains(&lambda) && (0.0..1.0).contains(&gamma)
}

/// Intersection d'un segment [p1, p2] avec un rectangle.
pub fn line_intersects_rect(p1: Point, p2: Point, r: Rect) -> bool {
    let tl = Point::new(r.left, r.top);
    let tr = Point::new(r.right(), r.top);
    let bl = Point::new(r.left, r.bottom());
    let br = Point::new(r.right(), r.bottom());

    if lines_intersect(p1, p2, tl, tr)
        || lines_intersect(p1, p2, tr, br)
        || lines_intersect(p1, p2, br, bl)
        || lines_intersect(p1, p2, bl, tl)
    {
        return true;
    }

    r.contains_point(p1) || r.contains_point(p2)
}

/// La distance d'un point au segment `[a, b]`.
///
/// Le point est projeté sur la droite portée par le segment, puis la projection est ramenée
/// **entre** `a` et `b` : au-delà, c'est l'extrémité qui est le point le plus proche. Un
/// segment de longueur nulle se réduit à son point, sans division par zéro.
pub fn distance_to_segment(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (abx, aby) = (b.0 - a.0, b.1 - a.1);
    let long2 = abx * abx + aby * aby;
    if long2 <= f64::EPSILON {
        return f64::hypot(p.0 - a.0, p.1 - a.1);
    }
    let t = (((p.0 - a.0) * abx + (p.1 - a.1) * aby) / long2).clamp(0.0, 1.0);
    f64::hypot(p.0 - (a.0 + t * abx), p.1 - (a.1 + t * aby))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_point_distance() {
        let a = Point::new(0.0, 0.0);
        let b = Point::new(3.0, 4.0);
        assert!((a.distance_to(b) - 5.0).abs() < 1e-9);
    }

    #[test]
    fn test_rect_contains_and_overlaps() {
        let r1 = Rect::new(0.0, 0.0, 100.0, 100.0);
        assert!(r1.contains_point(Point::new(50.0, 50.0)));
        assert!(!r1.contains_point(Point::new(150.0, 50.0)));

        let r2 = Rect::new(50.0, 50.0, 100.0, 100.0);
        assert!(r1.overlaps(r2));

        let r3 = Rect::new(200.0, 200.0, 50.0, 50.0);
        assert!(!r1.overlaps(r3));
    }

    #[test]
    fn test_rotated_box() {
        // Carré 100x100 centré en (100, 100), rotation 0
        assert!(in_rotated_box(
            100.0, 100.0, 100.0, 100.0, 100.0, 100.0, 0.0
        ));
        assert!(in_rotated_box(
            140.0, 140.0, 100.0, 100.0, 100.0, 100.0, 0.0
        ));
        assert!(!in_rotated_box(
            160.0, 100.0, 100.0, 100.0, 100.0, 100.0, 0.0
        ));
    }

    #[test]
    fn test_on_rect_edge() {
        // Rectangle de 0,0 à 100,100 avec bande de 10px
        // Sur le bord intérieur
        assert!(on_rect_edge(5.0, 50.0, 0.0, 0.0, 100.0, 100.0, 10.0));
        // Sur le bord extérieur
        assert!(on_rect_edge(-5.0, 50.0, 0.0, 0.0, 100.0, 100.0, 10.0));
        // Plein centre -> pas sur le bord
        assert!(!on_rect_edge(50.0, 50.0, 0.0, 0.0, 100.0, 100.0, 10.0));
    }

    /// **Le plus grand nombre du monde tient dans un `f32`** : le seuil vient du dessin.
    #[test]
    fn la_borne_du_monde_tient_dans_un_f32() {
        assert!((BORNE_DU_MONDE as f32).is_finite());
        assert!(((BORNE_DU_MONDE * 2.0) as f32).is_finite());
        assert!((BORNE_DU_MONDE * 2.0 - f32::MAX as f64).abs() < 1.0e30);
    }

    #[test]
    fn l_aire_est_largeur_fois_hauteur() {
        assert_eq!(Rect::new(1.0, 2.0, 3.0, 4.0).area(), 12.0);
    }

    /// Deux rectangles qui se touchent par un bord ne se chevauchent pas.
    #[test]
    fn des_rectangles_qui_se_touchent_ne_se_chevauchent_pas() {
        let a = Rect::new(0.0, 0.0, 10.0, 10.0);
        assert!(!a.overlaps(Rect::new(10.0, 0.0, 10.0, 10.0)));
        assert!(!Rect::new(10.0, 0.0, 10.0, 10.0).overlaps(a));
        assert!(!a.overlaps(Rect::new(0.0, 10.0, 10.0, 10.0)));
        assert!(!Rect::new(0.0, 10.0, 10.0, 10.0).overlaps(a));
    }

    /// Une boîte longue (100 × 20) pivotée : le long de son axe on y est, de l'autre côté non.
    #[test]
    fn la_boite_pivotee_se_lit_dans_son_repere() {
        let q = std::f64::consts::FRAC_PI_2;
        assert!(in_rotated_box(0.0, 40.0, 0.0, 0.0, 100.0, 20.0, q));
        assert!(!in_rotated_box(40.0, 0.0, 0.0, 0.0, 100.0, 20.0, q));
        let t = std::f64::consts::FRAC_PI_6;
        let (c, s) = (t.cos() * 45.0, t.sin() * 45.0);
        assert!(in_rotated_box(c, s, 0.0, 0.0, 100.0, 20.0, t));
        assert!(!in_rotated_box(c, -s, 0.0, 0.0, 100.0, 20.0, t));
        // Plus loin sur l'axe que la demi-longueur : dehors.
        let (lc, ls) = (t.cos() * 60.0, t.sin() * 60.0);
        assert!(!in_rotated_box(lc, ls, 0.0, 0.0, 100.0, 20.0, t));
        assert!(in_rotated_box(c + 5.0, s + 5.0, 5.0, 5.0, 100.0, 20.0, t));
    }

    /// Un rectangle pile deux fois plus étroit que la bande n'a que du bord, dans l'un ou l'autre sens.
    #[test]
    fn un_rectangle_etroit_n_est_que_bord() {
        assert!(on_rect_edge(8.0, 50.0, 0.0, 0.0, 16.0, 100.0, 8.0));
        assert!(on_rect_edge(50.0, 8.0, 0.0, 0.0, 100.0, 16.0, 8.0));
        assert!(!on_rect_edge(50.0, 50.0, 0.0, 0.0, 100.0, 100.0, 8.0));
        // Les quatre bandes d'un grand rectangle.
        for (px, py) in [(3.0, 50.0), (97.0, 50.0), (50.0, 3.0), (50.0, 97.0)] {
            assert!(on_rect_edge(px, py, 0.0, 0.0, 100.0, 100.0, 8.0));
        }
    }

    fn pt(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    /// Deux segments se croisent si, et seulement si, leur point commun est sur l'un ET sur l'autre.
    #[test]
    fn deux_segments_se_croisent_dans_leurs_deux_bornes() {
        let (a, b) = (pt(0.0, 0.0), pt(10.0, 4.0));
        let (c, d) = (pt(2.0, -3.0), pt(6.0, 9.0));
        assert!(lines_intersect(a, b, c, d));
        assert!(lines_intersect(b, a, d, c));
        assert!(lines_intersect(c, d, a, b));
        assert!(lines_intersect(
            pt(0.0, 0.0),
            pt(8.0, 2.0),
            pt(7.0, -3.0),
            pt(3.0, 5.0)
        ));
        // Le second segment s'arrête avant la droite du premier.
        assert!(!lines_intersect(a, b, c, pt(3.0, -1.0)));
        // Le premier s'arrête avant la droite du second (elles se coupent en x = 3,46).
        assert!(!lines_intersect(a, pt(2.0, 0.8), c, d));
        // Parallèles, puis alignés.
        assert!(!lines_intersect(
            a,
            pt(10.0, 5.0),
            pt(0.0, 1.0),
            pt(10.0, 6.0)
        ));
        assert!(!lines_intersect(
            a,
            pt(4.0, 0.0),
            pt(6.0, 0.0),
            pt(9.0, 0.0)
        ));
    }

    /// Un segment touche un rectangle : par chacun de ses quatre bords, ou parce qu'il est dedans.
    #[test]
    fn un_segment_touche_un_rectangle_par_chaque_bord() {
        let r = Rect::new(0.0, 0.0, 10.0, 10.0);
        for dehors in [pt(-5.0, 4.0), pt(15.0, 4.0), pt(4.0, -5.0), pt(4.0, 15.0)] {
            assert!(line_intersects_rect(pt(5.0, 5.0), dehors, r));
            assert!(line_intersects_rect(dehors, pt(5.0, 5.0), r));
        }
        // Traverse de part en part, sans y finir.
        assert!(line_intersects_rect(pt(-5.0, 5.0), pt(15.0, 5.5), r));
        assert!(line_intersects_rect(pt(4.0, -5.0), pt(5.0, 15.0), r));
        // Tout entier dedans.
        assert!(line_intersects_rect(pt(2.0, 2.0), pt(8.0, 3.0), r));
        // Dehors, sans le toucher.
        assert!(!line_intersects_rect(pt(-5.0, -5.0), pt(-1.0, 20.0), r));
        assert!(!line_intersects_rect(pt(11.0, 0.0), pt(20.0, 10.0), r));
        // Finit pile sur le bord.
        assert!(line_intersects_rect(pt(-5.0, 5.0), pt(0.0, 5.0), r));
        assert!(line_intersects_rect(pt(0.0, 5.0), pt(-5.0, 5.0), r));
    }
}
