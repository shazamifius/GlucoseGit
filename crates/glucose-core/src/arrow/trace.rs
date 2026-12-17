//! **Le tracé d'une flèche** : les morceaux qu'elle dessine, droits ou courbes (FLECHE-1).
//!
//! # Une seule description, pour l'œil et pour la main
//!
//! Une flèche « courbe » de Glucose Tauri passe par ses points avec une spline de
//! Catmull-Rom, écrite en cubiques de Bézier (`ArrowSvgLayer.tsx`). Mais Tauri la **vise**
//! le long de sa ligne brisée : sur une courbe ample, on clique à côté de ce qu'on voit.
//! Ici, le dessin et le clic lisent les mêmes [`Morceau`]s — la loi L4, appliquée à la
//! courbe.
//!
//! # La spline
//!
//! Chaque morceau va d'un point `p₁` au suivant `p₂`, et ses deux points de contrôle
//! regardent les voisins. Aux deux bouts, le voisin manquant est le **reflet** du point
//! intérieur (`2·p₀ − p₁`), ce qui fait partir et arriver la courbe dans l'axe de son premier
//! et de son dernier tronçon.
//!
//! Tauri donnait à chaque tronçon **la même durée** — la spline « uniforme » : `p₁ + (p₂ − p₀)/6`
//! et `p₂ − (p₃ − p₁)/6`. Elle ne tient que si les points sont à peu près également espacés. Le
//! contournement (FLECHE-5) en pose de très inégaux : à la sortie de sa carte, un tronçon de
//! 38 unités jusqu'au coin du nœud du dessous, puis un de 1 950. La tangente au coin, la moitié
//! du grand, tirait le petit en une boucle qui remontait à travers le texte de sa source (son
//! nœud « URGENT IMPORTANT », 25/11 ; fiche 152). Ici, chaque tronçon dure **la racine de sa
//! longueur** — la paramétrisation **centripète**, la seule de la famille sans rebroussement
//! ni boucle dans un tronçon (Yuksel, Schaefer et Keyser, *Parameterization and applications of
//! Catmull–Rom curves*, Computer-Aided Design 43, 2011). Des points également espacés gardent
//! exactement les nombres de Tauri : une flèche de ses documents se dessine ici à l'identique
//! tant qu'elle ne bouclait pas.
//!
//! # Aplatir sans choisir de pas — la formule de Wang
//!
//! Pour la viser, une cubique se remplace par une ligne brisée. Combien de tronçons ? Le
//! théorème de Wang le dit, pour une tolérance donnée : `n = ⌈√(¾ · M / ε)⌉`, où `M` est la
//! plus grande des deux différences secondes des points de contrôle. Au-delà de ce `n`, la
//! ligne brisée ne s'écarte **nulle part** de plus de `ε` de la courbe. Aucun nombre de
//! tronçons n'est donc choisi : il se déduit de la précision voulue, et la précision voulue
//! se déduit de l'écran (un quart de pixel).

/// Un point du monde.
pub type Point = (f64, f64);

/// Un morceau du tracé d'une flèche, en coordonnées du monde.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Morceau {
    /// Un segment de droite.
    Droit { de: Point, a: Point },
    /// Une cubique de Bézier : son départ, ses deux points de contrôle, son arrivée.
    Courbe {
        de: Point,
        c1: Point,
        c2: Point,
        a: Point,
    },
}

impl Morceau {
    /// Le point du morceau au paramètre `t` ∈ [0, 1].
    pub fn point(&self, t: f64) -> Point {
        match *self {
            Self::Droit { de, a } => (de.0 + (a.0 - de.0) * t, de.1 + (a.1 - de.1) * t),
            Self::Courbe { de, c1, c2, a } => {
                let u = 1.0 - t;
                let (k0, k1, k2, k3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                (
                    k0 * de.0 + k1 * c1.0 + k2 * c2.0 + k3 * a.0,
                    k0 * de.1 + k1 * c1.1 + k2 * c2.1 + k3 * a.1,
                )
            }
        }
    }

    /// Le milieu du morceau, **sur** le morceau : là où se posent l'étiquette et la poignée
    /// qui insère un coude. Sur un segment, c'est le milieu de Tauri ; sur une courbe, c'est
    /// un point de la courbe, et non le milieu d'une corde qui tomberait à côté du trait.
    pub fn milieu(&self) -> Point {
        self.point(0.5)
    }

    /// Le départ du morceau.
    pub fn depart(&self) -> Point {
        match *self {
            Self::Droit { de, .. } | Self::Courbe { de, .. } => de,
        }
    }

    /// L'arrivée du morceau.
    pub fn arrivee(&self) -> Point {
        match *self {
            Self::Droit { a, .. } | Self::Courbe { a, .. } => a,
        }
    }

    /// Combien de tronçons droits suffisent pour ne s'écarter nulle part de plus de
    /// `tolerance` — la formule de Wang pour une cubique. Un segment n'en demande qu'un.
    pub fn troncons(&self, tolerance: f64) -> usize {
        let Self::Courbe { de, c1, c2, a } = *self else {
            return 1;
        };
        let seconde =
            |p: Point, q: Point, r: Point| (p.0 - 2.0 * q.0 + r.0).hypot(p.1 - 2.0 * q.1 + r.1);
        let m = seconde(de, c1, c2).max(seconde(c1, c2, a));
        // Une tolérance nulle, négative ou `NaN` ne demande rien : un tronçon.
        let mesurable = tolerance > 0.0 && m.is_finite();
        if !mesurable {
            return 1;
        }
        // `0.75 = d (d − 1) / 8` pour le degré d = 3.
        ((0.75 * m / tolerance).sqrt().ceil() as usize).max(1)
    }
}

/// Les morceaux d'une flèche qui passe par ces points, droite ou courbe.
///
/// Deux points font toujours un segment, courbe ou non : il n'y a rien à courber sans
/// voisin. C'est aussi ce que fait Tauri (`!curved || n === 2`).
pub fn morceaux(points: &[Point], courbe: bool) -> Vec<Morceau> {
    if !courbe || points.len() <= 2 {
        return points
            .windows(2)
            .map(|p| Morceau::Droit { de: p[0], a: p[1] })
            .collect();
    }
    let n = points.len();
    let reflet = |p: Point, q: Point| (2.0 * p.0 - q.0, 2.0 * p.1 - q.1);
    let avant = reflet(points[0], points[1]);
    let apres = reflet(points[n - 1], points[n - 2]);
    let voisin = |i: isize| -> Point {
        if i < 0 {
            avant
        } else if i as usize >= n {
            apres
        } else {
            points[i as usize]
        }
    };
    let tangente = |i: isize| tangente(voisin(i - 1), voisin(i), voisin(i + 1));
    (0..n - 1)
        .map(|i| {
            let i = i as isize;
            let (p1, p2) = (voisin(i), voisin(i + 1));
            let (m1, m2) = (tangente(i), tangente(i + 1));
            // Une cubique d'Hermite en Bézier : un tiers de la durée du tronçon.
            let tiers = duree(p1, p2) / 3.0;
            Morceau::Courbe {
                de: p1,
                c1: (p1.0 + m1.0 * tiers, p1.1 + m1.1 * tiers),
                c2: (p2.0 - m2.0 * tiers, p2.1 - m2.1 * tiers),
                a: p2,
            }
        })
        .collect()
}

/// **La durée d'un tronçon** : la racine de sa longueur — la paramétrisation centripète.
fn duree(p: Point, q: Point) -> f64 {
    (q.0 - p.0).hypot(q.1 - p.1).sqrt()
}

/// La vitesse moyenne de `p` à `q` en `duree`. Nulle pour un tronçon nul : c'est sa limite, la
/// corde s'annulant plus vite que la racine de sa longueur — deux points confondus ne comptent
/// pour rien, sans aucun seuil.
fn vitesse(p: Point, q: Point, duree: f64) -> Point {
    if duree == 0.0 {
        return (0.0, 0.0);
    }
    ((q.0 - p.0) / duree, (q.1 - p.1) / duree)
}

/// **La tangente de la spline en `p1`**, entre ses voisins `p0` et `p2` (la pyramide de Barry et
/// Goldman dérivée en `p1`) : les vitesses des deux tronçons, moins celle qui les enjambe. Pour
/// deux tronçons de même durée, c'est `(p2 − p0) / 2` par unité de durée : les nombres de Tauri.
fn tangente(p0: Point, p1: Point, p2: Point) -> Point {
    let (d0, d1) = (duree(p0, p1), duree(p1, p2));
    let (avant, enjambee, apres) = (
        vitesse(p0, p1, d0),
        vitesse(p0, p2, d0 + d1),
        vitesse(p1, p2, d1),
    );
    (
        avant.0 - enjambee.0 + apres.0,
        avant.1 - enjambee.1 + apres.1,
    )
}

/// **Un quart de pixel, en unités du monde, à cette échelle** : la ligne brisée qui remplace une
/// courbe ne s'en distingue pas à l'écran. Le clic et le dessin la lisent tous les deux : on vise
/// exactement ce qu'on voit (fiche 403 § 1 point 5).
pub fn quart_de_pixel(scale: f64) -> f64 {
    0.25 / crate::types::Viewport::echelle_admise(scale)
}

/// **La plus grande dimension de l'écran, en unités du monde** : `pixels` à cette échelle, bornée
/// comme le modèle borne toute échelle. Le dessin et le clic la lisent tous les deux : ils coupent
/// une courbe aux mêmes endroits ([`aplatir_dans`]).
pub fn ecran_du_monde(pixels: f64, scale: f64) -> f64 {
    pixels / crate::types::Viewport::echelle_admise(scale)
}

/// La ligne brisée qui suit ces morceaux à `tolerance` près : ce qu'on vise, et ce que le dessin
/// trace à [`quart_de_pixel`] près.
pub fn aplatir(morceaux: &[Morceau], tolerance: f64) -> Vec<Point> {
    let mut points = Vec::new();
    if let Some(premier) = morceaux.first() {
        points.push(premier.depart());
    }
    for m in morceaux {
        let n = m.troncons(tolerance);
        points.extend((1..=n).map(|k| m.point(k as f64 / n as f64)));
    }
    points
}

/// Un cadre du monde : `[gauche, haut, droite, bas]`.
pub type Cadre = [f64; 4];

/// **La ligne brisée de ces morceaux, à `tolerance` près dans `cadre`** — et seulement là
/// (🐞 177).
///
/// [`aplatir`] découpe une courbe sur toute sa longueur : à l'échelle 12,5, une courbe dont les
/// points vont à 10¹⁵ demandait des centaines de millions de points pour une image, et Glucose
/// mourait faute de mémoire. Ici, une courbe qui touche `cadre` et qui est plus grande que
/// `ecran` (la plus grande dimension de l'écran, en unités du monde) se coupe en deux (de
/// Casteljau) ; une part dont l'enveloppe ne touche pas le cadre se remplace par sa corde, qui
/// reste dans l'enveloppe, donc hors du cadre ; une part qui n'est pas plus grande que l'écran
/// s'aplatit par la formule de Wang, en au plus √(4,25 · écran / ε) tronçons. Aucun seuil n'est
/// choisi : l'écran borne le travail, quelle que soit la taille du monde.
///
/// `cadre` est ce qu'on voit (l'écran grossi de la portée du trait, pour le dessin ; la bande
/// autour du pointeur, pour le clic) ; `ecran` décide seul des coupes. Le dessin et le clic, qui
/// reçoivent le même écran, coupent donc une courbe aux mêmes endroits, et visent la même ligne
/// brisée là où leurs cadres se rencontrent. Une courbe vue qui n'est pas plus grande que l'écran
/// ne se coupe jamais : sa ligne brisée est celle d'[`aplatir`], point pour point.
pub fn aplatir_dans(morceaux: &[Morceau], tolerance: f64, cadre: Cadre, ecran: f64) -> Vec<Point> {
    aplatir_sous_le_trait(morceaux, tolerance, cadre, ecran, None)
}

/// **[`aplatir_dans`], pour un trait qui peut couvrir l'écran** (🐞 183) : `plein` dit ce qu'on
/// voit (`vu`, en unités du monde) et le rayon sous lequel le trait le couvre tout entier (sa plus
/// fine demi-largeur moins un demi-pixel). Une part dont l'enveloppe, réunie à `vu`, tient dans ce
/// rayon met chaque point vu à moins de ce rayon du tracé : l'écran est plein, et le reste du
/// tracé n'y change rien. Sa corde, dans son enveloppe, le garde plein : elle la remplace. Une
/// flèche d'épaisseur 10¹² vue de près se coupait sinon en millions de morceaux, tous « vus » dans
/// un cadre grossi de 10¹⁴ pixels.
pub fn aplatir_sous_le_trait(
    morceaux: &[Morceau],
    tolerance: f64,
    cadre: Cadre,
    ecran: f64,
    plein: Option<(Cadre, f64)>,
) -> Vec<Point> {
    let mut points = Vec::new();
    if let Some(premier) = morceaux.first() {
        points.push(premier.depart());
    }
    let mut pile = Vec::new();
    for m in morceaux {
        pile.push(*m);
        // La moitié de gauche se dépile d'abord : les points sortent dans l'ordre du tracé.
        while let Some(m) = pile.pop() {
            let n = match m.decoupe(cadre, ecran, plein) {
                Decoupe::Moities(gauche, droite) => {
                    pile.push(droite);
                    pile.push(gauche);
                    continue;
                }
                Decoupe::Corde => 1,
                Decoupe::Wang => m.troncons(tolerance),
            };
            points.extend((1..=n).map(|k| m.point(k as f64 / n as f64)));
        }
    }
    points
}

/// **Ce que la loi du 177 admet** pour la ligne brisée de ces morceaux ([`aplatir_dans`], même
/// `tolerance`, même `ecran`) : le premier point, puis, par morceau, la formule de Wang d'une
/// courbe de la taille de l'écran et deux points par coupe — une coupe par moitié, de la taille du
/// morceau à celle de l'écran —, à chaque passage de la courbe dans le cadre. Une cubique coupe
/// une droite en trois points au plus, les quatre côtés du cadre en douze : elle y passe au plus
/// [`PASSAGES`] fois. Le dessin ne calcule jamais davantage ; le fuzz du dessin le vérifie à
/// chaque image (la nuit, fiche 411).
pub fn points_admis(morceaux: &[Morceau], tolerance: f64, ecran: f64) -> usize {
    let wang = (4.25 * ecran / tolerance).sqrt().ceil();
    let par_morceau = |m: &Morceau| match m {
        Morceau::Droit { .. } => 1.0,
        Morceau::Courbe { .. } => {
            let coupes = (taille(m.enveloppe()) / ecran).log2().ceil().max(0.0);
            PASSAGES * (wang + 2.0 * coupes)
        }
    };
    // Une mesure qui n'en est pas une (`NaN`) n'admet rien, et se voit.
    1 + morceaux
        .iter()
        .map(|m| par_morceau(m) as usize)
        .sum::<usize>()
}

/// Les passages d'une cubique dans un rectangle : douze traversées de ses côtés, six entrées,
/// et la courbe peut partir du dedans.
const PASSAGES: f64 = 7.0;

/// Ce que devient un morceau dans un cadre ([`aplatir_dans`]).
enum Decoupe {
    /// Ses deux moitiés, à regarder chacune.
    Moities(Morceau, Morceau),
    /// Sa corde : il est hors du cadre, ou le calcul ne le sépare plus.
    Corde,
    /// Sa ligne brisée, par la formule de Wang : il est vu, pas plus grand que l'écran.
    Wang,
}

/// La plus grande dimension d'un cadre (`NaN` s'il en a un côté).
fn taille(c: Cadre) -> f64 {
    (c[2] - c[0]).max(c[3] - c[1])
}

/// **Une part tient-elle tout ce qu'on voit sous le trait ?** La diagonale de son enveloppe
/// réunie à `vu` borne la distance de tout point vu à tout point de la part : sous `rayon`, le
/// trait couvre `vu` entier. Une enveloppe à `NaN` n'arrive pas ici : [`touche`] l'a écartée.
fn couvre(e: Cadre, vu: Cadre, rayon: f64) -> bool {
    let (l, h) = (
        e[2].max(vu[2]) - e[0].min(vu[0]),
        e[3].max(vu[3]) - e[1].min(vu[1]),
    );
    l.hypot(h) < rayon
}

/// Deux cadres se touchent-ils ? Jamais si l'un porte un `NaN` (un `min` de Rust ignore un
/// `NaN` : une enveloppe n'en porte que si tous ses points en ont un).
fn touche(a: Cadre, b: Cadre) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}

impl Morceau {
    /// Le cadre de ses points de contrôle : il contient le morceau et sa corde.
    fn enveloppe(&self) -> Cadre {
        let (de, a) = (self.depart(), self.arrivee());
        let (c1, c2) = match *self {
            Self::Droit { .. } => (de, a),
            Self::Courbe { c1, c2, .. } => (c1, c2),
        };
        let xs = [de.0, c1.0, c2.0, a.0];
        let ys = [de.1, c1.1, c2.1, a.1];
        let (min, max) = (
            |v: [f64; 4]| v.into_iter().fold(f64::INFINITY, f64::min),
            |v: [f64; 4]| v.into_iter().fold(f64::NEG_INFINITY, f64::max),
        );
        [min(xs), min(ys), max(xs), max(ys)]
    }

    /// **Ce qu'il devient dans `cadre`.** Hors du cadre, sa corde. Vu et plus grand que l'écran,
    /// ses deux moitiés (de Casteljau) — sauf si l'une n'est pas plus petite que lui : le calcul
    /// ne le sépare plus. Cela n'arrive que loin de l'origine, là où l'écart entre deux nombres
    /// du calcul dépasse l'écran (à 10³⁰⁰, 10²⁸⁴) : aucune ligne brisée n'y serait plus juste que
    /// sa corde, et la formule de Wang y demanderait 10¹⁴² tronçons. Sinon, la formule de Wang.
    fn decoupe(&self, cadre: Cadre, ecran: f64, plein: Option<(Cadre, f64)>) -> Decoupe {
        let enveloppe = self.enveloppe();
        if !touche(enveloppe, cadre) || plein.is_some_and(|(vu, r)| couvre(enveloppe, vu, r)) {
            return Decoupe::Corde;
        }
        let Self::Courbe { de, c1, c2, a } = *self else {
            return Decoupe::Wang;
        };
        let grande = taille(enveloppe);
        if grande.partial_cmp(&ecran) != Some(std::cmp::Ordering::Greater) {
            return Decoupe::Wang;
        }
        let mi = |p: Point, q: Point| ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0);
        let (p01, p12, p23) = (mi(de, c1), mi(c1, c2), mi(c2, a));
        let (p012, p123) = (mi(p01, p12), mi(p12, p23));
        let milieu = mi(p012, p123);
        let gauche = Self::Courbe {
            de,
            c1: p01,
            c2: p012,
            a: milieu,
        };
        let droite = Self::Courbe {
            de: milieu,
            c1: p123,
            c2: p23,
            a,
        };
        let progresse = |m: &Morceau| taille(m.enveloppe()) < grande;
        if progresse(&gauche) && progresse(&droite) {
            Decoupe::Moities(gauche, droite)
        } else {
            Decoupe::Corde
        }
    }
}

#[cfg(test)]
mod tests;
