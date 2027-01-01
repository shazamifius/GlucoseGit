//! **La couleur autour d'un bloc, comme un tube** (fiche 701) : une lueur serrée contre le bord, un peu plus claire, et une large,
//! pure. La couleur franche (a) la donne à chaque texte dont on a choisi la couleur ; la lampe (c) la donne aussi à ses voisins, du
//! côté où il est, et de moins en moins loin.

use super::sujets::Sujets;
use super::{Loi, Lumiere, Passe};
use crate::essais::{Essai, Essais};
use crate::renderer::parse_hex_rgb;
use glucose_core::couleur::Oklch;
use glucose_core::geometry::Rect;
use glucose_core::quadtree::{noeud_au_rang, Noeud};
use glucose_core::types::{Annotation, Board};

/// L'étalement, l'écart-type et la force de chaque lueur, en unités du tableau.
const SERREE: (f32, f32, f32) = (3.0, 12.0, 0.92);
const LARGE: (f32, f32, f32) = (32.0, 44.0, 0.64);

/// Au-delà, la large ne change plus un pixel.
pub(super) const PORTEE: f32 = LARGE.0 + 3.0 * LARGE.1;

/// La distance où une lampe a perdu les deux tiers de sa lumière, en unités ; et ce qui ne se voit plus.
const LOIN: f64 = 900.0;
const IMPERCEPTIBLE: f64 = 0.04;

/// **Ce que le tube pose en ce point.**
pub(super) fn en(coins: &[[f32; 4]; 4], (x, y): (f32, f32), (l, h): (f32, f32)) -> [f32; 4] {
    let (u, v) = ((x / l).clamp(0.0, 1.0), (y / h).clamp(0.0, 1.0));
    let ombre = |(etale, sigma, force): (f32, f32, f32)| {
        let s = 1.0 / (sigma * std::f32::consts::SQRT_2);
        let bord = |t: f32, cote: f32| 0.5 * (erf((t + etale) * s) - erf((t - cote - etale) * s));
        force * bord(x, l) * bord(y, h)
    };
    let (serree, large) = (ombre(SERREE), ombre(LARGE));
    let ici = |c: usize| {
        let haut = coins[0][c] * (1.0 - u) + coins[1][c] * u;
        let bas = coins[2][c] * (1.0 - u) + coins[3][c] * u;
        haut * (1.0 - v) + bas * v
    };
    let force = ici(3);
    let canal = |c: usize| {
        let pure = ici(c);
        // Contre le bord, la couleur s'éclaircit ; plus loin, elle est pure.
        let claire = pure + (1.0 - pure) * 0.22 * serree;
        ((claire * serree + pure * large * (1.0 - serree)) * force).clamp(0.0, 1.0)
    };
    let rgb = [canal(0), canal(1), canal(2)];
    [rgb[0], rgb[1], rgb[2], rgb[0].max(rgb[1]).max(rgb[2])]
}

/// Abramowitz et Stegun, 7.1.26 : la même que le nuanceur des lueurs.
fn erf(x: f32) -> f32 {
    let a = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * a);
    let poly = t
        * (0.254_829_6
            + t * (-0.284_496_74 + t * (1.421_413_7 + t * (-1.453_152 + t * 1.061_405_4))));
    x.signum() * (1.0 - poly * (-a * a).exp())
}

/// Un texte dont on a choisi la couleur : sa boîte, elle, et la membrane qui arrête sa lumière.
struct Lampe<'a> {
    boite: Rect,
    couleur: (u8, u8, u8),
    dans: Option<&'a str>,
}

fn lampe(ann: &Annotation) -> Option<Lampe<'_>> {
    let Annotation::Text { color: Some(c), .. } = ann else {
        return None;
    };
    Some(Lampe {
        boite: ann.rect()?,
        couleur: parse_hex_rgb(c)?,
        dans: ann.membrane_id(),
    })
}

/// La couleur qu'une main a choisie pour ce texte.
pub(super) fn couleur_choisie(ann: &Annotation) -> Option<(u8, u8, u8)> {
    lampe(ann).map(|l| l.couleur)
}

/// A-t-on choisi la couleur de ce texte ?
pub(crate) fn a_une_couleur_choisie(ann: &Annotation) -> bool {
    lampe(ann).is_some()
}

/// **Les tubes de cette image.**
pub(super) fn poser(essais: Essais, passe: &Passe<'_>, board: &Board, poses: &mut Vec<Lumiere>) {
    let proches = match essais.a(Essai::Lampe) {
        true => autour_de_l_ecran(passe, board),
        false => Vec::new(),
    };
    let sujets =
        (essais.a(Essai::Couleurs)).then(|| Sujets::de(board, (passe.kit.tints, passe.kit.sens)));
    let choisie = essais.a(Essai::Franche) || essais.a(Essai::Lampe);
    for ann in passe.pass.visibles_de(board).annotations() {
        if !matches!(ann, Annotation::Text { .. }) {
            continue;
        }
        let presence = passe.store.presence(ann.regard());
        // La couleur qu'une main a choisie, puis ses sujets, puis la lumière d'à côté.
        let coins = (lampe(ann).filter(|_| choisie))
            .map(|l| [uni(l.couleur, 1.0); 4])
            .or_else(|| sujets.as_ref()?.autour(ann))
            .or_else(|| eclairee(&ann.rect()?, ann.membrane_id(), &proches));
        let Some(mut coins) = coins else {
            continue;
        };
        coins.iter_mut().for_each(|c| c[3] *= presence);
        poses.extend(passe.autour(ann, |_| Loi::Tube(coins)));
    }
}

pub(super) fn uni((r, v, b): (u8, u8, u8), force: f32) -> [f32; 4] {
    let part = |o: u8| f32::from(o) / 255.0;
    [part(r), part(v), part(b), force]
}

/// Les lampes de l'écran, et celles d'à côté : elles éclairent aussi ce qu'on voit.
fn autour_de_l_ecran<'a>(passe: &Passe<'_>, board: &'a Board) -> Vec<Lampe<'a>> {
    let mut rangs = passe.pass.visibles.to_vec();
    let boites = rangs
        .iter()
        .filter_map(|&r| match noeud_au_rang(board, r)? {
            Noeud::Annotation(a @ Annotation::Text { .. }) => a.rect(),
            _ => None,
        });
    let Some(vue) = boites.reduce(|a, b| a.union(b)) else {
        return Vec::new();
    };
    let marge = -LOIN * IMPERCEPTIBLE.ln();
    let (droite, bas) = (vue.left + vue.width, vue.top + vue.height);
    rangs.clear();
    (passe.pass.index).query_rect_ranks_into(vue.left, vue.top, droite, bas, marge, &mut rangs);
    let texte = |&r: &u32| match noeud_au_rang(board, r)? {
        Noeud::Annotation(a) => lampe(a),
        _ => None,
    };
    rangs.iter().filter_map(texte).collect()
}

/// **Ce que les lampes de sa membrane posent sur ce bloc**, à chacun de ses coins ; rien si aucune n'arrive jusqu'à lui.
fn eclairee(b: &Rect, dans: Option<&str>, lampes: &[Lampe<'_>]) -> Option<[[f32; 4]; 4]> {
    let coin = |x: f64, y: f64| {
        let ici = lampes.iter().filter(|l| l.dans == dans).map(|l| {
            let z = &l.boite;
            let dx = (z.left - x).max(x - z.left - z.width).max(0.0);
            let dy = (z.top - y).max(y - z.top - z.height).max(0.0);
            (l.couleur, (-dx.hypot(dy) / LOIN).exp())
        });
        fondre(ici)
    };
    let (droite, bas) = (b.left + b.width, b.top + b.height);
    let coins = [
        coin(b.left, b.top),
        coin(droite, b.top),
        coin(b.left, bas),
        coin(droite, bas),
    ];
    coins.iter().any(|c| c[3] > 0.0).then_some(coins)
}

/// **Des lumières de couleur, fondues sans gris** : la teinte moyenne, et la vivacité gardée, qu'une moyenne simple perdrait. Leur
/// force : ce qu'il reste quand chacune a retiré sa part d'ombre.
fn fondre(lumieres: impl Iterator<Item = ((u8, u8, u8), f64)>) -> [f32; 4] {
    let (mut l, mut a, mut b, mut vif, mut poids, mut ombre) = (0.0, 0.0, 0.0, 0.0, 0.0, 1.0);
    for (couleur, w) in lumieres {
        let c = Oklch::des_octets(couleur);
        ombre *= 1.0 - w;
        // La plus proche l'emporte un peu plus que sa part.
        let w = w.powf(1.5);
        l += w * c.l;
        a += w * c.c * c.h.cos();
        b += w * c.c * c.h.sin();
        vif += w * c.c;
        poids += w;
    }
    let force = 1.0 - ombre;
    if poids <= 0.0 || force < IMPERCEPTIBLE {
        return [0.0; 4];
    }
    let c = Oklch {
        l: l / poids,
        c: vif / poids,
        h: b.atan2(a),
    };
    let nette = (force / 0.3).min(1.0);
    uni(c.octets(), (nette * (0.6 + 0.4 * force)) as f32)
}
