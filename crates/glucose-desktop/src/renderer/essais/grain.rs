//! **Le grain, à l'écran** (fiche 717). Mesuré dans ses images : il suit les couleurs du dégradé, un seul tirage fait les trois
//! couleurs, deux points voisins se ressemblent un peu et deux points plus loin plus du tout.
//!
//! * **Il suit les couleurs** : chaque point lit la lumière quelques pixels à côté. Il ne peut donc en montrer aucune autre.
//! * **Il est accroché au bloc, à taille constante** : une petite image de bruit, lue à deux échelles du simple au double, qui se
//!   relaient selon le zoom. Collé à l'écran, il resterait en place comme une vitre sale ; collé au bloc seul, il grossirait.
//! * **Rien ne bouge quand rien ne bouge** : aucune horloge n'y entre.

use crate::essais::grain::Grain;
use std::f32::consts::FRAC_PI_2;
use std::sync::OnceLock;

/// Le côté de l'image de bruit, et combien de ses points font un grain.
pub(crate) const COTE: usize = 512;
const PAR_GRAIN: f32 = 2.0;
/// Le bruit est adouci sur le premier rayon, puis creusé du second : fin et net, jamais flou. En points de l'image.
const FIN: f32 = 1.2;
const LARGE: f32 = 2.6;
const CREUX: f32 = 0.75;
/// Un octet va de `-PLEIN` à `PLEIN` écarts-types.
pub(crate) const PLEIN: f32 = 4.0;

/// **Le grain d'une lumière**, calculé une fois par image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Reglage {
    /// Combien de points de bruit fait une unité du tableau, à la plus grosse des deux échelles.
    texels: f32,
    /// La part de chacune, et où chacune commence dans l'image.
    parts: [f32; 2],
    departs: [f32; 2],
    /// Le saut, en unités du tableau ; la force ; et combien ce qui brûle la perd.
    pub(super) saut: f32,
    pub(super) force: f32,
    pub(super) perte: f32,
}

impl Reglage {
    /// Pour une lumière dont une unité fait tant de pixels, sur un écran de cette densité.
    pub(crate) fn pour(choix: Grain, unite: f32, densite: f32) -> Self {
        let [saut, force, perte] = choix.sorte.loi();
        // Un grain plus petit qu'un pixel scintillerait.
        let cote = (choix.cote() * densite).max(1.0);
        let niveau = (unite / cote).log2();
        let bas = niveau.floor();
        let relais = (niveau - bas) * FRAC_PI_2;
        let depart = |n: f32| (37.0 * n).rem_euclid(COTE as f32);
        Self {
            texels: PAR_GRAIN * bas.exp2(),
            // La somme de leurs carrés vaut un : le contraste ne change pas pendant le relais.
            parts: [relais.cos(), relais.sin()],
            departs: [depart(bas), depart(bas + 1.0)],
            // De loin, la lumière est petite : le saut rapetisse avec elle.
            saut: saut * choix.poids() * densite.min(unite) / unite,
            force: force * choix.poids(),
            perte,
        }
    }

    /// Le grain en ce point du bloc : de combien sauter, à droite et en bas, puis sa clarté. Trois gaussiennes d'écart-type un.
    pub(super) fn en(&self, (x, y): (f32, f32)) -> [f32; 3] {
        let lire = |echelle: f32, depart: f32| {
            let s = self.texels * echelle;
            bruit().lire(x * s + depart, y * s + depart)
        };
        let (gros, fin) = (lire(1.0, self.departs[0]), lire(2.0, self.departs[1]));
        std::array::from_fn(|c| gros[c] * self.parts[0] + fin[c] * self.parts[1])
    }

    /// Ce que le nuanceur lit.
    pub(super) fn en_vecteurs(&self) -> [[f32; 4]; 2] {
        [
            [
                self.parts[0],
                self.parts[1],
                self.departs[0],
                self.departs[1],
            ],
            [self.texels, self.saut, self.force, self.perte],
        ]
    }
}

/// **L'image de bruit** : trois tirages dans le rouge, le vert et le bleu, qui se répètent sans couture.
pub(crate) struct Bruit(Vec<u8>);

/// Elle se fait à la première lumière, et ne change plus.
pub(crate) fn bruit() -> &'static Bruit {
    static BRUIT: OnceLock<Bruit> = OnceLock::new();
    BRUIT.get_or_init(Bruit::tirer)
}

impl Bruit {
    pub(crate) fn octets(&self) -> &[u8] {
        &self.0
    }

    fn tirer() -> Self {
        let tirages: [Vec<u8>; 3] = std::thread::scope(|s| {
            let fils = [0, 1, 2].map(|canal| s.spawn(move || tirage(canal)));
            fils.map(|f| f.join().unwrap_or_else(|_| vec![128; COTE * COTE]))
        });
        let [r, v, b] = &tirages;
        let points = r.iter().zip(v).zip(b);
        Self(points.flat_map(|((r, v), b)| [*r, *v, *b, 255]).collect())
    }

    /// Entre quatre points, comme le ferait la carte graphique.
    fn lire(&self, x: f32, y: f32) -> [f32; 3] {
        let (x, y) = (x - 0.5, y - 0.5);
        let (i, j) = (x.floor(), y.floor());
        let (u, v) = (x - i, y - j);
        let rang = |t: f32| (t as i64).rem_euclid(COTE as i64) as usize;
        let point = |i: f32, j: f32| 4 * (rang(j) * COTE + rang(i));
        let quatre = [
            (point(i, j), (1.0 - u) * (1.0 - v)),
            (point(i + 1.0, j), u * (1.0 - v)),
            (point(i, j + 1.0), (1.0 - u) * v),
            (point(i + 1.0, j + 1.0), u * v),
        ];
        std::array::from_fn(|c| {
            let somme: f32 = quatre
                .iter()
                .map(|(p, w)| f32::from(self.0[p + c]) * w)
                .sum();
            (somme / 127.5 - 1.0) * PLEIN
        })
    }
}

/// Un bruit blanc, adouci, creusé, et ramené à un écart-type de un.
fn tirage(canal: usize) -> Vec<u8> {
    let blanc: Vec<f32> = (0..COTE * COTE)
        .map(|i| gauss(brasser((i % COTE) as i32, (i / COTE + canal * COTE) as i32)))
        .collect();
    let (fin, large) = (adoucir(&blanc, FIN), adoucir(&blanc, LARGE));
    let creuse: Vec<f32> = fin.iter().zip(&large).map(|(f, l)| f - CREUX * l).collect();
    let variance = creuse.iter().map(|v| v * v).sum::<f32>() / creuse.len() as f32;
    let k = 127.5 / (PLEIN * variance.sqrt());
    creuse
        .iter()
        .map(|v| (127.5 + v * k).round() as u8)
        .collect()
}

/// Un flou gaussien de ce rayon ; l'image se referme sur elle-même.
fn adoucir(image: &[f32], rayon: f32) -> Vec<f32> {
    let loin = (4.0 * rayon).ceil() as isize;
    let brut: Vec<f32> = (-loin..=loin)
        .map(|d| (-(d * d) as f32 / (2.0 * rayon * rayon)).exp())
        .collect();
    let total: f32 = brut.iter().sum();
    let tour = |i: usize, d: isize| (i as isize + d) as usize & (COTE - 1);
    let passe = |image: &[f32], pas: (isize, isize)| -> Vec<f32> {
        (0..COTE * COTE)
            .map(|k| {
                let (x, y) = (k % COTE, k / COTE);
                let somme: f32 = (-loin..=loin)
                    .zip(&brut)
                    .map(|(d, w)| image[tour(y, d * pas.1) * COTE + tour(x, d * pas.0)] * w)
                    .sum();
                somme / total
            })
            .collect()
    };
    passe(&passe(image, (1, 0)), (0, 1))
}

/// Le numéro d'un point, brassé : le même sur les deux voies, au bit près.
fn brasser(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

/// Quatre octets additionnés : à peu près une gaussienne d'écart-type un.
fn gauss(h: u32) -> f32 {
    let somme: u32 = h.to_le_bytes().iter().map(|&o| u32::from(o)).sum();
    (somme as f32 / 255.0 - 2.0) * 1.732_050_8
}

/// **Contre les bandes** : moins d'un niveau, au hasard, à chaque pixel d'écran. Un dégradé sombre n'a que quelques niveaux à lui ;
/// sans cela, on en voit les marches.
pub(super) fn contre_les_bandes((x, y): (f32, f32)) -> f32 {
    let h = brasser(x.floor() as i32, y.floor() as i32);
    ((h & 0xFFFF) as f32 / 65_536.0 - 0.5) / 255.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le grain à cette échelle, lu au milieu des pixels d'un carré de 200, loin du coin du bloc.
    fn champ(unite: f32, densite: f32) -> Vec<f32> {
        let r = Reglage::pour(Grain::default(), unite, densite);
        let pixel = |i: usize| (400 + i) as f32 + 0.5;
        (0..200 * 200)
            .map(|k| r.en((pixel(k % 200) / unite, pixel(k / 200) / unite))[2])
            .collect()
    }

    fn accord(a: &[f32], b: &[f32]) -> f32 {
        let somme = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(p, q)| p * q).sum::<f32>();
        somme(a, b) / (somme(a, a) * somme(b, b)).sqrt()
    }

    /// **À tout zoom, la même matière** : son contraste ne bouge pas, deux voisins se ressemblent un peu, deux points plus loin
    /// plus du tout. Mesuré dans ses images : 0,2 à 0,5, puis rien.
    #[test]
    fn essais_717_le_grain_garde_sa_taille_et_son_contraste() {
        for unite in [0.2, 0.31, 0.5, 0.7, 1.0, 1.4, 1.9, 2.6, 7.3] {
            let g = champ(unite, 1.0);
            let variance = g.iter().map(|v| v * v).sum::<f32>() / g.len() as f32;
            assert!(
                (0.8..1.1).contains(&variance.sqrt()),
                "{unite} : {variance}"
            );
            let voisins = accord(&g[..g.len() - 1], &g[1..]);
            let plus_loin = accord(&g[..g.len() - 3], &g[3..]);
            assert!((0.2..0.7).contains(&voisins), "{unite} : {voisins}");
            assert!(plus_loin.abs() < 0.2, "{unite} : {plus_loin}");
        }
    }

    /// **Il ne bout pas** : pendant un zoom lent, au pixel d'un téléphone, un point du tableau garde son grain d'une image à la
    /// suivante, même loin du coin du bloc.
    #[test]
    fn essais_717_le_grain_tient_au_tableau_pendant_un_zoom_lent() {
        let densite = 2.6;
        let vu = |unite: f32| -> Vec<f32> {
            let r = Reglage::pour(Grain::default(), unite, densite);
            // Mille points fixes du tableau, chacun lu dans le pixel où il tombe.
            let la = |t: f32| ((t * unite).floor() + 0.5) / unite;
            (0..1000)
                .map(|k| r.en((la(150.0 + 0.37 * k as f32), la(40.0 + 0.11 * k as f32)))[2])
                .collect()
        };
        let mut unite = densite * 0.7;
        for _ in 0..200 {
            let suivante = unite * 1.01;
            let garde = accord(&vu(unite), &vu(suivante));
            assert!(garde > 0.85, "à {unite} : {garde}");
            unite = suivante;
        }
    }
}
