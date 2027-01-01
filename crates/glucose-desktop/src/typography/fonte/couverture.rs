//! **Remplir une lettre** : chaque segment dit, dans chaque pixel qu'il traverse, de combien il change ce qui est à sa droite. La
//! somme, de gauche à droite et de haut en bas, est la part de chaque pixel que la lettre couvre.
//!
//! *D'après `fontdue` (`raster.rs`), modifié : voir [`super`]. Le sien écrit sans vérifier où ; ici, un segment faux tombe à côté.*

use super::contour::{Contour, Segment};

struct Toile {
    large: isize,
    changements: Vec<f32>,
}

/// **Un segment, sur un axe** : ses deux bouts en pixels, le pixel de chacun, et le premier bord qu'il franchit.
#[derive(Clone, Copy)]
struct Axe {
    de: f32,
    a: f32,
    depart: f32,
    arrivee: f32,
    bord: f32,
}

impl Axe {
    fn de((de, a): (f32, f32), echelle: f32, decalage: f32) -> Self {
        // Un bout posé juste sur un bord appartient au pixel que le segment traverse, pas à celui d'après : une diagonale qui passe
        // par les coins (« ˟ ») s'y joue.
        let pixel = |v: f32, sur_le_bord: bool| {
            f32::from_bits(v.to_bits().wrapping_sub(u32::from(sur_le_bord))).trunc()
        };
        let (bout, autre) = (de * echelle + decalage, a * echelle + decalage);
        let depart = pixel(bout, a < de);
        Self {
            de: bout,
            a: autre,
            depart,
            arrivee: pixel(autre, a > de),
            bord: depart + if a >= de { 1.0 } else { 0.0 },
        }
    }

    fn pixels(self) -> f32 {
        (self.depart - self.arrivee).abs()
    }
}

/// La couverture de cette lettre, de 0 à 255, dans une image de cette taille.
pub(super) fn remplir(
    contour: &Contour,
    (large, haute): (usize, usize),
    echelle: f32,
    (dx, dy): (f32, f32),
) -> Vec<u8> {
    let pixels = large * haute;
    let mut toile = Toile {
        large: large as isize,
        // Trois de plus : la somme se fait quatre par quatre.
        changements: vec![0.0; pixels + 3],
    };
    let axes = |(de, a): &Segment| {
        (
            Axe::de((de.0, a.0), echelle, dx),
            Axe::de((de.1, a.1), echelle, dy),
        )
    };
    for s in &contour.droits {
        let (x, y) = axes(s);
        toile.droit(x, y);
    }
    for s in &contour.penches {
        let (x, y) = axes(s);
        let pentes = (
            pente(s.0 .0, s.1 .0, echelle),
            pente(s.0 .1, s.1 .1, echelle),
        );
        toile.penche(x, y, pentes);
    }
    toile.somme(pixels)
}

/// De combien ce segment avance sur cet axe, et l'inverse.
fn pente(de: f32, a: f32, echelle: f32) -> (f32, f32) {
    let ecart = a - de;
    let inverse = if ecart == 0.0 { f32::MAX } else { 1.0 / ecart };
    (ecart * echelle, inverse * (1.0 / echelle))
}

impl Toile {
    fn place(&self, x: f32, y: f32) -> isize {
        (x + y * self.large as f32) as isize
    }

    /// Un segment haut de `hauteur` dans ce pixel, son milieu à `milieu` de son bord gauche : sa part ici, le reste à droite.
    /// Hors de l'image, rien : une police abîmée ne doit pas écrire ailleurs.
    fn changer(&mut self, place: isize, hauteur: f32, milieu: f32) {
        let ici = usize::try_from(place).ok();
        let deux = ici.and_then(|i| self.changements.get_mut(i..i.checked_add(2)?));
        if let Some([ici, a_droite]) = deux {
            let reste = hauteur * milieu;
            *ici += hauteur - reste;
            *a_droite += reste;
        }
    }

    fn droit(&mut self, x: Axe, y: Axe) {
        let sens = 1f32.copysign(y.a - y.de);
        let rangee = self.large * sens as isize;
        let milieu = x.de.fract();
        let (mut place, mut avant, mut bord) = (self.place(x.depart, y.depart), y.de, y.bord);
        for _ in 0..y.pixels() as u32 {
            self.changer(place, avant - bord, milieu);
            place += rangee;
            avant = bord;
            bord += sens;
        }
        self.changer(self.place(x.arrivee, y.arrivee), avant - y.a, milieu);
    }

    /// De bord en bord, celui des deux axes qui vient le premier.
    fn penche(&mut self, x: Axe, y: Axe, ((dx, par_x), (dy, par_y)): ((f32, f32), (f32, f32))) {
        let (sens_x, sens_y) = (1f32.copysign(par_x), 1f32.copysign(par_y));
        let (mut bord_x, mut bord_y) = (x.bord, y.bord);
        let (mut quand_x, mut quand_y) = (par_x * (bord_x - x.de), par_y * (bord_y - y.de));
        let (mut avant_x, mut avant_y) = (x.de, y.de);
        let mut place = self.place(x.depart, y.depart);
        for _ in 0..(x.pixels() + y.pixels()) as u32 {
            let ici = place;
            let (la_x, la_y);
            if quand_x < quand_y {
                (la_x, la_y) = (bord_x, quand_x * dy + y.de);
                quand_x += par_x.abs();
                bord_x += sens_x;
                place += sens_x as isize;
            } else {
                (la_x, la_y) = (quand_y * dx + x.de, bord_y);
                quand_y += par_y.abs();
                bord_y += sens_y;
                place += self.large * sens_y as isize;
            }
            self.changer(ici, avant_y - la_y, ((avant_x + la_x) / 2.0).fract());
            (avant_x, avant_y) = (la_x, la_y);
        }
        let fin = self.place(x.arrivee, y.arrivee);
        self.changer(fin, avant_y - y.a, ((avant_x + x.a) / 2.0).fract());
    }

    /// Quatre par quatre, dans l'ordre où `fontdue` additionne sur un PC : sur un téléphone aussi, la lettre est alors la même.
    fn somme(&self, pixels: usize) -> Vec<u8> {
        let mut image = Vec::with_capacity(self.changements.len());
        let mut avant = 0.0f32;
        for &[a, b, c, d] in self.changements.as_chunks().0 {
            let (ab, bc, cd) = (b + a, c + b, d + c);
            let sommes = [a, ab, bc + a, cd + ab].map(|s| s + avant);
            avant = sommes[3];
            image.extend(sommes.map(|s| (s * 255.9).abs() as u8));
        }
        image.truncate(pixels);
        image
    }
}
