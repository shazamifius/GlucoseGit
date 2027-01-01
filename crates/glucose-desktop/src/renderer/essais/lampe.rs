//! **Une seule lampe à la fois** (fiche 723) : derrière la fenêtre allumée, la lueur du bloc s'éteint, et celles d'à côté baissent. Deux
//! lumières sur un même bord se mêlent, et l'on ne voit plus d'où elle vient.
//!
//! Chaque lueur baisse d'un seul tenant, selon la distance de sa carte. La loi s'écrit deux fois, ici et dans `present/lampe.wgsl`.

use super::{fenetre, Loi, Lumiere};

/// Ce que garde la lueur d'une carte qui touche la fenêtre.
const TOUT_PRES: f32 = 0.3;

/// La fenêtre allumée, telle que les autres lueurs la voient, en pixels d'écran.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Lampe {
    /// La carte du bloc : gauche, haut, droite, bas.
    pub carte: [f32; 4],
    /// Jusqu'où elle fait baisser les autres.
    pub portee: f32,
}

impl Lampe {
    /// **Ce que garde la lueur de cette carte**, de 0 à 1.
    pub(crate) fn laisse(&self, carte: [f32; 4]) -> f32 {
        let [a, b] = [self.carte, carte];
        // La même carte, à un pixel près : celle que la fenêtre éclaire.
        if a.iter().zip(&b).all(|(p, q)| (p - q).abs() < 1.0) {
            return 0.0;
        }
        let loin = |i: usize| (a[i] - b[i + 2]).max(b[i] - a[i + 2]).max(0.0);
        let t = (loin(0).hypot(loin(1)) / self.portee).min(1.0);
        TOUT_PRES + (1.0 - TOUT_PRES) * t * t * (3.0 - 2.0 * t)
    }
}

impl Lumiere {
    /// Celle-ci est-elle la lampe ?
    pub(crate) fn lampe(&self) -> Option<Lampe> {
        let c = &self.carte;
        matches!(self.loi, Loi::Fenetre(_)).then(|| Lampe {
            carte: [c.gauche, c.haut, c.droite, c.bas],
            portee: fenetre::PORTEE * self.unite,
        })
    }
}
