//! Ce qui a changé depuis la dernière image, et doit donc être redessiné (A.1).
//!
//! # La règle de sûreté, avant tout le reste
//!
//! **On ne réduit le travail que quand on peut le prouver.** Un doute vaut `Tout` : redessiner
//! l'écran entier coûte ce qu'il coûtait hier, tandis qu'oublier une zone laisse à l'écran un
//! morceau d'image périmé — le pire défaut possible, parce qu'il se voit et qu'on ne sait pas
//! d'où il vient.
//!
//! C'est pourquoi le type par défaut est `Tout` et non `Rien`, et pourquoi un appelant qui ne
//! sait pas ce qu'il a changé n'a rien à déclarer : il salit tout, comme avant.
//!
//! # En coordonnées monde, et pas écran
//!
//! Un geste connaît le monde : il déplace un nœud dont le rectangle est en unités du document.
//! La conversion vers l'écran dépend de la vue, qui peut changer entre le moment où la
//! salissure est notée et celui où l'image se dessine — et si la vue change, tout l'écran est
//! sale de toute façon.
//!
//! # Plusieurs zones, et quand deux n'en font qu'une (🐞 50, fiche 279)
//!
//! Un seul englobant a tenu tant que le geste dominant ne salissait qu'un rectangle. Les guides
//! de l'aimant l'ont démenti : un trait qui traverse l'écran, réuni au nœud glissé, donnait un
//! englobant de tout l'écran — 39 ms par image sur 3 000 textes, contre 0,9 sans l'aimant.
//!
//! La salissure est donc **une liste de zones**, et deux zones se fondent quand leur englobant
//! ne coûte pas plus de pixels que les deux repeintes à part (`aire(a ∪ b) ≤ aire(a) + aire(b)`).
//! Ce n'est pas un nombre choisi : c'est le point où les deux façons de repeindre coûtent
//! autant. Le nœud glissé, d'un pas au suivant, se recouvre lui-même et ne fait qu'une zone ;
//! un trait fin et lointain reste à part.

use glucose_core::geometry::Rect;
use glucose_core::types::Viewport;

/// Ce qui doit être redessiné à la prochaine image.
#[derive(Debug, Clone, PartialEq)]
pub enum Salissure {
    /// Rien n'a changé : l'image précédente est encore exacte.
    Rien,
    /// Ces zones du **monde** ont changé, et elles seules — jamais vide, deux à deux trop
    /// éloignées pour qu'un englobant les repeigne à moindre coût.
    Zones(Vec<Rect>),
    /// Quelque chose a changé qu'on ne sait pas localiser — la vue, la fenêtre, le thème — ou
    /// qu'aucun appelant n'a pris la peine de décrire. Tout se redessine.
    Tout,
}

impl Default for Salissure {
    /// `Tout`, et non `Rien` : voir la règle de sûreté en tête de module.
    fn default() -> Self {
        Self::Tout
    }
}

impl Salissure {
    /// N'y a-t-il rien à redessiner ?
    pub fn est_propre(&self) -> bool {
        *self == Self::Rien
    }

    /// Ajoute une zone du monde à ce qui est déjà sale.
    ///
    /// `Tout` absorbe n'importe quoi — c'est ce qui rend l'opération sûre quel que soit l'ordre
    /// des déclarations : une zone précise ne peut jamais *réduire* une salissure existante.
    pub fn avec(self, zone: Rect) -> Self {
        match self {
            Self::Tout => Self::Tout,
            Self::Rien => Self::Zones(vec![zone]),
            Self::Zones(mut deja) => {
                fondre(&mut deja, zone);
                Self::Zones(deja)
            }
        }
    }

    /// Réunit deux salissures.
    pub fn union(self, autre: Self) -> Self {
        match (self, autre) {
            (Self::Tout, _) | (_, Self::Tout) => Self::Tout,
            (Self::Rien, a) | (a, Self::Rien) => a,
            (Self::Zones(a), Self::Zones(b)) => b.into_iter().fold(Self::Zones(a), Self::avec),
        }
    }

    /// Les régions d'écran à redessiner, en pixels entiers.
    ///
    /// `None` veut dire « toute la fenêtre » — soit parce que la salissure est `Tout`, soit
    /// parce que les régions en couvrent déjà l'essentiel et qu'un rendu partiel coûterait plus
    /// cher que le rendu complet qu'il remplace. Une liste vide : rien de ce qui a changé ne se
    /// voit dans la fenêtre — et `Rien`, bien sûr.
    ///
    /// Deux régions peuvent se recouvrir (une croix de guides) : repeindre deux fois les mêmes
    /// pixels donne les mêmes pixels, puisque chaque région se peint en entier depuis le monde.
    ///
    /// # La marge n'est pas un réglage
    ///
    /// `marge` est la portée de ce qu'une passe peut dessiner **au-delà** du rectangle d'un
    /// nœud : le flou des halos, essentiellement. `bench_zone` l'a mesurée — l'écart entre un
    /// rendu par région et un rendu complet s'éteint entre seize et quarante-huit pixels, ce
    /// qui est exactement la portée du flou à l'échelle 1. L'appelant la calcule depuis le
    /// modèle de halo et l'échelle courante ; elle ne se choisit nulle part.
    pub fn regions(self, vp: &Viewport, fenetre: (u32, u32), marge: f32) -> Option<Vec<Region>> {
        let zones = match self {
            Self::Tout => return None,
            Self::Rien => return Some(Vec::new()),
            Self::Zones(zones) => zones,
        };
        let regions = fondues(
            zones
                .into_iter()
                .filter_map(|z| a_l_ecran(z, vp, fenetre, f64::from(marge))),
        );
        // Au-delà de la moitié de la fenêtre, le détour ne paie plus : rendre à part puis
        // reporter coûte l'aire deux fois, donc il faut que l'aire épargnée dépasse l'aire
        // reportée. Le seuil est le point où les deux s'égalent — encore un point fixe, et
        // non un nombre choisi.
        let aire: u64 = regions.iter().map(|r| r.aire()).sum();
        let fenetre = u64::from(fenetre.0) * u64::from(fenetre.1);
        (aire * 2 < fenetre).then_some(regions)
    }
}

/// Une zone du monde à l'écran, marge comprise, bornée par la fenêtre — `None` si elle n'en
/// touche aucun pixel.
fn a_l_ecran(zone: Rect, vp: &Viewport, fenetre: (u32, u32), marge: f64) -> Option<Region> {
    let (fw, fh) = (f64::from(fenetre.0), f64::from(fenetre.1));
    let x0 = (zone.left * vp.scale + vp.x - marge).floor().max(0.0);
    let y0 = (zone.top * vp.scale + vp.y - marge).floor().max(0.0);
    let x1 = ((zone.left + zone.width) * vp.scale + vp.x + marge)
        .ceil()
        .min(fw);
    let y1 = ((zone.top + zone.height) * vp.scale + vp.y + marge)
        .ceil()
        .min(fh);
    (x1 > x0 && y1 > y0).then_some(Region {
        x: x0 as u32,
        y: y0 as u32,
        largeur: (x1 - x0) as u32,
        hauteur: (y1 - y0) as u32,
    })
}

/// Une région de la fenêtre, en pixels entiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub largeur: u32,
    pub hauteur: u32,
}

impl Region {
    /// Ce rectangle **d'écran** `(x, y, largeur, hauteur)`, borné par la fenêtre — `None` s'il
    /// n'en touche aucun pixel.
    pub fn couvrant((x, y, l, h): (f32, f32, f32, f32), fenetre: (u32, u32)) -> Option<Self> {
        let ecran = Viewport {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
        };
        let rect = Rect {
            left: f64::from(x),
            top: f64::from(y),
            width: f64::from(l),
            height: f64::from(h),
        };
        a_l_ecran(rect, &ecran, fenetre, 0.0)
    }

    pub fn aire(self) -> u64 {
        u64::from(self.largeur) * u64::from(self.hauteur)
    }
}

/// **Les régions, fondues comme les zones du monde** : deux qui coûtent moins ensemble qu'à
/// part n'en font qu'une — et une place sale deux fois ne se repeint qu'une fois. Les marges
/// rapprochent deux zones du monde ; la chrome qui change donne souvent la même place deux fois
/// (la clé d'avant, la clé neuve).
pub fn fondues(regions: impl IntoIterator<Item = Region>) -> Vec<Region> {
    let mut rects = Vec::new();
    for r in regions {
        let rect = Rect {
            left: f64::from(r.x),
            top: f64::from(r.y),
            width: f64::from(r.largeur),
            height: f64::from(r.hauteur),
        };
        fondre(&mut rects, rect);
    }
    // Des entiers fondus restent des entiers : l'englobant ne prend que des bords existants.
    rects
        .into_iter()
        .map(|r| Region {
            x: r.left as u32,
            y: r.top as u32,
            largeur: r.width as u32,
            hauteur: r.height as u32,
        })
        .collect()
}

/// **Ajoute une zone à la liste**, fondue avec celles qu'elle rend moins chères ensemble qu'à
/// part : `aire(a ∪ b) ≤ aire(a) + aire(b)`. Une zone fondue peut en appeler une autre — on
/// recommence jusqu'à ce que plus rien ne fonde ; chaque tour en retire une, donc il finit.
fn fondre(zones: &mut Vec<Rect>, zone: Rect) {
    let mut zone = zone;
    while let Some(i) = zones
        .iter()
        .position(|&z| aire(englobant(z, zone)) <= aire(z) + aire(zone))
    {
        zone = englobant(zones.swap_remove(i), zone);
    }
    zones.push(zone);
}

fn aire(r: Rect) -> f64 {
    r.width.max(0.0) * r.height.max(0.0)
}

/// Le plus petit rectangle qui contient les deux.
fn englobant(a: Rect, b: Rect) -> Rect {
    let left = a.left.min(b.left);
    let top = a.top.min(b.top);
    let right = (a.left + a.width).max(b.left + b.width);
    let bottom = (a.top + a.height).max(b.top + b.height);
    Rect {
        left,
        top,
        width: right - left,
        height: bottom - top,
    }
}

#[cfg(test)]
mod tests;
