//! **Une fenêtre allumée derrière le bloc choisi** (fiches 713 à 715). Rien n'est peint : une source un peu de biais, un objectif mal
//! au point, une pellicule en grains.
//!
//! La 713 brouillait une image ; ici tout est une formule, évaluée à chaque pixel, à tout zoom, sans rien garder :
//!
//! * **la mise au point ratée** est l'ombre d'un disque sur un bord droit, `½ + (asin u + u·√(1−u²)) / π` : exacte loin des coins ;
//! * **le voile de l'objectif** est l'angle sous lequel on voit la source depuis une hauteur de 26 unités : quatre arcs tangentes par
//!   morceau de source, et la traîne en loi de puissance de la 713 à un cheveu près (son exposant valait 1,45, celui-ci 1,5) ;
//! * **le rouge, le vert et le bleu** n'arrivent pas au même endroit : de là viennent le bord orange et le bord bleu.

use super::grain::Reglage;
use super::{sujets, Loi, Lumiere, Passe};
use crate::essais::teinte::Teinte;
use glucose_core::couleur::Oklch;
use glucose_core::geometry::Rect;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, Board};
use std::f32::consts::PI;

/// Où elle s'éteint, en unités du tableau : sa traîne y est ramenée à zéro.
pub(super) const PORTEE: f32 = 300.0;

/// De combien la source déborde du bloc, en unités.
const DEBORD: f32 = 30.0;
/// La force de la source, et sa teinte.
const SOURCE: [f32; 3] = [15.0, 13.2, 16.8];
/// Ce que le verre retient de chaque couleur, du côté chaud et du côté froid.
const CHAUD: [f32; 3] = [0.42, 1.05, 2.6];
const FROID: [f32; 3] = [1.75, 0.80, 0.62];
/// L'écart du rouge, vers la droite et vers le bas ; le bleu part de l'autre côté.
const PRISME: (f32, f32) = (-5.945, 5.353);
/// La hauteur d'où l'on voit la source, pour le voile.
const HAUTEUR: f32 = 26.0;
/// Pour chaque couleur : l'écart, les deux rayons du disque, la part du voile, celle du halo de la pellicule et sa largeur. Les trois
/// dernières sont calées sur la planche, autour d'un petit et d'un grand bloc (fiche 731, `cale2.py`).
const COUCHES: [[f32; 6]; 3] = [
    [1.0, 6.72, 29.1, 0.15, 0.27, 24.0],
    [0.0, 6.0, 26.0, 0.12, 0.35, 12.0],
    [-0.9, 5.4, 23.4, 0.12, 0.10, 17.0],
];
/// La part de la source qui est loin du point.
const LOIN: f32 = 0.42;
/// Où la pellicule sature : un lavande, jamais le blanc.
const BLANC: [u8; 3] = [213, 198, 241];
/// La couleur d'une fenêtre dont le texte n'en a aucune ; et de toutes, elle dit combien elles sont claires et vives.
const VIOLET: (u8, u8, u8) = (0xa7, 0x8b, 0xfa);
/// Ce qu'une lumière d'une seule couleur garde des autres : un jaune sans aucun bleu resterait moutarde jusqu'au cœur, au lieu de pâlir.
const AU_MOINS: f32 = 0.15;

/// **Jusqu'où sa lumière est vive**, en unités du tableau : la source, et le plus large de ses flous. Au-delà, ce n'est qu'un voile.
const VIVE: f64 = (DEBORD + COUCHES[0][2]) as f64;

/// **Ce que la fenêtre éclairera vivement** : le nœud choisi, et la région autour de lui ; rien, si aucun texte ne l'est seul.
pub(crate) fn eclaire(store: &Store, board: &Board) -> Option<(String, Rect)> {
    let [choisi] = &store.selected_annotation_ids[..] else {
        return None;
    };
    let ann = (board.annotation(choisi))
        .filter(|a| matches!(a, Annotation::Text { .. }) && store.selected_image_ids.is_empty())?;
    let b = ann.rect()?;
    let (l, h) = (b.width + 2.0 * VIVE, b.height + 2.0 * VIVE);
    Some((choisi.clone(), Rect::new(b.left - VIVE, b.top - VIVE, l, h)))
}

/// **La source d'un bloc**, en unités du tableau, depuis le coin de sa carte.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Fenetre {
    cote: (f32, f32),
    /// Ses quatre bords : une normale vers le dedans, et sa distance. Haut, droite, bas, gauche.
    bords: [[f32; 3]; 4],
    /// Le voile découpe la source en trois colonnes et deux rangées ; la lumière moyenne de chaque morceau.
    colonnes: [f32; 4],
    rangees: [f32; 3],
    morceaux: [[f32; 3]; 6],
    /// Ce que chaque couleur garde de la lumière quand elle n'en a qu'une ; sans cela, le prisme.
    teinte: Option<[f32; 3]>,
    /// Où la pellicule sature.
    blanc: [f32; 3],
}

/// **La lumière du bloc choisi**, s'il n'y en a qu'un : une seule lampe à la fois. Le texte qu'on écrit l'est aussi.
pub(super) fn autour_du_choisi(passe: &Passe<'_>, board: &Board) -> Option<Lumiere> {
    let choisis = &passe.store.selected_annotation_ids;
    let ecrit = passe.edition.map(|e| e.ann_id.as_str());
    let seul = ecrit.is_some() || (choisis.len() == 1 && passe.store.selected_image_ids.is_empty());
    let choisi = |a: &&Annotation| match ecrit {
        Some(id) => a.id() == id,
        None => choisis.contains(a.id()),
    };
    let ann = (passe.pass.visibles_de(board).annotations())
        .filter(|_| seul)
        .find(|a| matches!(a, Annotation::Text { .. }) && choisi(a))?;
    let sa_couleur = || sujets::une_seule(passe, board, ann);
    passe.autour(ann, |cote| {
        let fenetre = Fenetre::derriere(cote).de_teinte(passe.essais.teinte, sa_couleur);
        Loi::Fenetre(Box::new(fenetre))
    })
}

impl Fenetre {
    /// La source derrière un bloc de ces côtés : elle déborde en bas à gauche, et rentre derrière lui en haut à droite.
    pub(crate) fn derriere((l, h): (f32, f32)) -> Self {
        let d = DEBORD;
        let coins = [
            (-0.55 * d, -0.10 * d),
            (0.96 * l, 4.0),
            (0.96 * l - 10.0, h + 0.18 * d),
            (-1.05 * d, h + 0.95 * d),
        ];
        let bords = std::array::from_fn(|i| {
            let (a, b) = (coins[i], coins[(i + 1) % 4]);
            let (ex, ey) = (b.0 - a.0, b.1 - a.1);
            let n = ex.hypot(ey).max(1e-3);
            [-ey / n, ex / n, (a.0 * ey - a.1 * ex) / n]
        });
        let colonnes = [-0.8 * d, 0.06 * l, 0.25 * l, 0.96 * l];
        let rangees = [0.0, 0.5 * h, h + 0.55 * d];
        let mut fenetre = Self {
            cote: (l, h),
            bords,
            colonnes,
            rangees,
            morceaux: [[0.0; 3]; 6],
            teinte: None,
            blanc: BLANC.map(|o| f32::from(o) / 255.0),
        };
        fenetre.morceaux = std::array::from_fn(|k| fenetre.moyenne(k / 2, k % 2));
        fenetre
    }

    /// La même, de la couleur choisie ; `la_sienne`, celle de son texte s'il en a une.
    #[must_use]
    pub(crate) fn de_teinte(
        self,
        teinte: Teinte,
        la_sienne: impl FnOnce() -> Option<(u8, u8, u8)>,
    ) -> Self {
        match teinte {
            Teinte::Prisme => self,
            // La pellicule sature déjà en lavande : elle seule colore ce blanc.
            Teinte::Blanche => Self {
                teinte: Some([1.0; 3]),
                ..self
            },
            Teinte::Une => self.d_une_couleur(la_sienne().unwrap_or(VIOLET)),
        }
    }

    /// **Une seule couleur** : sa nuance vient d'ici, sa clarté du violet. Un rouge sombre et un jaune vif éclairent donc autant. Le
    /// cœur pâlit vers elle, comme il pâlit du violet au lavande ; un gris donne une lumière sans couleur.
    fn d_une_couleur(self, couleur: (u8, u8, u8)) -> Self {
        let (voulue, violet) = (Oklch::des_octets(couleur), Oklch::des_octets(VIOLET));
        let [r, v, b] = BLANC;
        let lavande = Oklch::des_octets((r, v, b));
        let vive = (voulue.c / violet.c).min(1.0);
        let de = |modele: Oklch| {
            let (r, v, b) = Oklch {
                l: modele.l,
                c: modele.c * vive,
                h: modele.h + voulue.h - violet.h,
            }
            .octets();
            [r, v, b].map(|o| f32::from(o) / 255.0)
        };
        let recue = de(violet).map(lineaire);
        let moyenne = recue.iter().sum::<f32>() / 3.0;
        Self {
            teinte: Some(recue.map(|c| (c / moyenne).max(AU_MOINS))),
            blanc: de(lavande),
            ..self
        }
    }

    /// La lumière moyenne d'un morceau de source, sur quinze points.
    fn moyenne(&self, colonne: usize, rangee: usize) -> [f32; 3] {
        let entre = |t: &[f32], i: usize, u: f32| t[i] + (t[i + 1] - t[i]) * u;
        let mut somme = [0.0; 3];
        for i in 0..5 {
            for j in 0..3 {
                let q = (
                    entre(&self.colonnes, colonne, 0.1 + 0.2 * i as f32),
                    entre(&self.rangees, rangee, 0.17 + 0.33 * j as f32),
                );
                let t = self.source(q);
                (0..3).for_each(|c| somme[c] += t[c] / 15.0);
            }
        }
        somme
    }

    /// **La lumière que la source envoie de ce point** : forte à un coin, elle s'éteint le long des bords ; le verre la réchauffe en
    /// bas et la bleuit en haut.
    fn source(&self, (x, y): (f32, f32)) -> [f32; 3] {
        let (l, h) = self.cote;
        let foyer = (-0.25 * DEBORD, 0.75 * h);
        let au_loin = (x - foyer.0).max(0.0) / l;
        let en_haut = (foyer.1 - y).max(0.0) / h;
        let dehors = (foyer.0 - x).max(0.0).hypot((y - foyer.1).max(0.0)) / 90.0;
        let chaud = 1.0 / (1.0 + (-((y - 0.45 * h) / (0.12 * h)).clamp(-40.0, 40.0)).exp());
        std::array::from_fn(|c| {
            let verre = chaud * CHAUD[c] + (1.0 - chaud) * FROID[c];
            let retenu =
                2.6 * au_loin * verre + 0.64 * en_haut * FROID[c] + 0.35 * dehors * CHAUD[c];
            SOURCE[c] * (-retenu).exp()
        })
    }

    /// La part de la source qu'on voit d'ici, chaque bord adouci par `bord`.
    fn part(&self, (x, y): (f32, f32), bord: impl Fn(f32) -> f32) -> f32 {
        let [haut, droite, bas, gauche] = self.bords.map(|[a, b, c]| bord(a * x + b * y + c));
        (haut + bas - 1.0).max(0.0) * (droite + gauche - 1.0).max(0.0)
    }

    /// Le voile : l'angle sous lequel on voit chaque morceau de la source, et sa lumière.
    fn voile(&self, (x, y): (f32, f32)) -> [f32; 3] {
        let angle = |px: f32, py: f32| {
            (px * py / (HAUTEUR * (HAUTEUR * HAUTEUR + px * px + py * py).sqrt())).atan()
        };
        let coins = self
            .colonnes
            .map(|c| self.rangees.map(|r| angle(c - x, r - y)));
        let mut somme = [0.0; 3];
        for (k, morceau) in self.morceaux.iter().enumerate() {
            let (i, j) = (k / 2, k % 2);
            let vu = coins[i + 1][j + 1] - coins[i][j + 1] - coins[i + 1][j] + coins[i][j];
            (0..3).for_each(|c| somme[c] += morceau[c] * vu / (2.0 * PI));
        }
        somme
    }

    /// **Ce qu'elle pose en ce point** ; `pixel`, le côté d'un pixel en unités : aucun bord n'est plus net que lui.
    pub(super) fn en(
        &self,
        q: (f32, f32),
        pixel: f32,
        (grain, fond): ((f32, &Reglage), [f32; 3]),
    ) -> [f32; 4] {
        let voile = self.voile(q);
        let ici = self.source(q);
        let recue: [f32; 3] = std::array::from_fn(|c| {
            let [ecart, pres, loin, du_voile, du_halo, large] = COUCHES[c];
            let la = (q.0 - PRISME.0 * ecart, q.1 - PRISME.1 * ecart);
            let (pres, loin) = (pres.max(pixel), loin.max(pixel));
            let nette = (1.0 - LOIN) * self.part(la, |d| disque(d / pres))
                + LOIN * self.part(la, |d| disque(d / loin));
            let halo = self.part(q, |d| traine(d / large.max(pixel)));
            (1.0 - du_voile - du_halo) * nette * self.source(la)[c]
                + du_voile * voile[c]
                + du_halo * halo * ici[c]
        });
        let recue = match self.teinte {
            Some(teinte) => {
                let moyenne = recue.iter().sum::<f32>() / 3.0;
                teinte.map(|t| moyenne * t)
            }
            None => recue,
        };
        let hors = |v: f32, cote: f32| (-v).max(v - cote).max(0.0);
        let r = hors(q.0, self.cote.0).hypot(hors(q.1, self.cote.1)) / PORTEE;
        let reste = (1.0 - r * r).max(0.0);
        pellicule(recue.map(|e| e * reste * reste), grain, (fond, self.blanc))
    }

    /// Ce que le nuanceur lit : les bords, les morceaux, les colonnes, les rangées ; et, à la place vide de chacun des sept premiers,
    /// la teinte, si elle est seule, et le blanc.
    pub(super) fn ecrire(&self, v: &mut [[f32; 4]]) {
        let quatre = |t: [f32; 3]| [t[0], t[1], t[2], 0.0];
        for (i, trois) in self.bords.iter().chain(&self.morceaux).enumerate() {
            v[i] = quatre(*trois);
        }
        for (i, t) in self.teinte.into_iter().flatten().enumerate() {
            (v[i][3], v[3][3]) = (t, 1.0);
        }
        (0..3).for_each(|i| v[4 + i][3] = self.blanc[i]);
        v[10] = self.colonnes;
        v[11] = quatre(self.rangees);
    }
}

/// La part d'un disque qui dépasse un bord droit, `u` rayons plus loin.
fn disque(u: f32) -> f32 {
    let u = u.clamp(-1.0, 1.0);
    0.5 + (u.asin() + u * (1.0 - u * u).sqrt()) / PI
}

/// Un bord adouci par une traîne qui décroît de moitié en moitié.
fn traine(u: f32) -> f32 {
    let bas = 0.5 * (-u.abs()).exp();
    if u < 0.0 {
        bas
    } else {
        1.0 - bas
    }
}

fn lineaire(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn ecran(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// **La lumière reçue devient une image.** Chaque grain a sa sensibilité, la même pour les trois couleurs ; au cœur, tous sont
/// pleins.
fn pellicule(
    recue: [f32; 3],
    (clarte, grain): (f32, &Reglage),
    (fond, blanc): ([f32; 3], [f32; 3]),
) -> [f32; 4] {
    let pleine = |e: f32| 1.0 - (-e).exp();
    let moyenne = recue.map(pleine).iter().sum::<f32>() / 3.0;
    let k = grain.force * (1.0 - moyenne).max(0.0).powf(grain.perte);
    let sensible = (k * clarte - 0.5 * k * k).exp();
    let prise = recue.map(|e| pleine(e * sensible));
    let vue: [f32; 3] = std::array::from_fn(|c| {
        let noir = lineaire(fond[c]);
        ecran(noir + (lineaire(blanc[c]) - noir) * prise[c].powf(1.12))
    });
    // Sur le fond du canevas, le résultat est exactement `vue`. La moindre opacité qui le permet : plus faible, elle couperait les
    // couleurs vives, et le halo virerait au gris.
    let il_faut = |c: usize| {
        let (plus, moins) = (1.0 - fond[c], fond[c].max(1e-3));
        ((vue[c] - fond[c]) / plus.max(1e-3)).max((fond[c] - vue[c]) / moins)
    };
    let alpha = il_faut(0).max(il_faut(1)).max(il_faut(2)).clamp(0.0, 1.0);
    let canal = |c: usize| (vue[c] - fond[c] * (1.0 - alpha)).clamp(0.0, alpha);
    [canal(0), canal(1), canal(2), alpha]
}
