//! **Le grain, à l'écran** (fiches 717, 723, 726). Mesuré dans ses images : il suit les couleurs du dégradé, un seul tirage fait les
//! trois couleurs, et deux points voisins ne se ressemblent pas.
//!
//! * **Un grain, un point de l'écran, jamais plus**, à tout zoom, au téléphone comme au bureau. Chaque point de l'écran lit un seul
//!   point de l'image de bruit, jamais un mélange de quatre : un mélange se voit comme un flou.
//! * **Il suit les couleurs** : chaque point lit la lumière un peu à côté. Il ne peut donc en montrer aucune autre. Ce saut se compte
//!   en unités du tableau, comme la lumière : le même mélange de couleurs à tout zoom, sur tout écran (fiche 731).
//! * **Il est accroché au bloc** : l'image de bruit se lit à deux échelles voisines, qui se relaient selon le zoom. Collé à
//!   l'écran, il resterait en place comme une vitre sale ; collé au bloc seul, il grossirait.
//! * **Tout se compte en entiers**, depuis le pixel où le bloc commence : les deux voies lisent le même point, si loin qu'on soit du
//!   bloc. Un compte qui déborde retombe juste, l'image se répétant tous les 512 points.
//! * **Rien ne bouge quand rien ne bouge** : aucune horloge n'y entre.

use crate::essais::grain::Grain;
use std::f32::consts::FRAC_PI_2;
use std::sync::OnceLock;

/// Le côté de l'image de bruit.
pub(crate) const COTE: usize = 512;
/// D'une échelle du relais à la suivante.
const PAS: f32 = 1.25;
/// De combien l'image de bruit tourne d'une échelle à la suivante : deux copies d'un même bruit, presque à la même taille,
/// dessineraient sinon des tourbillons.
const TOUR: f32 = 2.4;
/// Combien d'entiers font un point de l'image.
const FIN: f32 = 65_536.0;
/// Le bruit est creusé sur ce rayon, en points : de cette part, chaque point s'écarte de ses voisins.
const LARGE: f32 = 1.1;
const CREUX: f32 = 0.6;
/// Deux échelles voisines ne commencent pas au même endroit de l'image.
const ECART: i32 = 37;
/// Un octet va de `-PLEIN` à `PLEIN` écarts-types.
pub(crate) const PLEIN: f32 = 4.0;

/// **Le grain d'une lumière**, calculé une fois par image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Reglage {
    /// De combien chacune des deux échelles avance dans l'image de bruit, par point d'écran, à droite et en bas.
    axes: [[i32; 2]; 2],
    /// La part de chacune, et où la première commence dans l'image.
    parts: [f32; 2],
    depart: i32,
    /// Le saut, en unités du tableau ; la force ; et combien ce qui brûle la perd.
    pub(super) saut: f32,
    pub(super) force: f32,
    pub(super) perte: f32,
}

impl Reglage {
    /// Pour une lumière dont une unité fait tant de pixels.
    pub(crate) fn pour(choix: Grain, unite: f32) -> Self {
        let [saut, force, perte] = choix.sorte.loi();
        let niveau = unite.log(PAS);
        // La première échelle avance d'un point au moins par point d'écran : aucun tirage n'en couvre deux.
        let bas = niveau.floor() + 1.0;
        let relais = (niveau + 1.0 - bas) * FRAC_PI_2;
        let axe = |n: f32| {
            let (s, c) = (TOUR * n).sin_cos();
            [c, s].map(|v| (v * PAS.powf(n) / unite * FIN).round() as i32)
        };
        Self {
            axes: [axe(bas), axe(bas + 1.0)],
            // La somme de leurs carrés vaut un : le contraste ne change pas pendant le relais.
            parts: [relais.cos(), relais.sin()],
            depart: (ECART * bas as i32).rem_euclid(COTE as i32),
            saut: saut * choix.poids(),
            force: force * choix.poids(),
            perte,
        }
    }

    /// Le grain de ce point de l'écran, compté depuis celui où le bloc commence : de combien sauter, à droite et en bas, puis sa
    /// clarté. Trois gaussiennes d'écart-type un.
    pub(super) fn en(&self, (x, y): (i32, i32)) -> [f32; 3] {
        // Le milieu du point : d'où le double, et un cran de plus au décalage.
        let (x, y) = (2 * x + 1, 2 * y + 1);
        let lire = |[c, s]: [i32; 2], depart: i32| {
            let i = x.wrapping_mul(c).wrapping_sub(y.wrapping_mul(s)) >> 17;
            let j = x.wrapping_mul(s).wrapping_add(y.wrapping_mul(c)) >> 17;
            bruit().lire(i + depart, j + depart)
        };
        let gros = lire(self.axes[0], self.depart);
        let fin = lire(self.axes[1], self.depart + ECART);
        std::array::from_fn(|c| gros[c] * self.parts[0] + fin[c] * self.parts[1])
    }

    /// Ce que le nuanceur lit : les deux échelles ; puis la première part et le reste. Ces entiers tiennent dans un flottant.
    pub(super) fn en_vecteurs(&self) -> [[f32; 4]; 2] {
        let [[a, b], [c, d]] = self.axes;
        [
            [a, b, c, d].map(|v| v as f32),
            [self.parts[0], self.saut, self.force, self.perte],
        ]
    }

    /// Et la seconde part, puis le départ : ils se logent où une lumière avait de la place.
    pub(super) fn part_et_depart(&self) -> (f32, f32) {
        (self.parts[1], self.depart as f32)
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

    fn lire(&self, i: i32, j: i32) -> [f32; 3] {
        let rang = |t: i32| t as usize & (COTE - 1);
        let ici = 4 * (rang(j) * COTE + rang(i));
        std::array::from_fn(|c| (f32::from(self.0[ici + c]) / 127.5 - 1.0) * PLEIN)
    }
}

/// Un bruit blanc, creusé, et ramené à un écart-type de un.
fn tirage(canal: usize) -> Vec<u8> {
    let blanc: Vec<f32> = (0..COTE * COTE)
        .map(|i| gauss(brasser((i % COTE) as i32, (i / COTE + canal * COTE) as i32)))
        .collect();
    let large = adoucir(&blanc, LARGE);
    let creuse: Vec<f32> = (blanc.iter().zip(&large))
        .map(|(b, l)| b - CREUX * l)
        .collect();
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
    use super::super::{Fenetre, Loi, Lumiere};
    use super::*;

    /// Le grain à cette échelle, dans un carré de 200 points, loin du coin du bloc.
    fn champ(unite: f32) -> Vec<f32> {
        let r = Reglage::pour(Grain::default(), unite);
        (0..200 * 200)
            .map(|k| r.en((400 + k % 200, 400 + k / 200))[2])
            .collect()
    }

    fn accord(a: &[f32], b: &[f32]) -> f32 {
        let somme = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(p, q)| p * q).sum::<f32>();
        somme(a, b) / (somme(a, a) * somme(b, b)).sqrt()
    }

    /// **À tout zoom, un grain fait un point de l'écran, jamais deux** : aucun tirage n'en couvre plus d'un, son contraste ne bouge
    /// pas, et deux voisins ne se ressemblent pas. Dans ses images les plus nettes, 0,02 à 0,12.
    #[test]
    fn essais_726_un_grain_fait_un_point_de_l_ecran() {
        for unite in [0.2, 0.31, 0.5, 0.7, 1.0, 1.4, 1.9, 2.6, 7.3, 40.0] {
            for [c, s] in Reglage::pour(Grain::default(), unite).axes {
                let par_point = (c as f32).hypot(s as f32) / FIN;
                assert!(
                    (0.9999..1.5626).contains(&par_point),
                    "{unite} : {par_point}"
                );
            }
            let g = champ(unite);
            let ecart = (g.iter().map(|v| v * v).sum::<f32>() / g.len() as f32).sqrt();
            assert!((0.93..1.07).contains(&ecart), "{unite} : {ecart}");
            let voisins = accord(&g[..g.len() - 1], &g[1..]);
            let plus_loin = accord(&g[..g.len() - 2], &g[2..]);
            assert!((-0.12..-0.02).contains(&voisins), "{unite} : {voisins}");
            assert!(plus_loin.abs() < 0.05, "{unite} : {plus_loin}");
        }
    }

    /// **Il tient au tableau** : pendant un zoom lent, un point du tableau garde une part de son grain d'une image à la suivante, même
    /// loin du coin du bloc. Un grain d'un point, relu au point d'à côté, ne peut pas en garder beaucoup ; collé à l'écran, il n'en
    /// garderait rien.
    #[test]
    fn essais_717_le_grain_tient_au_tableau_pendant_un_zoom_lent() {
        let vu = |unite: f32| -> Vec<f32> {
            let r = Reglage::pour(Grain::default(), unite);
            // Des points fixes du tableau, chacun lu dans le pixel où il tombe.
            let la = |t: f32| (t * unite).floor() as i32;
            (0..4000)
                .map(|k| r.en((la(150.0 + 0.37 * k as f32), la(40.0 + 0.11 * k as f32)))[2])
                .collect()
        };
        let mut unite = 1.8;
        for _ in 0..60 {
            let suivante = unite * 1.004;
            let garde = accord(&vu(unite), &vu(suivante));
            assert!(garde > 0.2, "à {unite} : {garde}");
            unite = suivante;
        }
    }

    /// **« Le fort »**, choisi entre quatre images (fiche 731), autour du même bloc, à la même échelle que son
    /// image. D'un point à la moyenne de ses voisins, sa planche a 21 niveaux dans les clartés de 40 à 80, et 30 de 80 à 130.
    #[test]
    fn essais_731_le_grain_est_celui_de_la_planche() {
        let (unite, cote) = (4.0, (244.0, 52.0));
        let carte = glucose_core::membrane_forme::Arrondi::nouveau(
            0.0,
            0.0,
            cote.0 * unite,
            cote.1 * unite,
            0.0,
        );
        let fenetre = Lumiere {
            carte,
            unite,
            grain: Reglage::pour(Grain::default(), unite),
            fond: [13.0 / 255.0; 3],
            loi: Loi::Fenetre(Box::new(Fenetre::derriere(cote))),
        };
        // Sur la toile, comme l'écran la montre.
        let clarte = |x: i32, y: i32| {
            let [r, v, b, a] = fenetre.en((x as f32 + 0.5, y as f32 + 0.5));
            (r + v + b) / 3.0 * 255.0 + 13.0 * (1.0 - a)
        };
        // La bande sous le bloc : elle va du plus vif au plus sombre.
        let (large, haut) = (976, 300);
        let vue: Vec<f32> = (0..large * haut)
            .map(|k| clarte(k % large, 209 + k / large))
            .collect();
        let mut ecarts = [(0.0f32, 0u32); 2];
        for y in (6..haut - 6).step_by(3) {
            for x in (6..large - 6).step_by(3) {
                let la = |dx: i32, dy: i32| vue[((y + dy) * large + x + dx) as usize];
                let autour = (0..169).map(|k| la(k % 13 - 6, k / 13 - 6)).sum::<f32>() / 169.0;
                let rang = match autour {
                    a if (40.0..80.0).contains(&a) => 0,
                    a if (80.0..130.0).contains(&a) => 1,
                    _ => continue,
                };
                ecarts[rang].0 += (la(0, 0) - autour).powi(2);
                ecarts[rang].1 += 1;
            }
        }
        let [sombre, clair] = ecarts.map(|(somme, n)| (somme / n as f32).sqrt());
        assert!(ecarts.iter().all(|(_, n)| *n > 1000), "{ecarts:?}");
        assert!((17.0..26.0).contains(&sombre), "sombre : {sombre}");
        assert!((25.0..36.0).contains(&clair), "clair : {clair}");
    }
}
