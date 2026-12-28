//! **La file de la cascade : un tas, pas un tri** (🐞 71, fiche 300).
//!
//! Avant, chaque image triait tout ce qui était en retard — 25 000 nœuds au cadrage d'un grand
//! tableau — avec un comparateur qui cherchait deux fois dans une table à chaque comparaison
//! (11 à 15 ms), puis redemandait la décision 25 000 fois alors que le budget était épuisé
//! (3 ms) : la fabrication d'une texture, elle, vaut 22 à 112 µs. Le coût suivait la taille de la
//! file, jamais le travail fait.
//!
//! Maintenant : **une clé par élément**, calculée une fois ; un tas, construit en O(n) ; la
//! cascade n'en sort que ce que le budget laisse. Chromium range ses tuiles de la même façon
//! (`make_heap` / `pop_heap`, sans trier le reste).
//!
//! **Au premier refus, la cascade s'arrête** : une texture coûte moins de 0,1 ms ; quand le budget
//! en refuse une, ce qui suit dans l'ordre ne vaut presque rien, et chercher plus loin une plus
//! petite qui tiendrait coûterait plus en regard qu'il ne rendrait. L'ordre garde sa loi — le plus
//! longtemps faux d'abord, puis ce qui se voit le plus —, et ce qui reste se compte sans être
//! regardé.

use crate::renderer::voies::APoser;
use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

/// La clé d'un nœud en retard : faux depuis quand (l'absent, jamais juste, passe devant), puis la
/// plus grande part à l'écran, puis le centre le plus proche de celui de l'écran, puis l'ordre du
/// dessin (le tri d'avant était stable).
pub(super) struct Rang<'a> {
    /// La carte qu'on écrit : avant tout le reste (fiche 414).
    pub(super) saisie: bool,
    pub(super) juste: Option<u64>,
    pub(super) part: f32,
    pub(super) loin: f32,
    pub(super) ordre: usize,
    pub(super) t: &'a APoser,
}

impl PartialEq for Rang<'_> {
    fn eq(&self, autre: &Self) -> bool {
        self.cmp(autre) == Ordering::Equal
    }
}

impl Eq for Rang<'_> {}

impl PartialOrd for Rang<'_> {
    fn partial_cmp(&self, autre: &Self) -> Option<Ordering> {
        Some(self.cmp(autre))
    }
}

impl Ord for Rang<'_> {
    fn cmp(&self, autre: &Self) -> Ordering {
        (autre.saisie.cmp(&self.saisie))
            .then_with(|| self.juste.cmp(&autre.juste))
            .then_with(|| autre.part.total_cmp(&self.part))
            .then_with(|| self.loin.total_cmp(&autre.loin))
            .then_with(|| self.ordre.cmp(&autre.ordre))
    }
}

/// Ce qui est en retard, en deux tas : ce que la carte n'a pas du tout (au premier tour), puis ce
/// qu'elle détient mais qui a vieilli (au second). Le plus prioritaire sort d'abord.
pub(super) struct File<'a> {
    pub(super) absents: BinaryHeap<Reverse<Rang<'a>>>,
    pub(super) perimes: BinaryHeap<Reverse<Rang<'a>>>,
}

impl<'a> File<'a> {
    /// Les deux tas, construits d'un coup (O(n)) à partir des clés déjà calculées.
    pub(super) fn bati(absents: Vec<Rang<'a>>, perimes: Vec<Rang<'a>>) -> Self {
        let tas =
            |v: Vec<Rang<'a>>| BinaryHeap::from(v.into_iter().map(Reverse).collect::<Vec<_>>());
        Self {
            absents: tas(absents),
            perimes: tas(perimes),
        }
    }
}

impl<'a> File<'a> {
    /// Tout ce qui est en retard, le plus prioritaire d'abord.
    pub(super) fn dans_l_ordre(self) -> Vec<&'a APoser> {
        let tour = |tas: BinaryHeap<Reverse<Rang<'a>>>| {
            tas.into_sorted_vec().into_iter().rev().map(|r| r.0.t)
        };
        tour(self.absents).chain(tour(self.perimes)).collect()
    }
}

/// La part de la pose qui est à l'écran, et la distance au carré de son centre à celui de
/// l'écran. Un écran inconnu (nul) ne départage rien : (0, 0), l'ordre du dessin reste.
pub(super) fn ce_qui_se_voit(p: &super::super::Pose, (largeur, hauteur): (f32, f32)) -> (f32, f32) {
    if largeur <= 0.0 || hauteur <= 0.0 {
        return (0.0, 0.0);
    }
    let vu =
        |debut: f32, long: f32, ecran: f32| ((debut + long).min(ecran) - debut.max(0.0)).max(0.0);
    let part = vu(p.x, p.largeur, largeur) * vu(p.y, p.hauteur, hauteur);
    let (dx, dy) = (
        p.x + p.largeur / 2.0 - largeur / 2.0,
        p.y + p.hauteur / 2.0 - hauteur / 2.0,
    );
    (part, dx * dx + dy * dy)
}
