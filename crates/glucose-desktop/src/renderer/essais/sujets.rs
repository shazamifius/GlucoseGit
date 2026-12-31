//! **Toutes les couleurs à la fois** (fiche 707) : autour d'un texte, ses sujets — les domaines du document, dans leur couleur. Deux
//! au plus, chacun son côté du bord : un mélange ne se lit pas, l'œil n'en retrouve pas les deux couleurs une fois sur deux. Un
//! texte qui ne parle nettement de rien reste presque éteint.
//!
//! **Un document sans domaines a quand même des sujets** : la famille de sens que l'IA de Glucose trouve à chaque texte. Une seule
//! couleur alors, d'autant plus vive que l'IA est sûre.

use super::tube::uni;
use crate::renderer::domain::DomainTints;
use crate::renderer::sens::SensDesTextes;
use glucose_core::types::{Annotation, Board, DomainAssignment};
use std::collections::HashMap;

/// Sous cette part, un second sujet ne se voit pas : il ne prend pas son côté.
const SECOND: f64 = 0.3;
/// Le plus fort d'une couleur : une page entière de textes colorés se lit des heures.
const CALME: f64 = 0.8;

/// Ce que les textes d'un tableau peuvent porter.
pub(super) struct Sujets<'a> {
    teintes: &'a DomainTints,
    familles: &'a SensDesTextes,
    /// Les sujets de chaque membrane, et la sienne : ils valent pour ce qu'elle contient (DOM-6).
    membranes: HashMap<&'a str, (&'a [DomainAssignment], Option<&'a str>)>,
}

impl<'a> Sujets<'a> {
    pub(super) fn de(
        board: &'a Board,
        (teintes, familles): (&'a DomainTints, &'a SensDesTextes),
    ) -> Self {
        let membranes = (board.annotations_avec_rang())
            .map(|(_, a)| a)
            .filter(|a| matches!(a, Annotation::Membrane { .. }))
            .map(|a| (a.id(), (a.domains(), a.membrane_id())))
            .collect();
        Self {
            teintes,
            familles,
            membranes,
        }
    }

    /// Le poids de chaque sujet de ce texte : le sien, sinon celui de sa membrane, la plus proche d'abord.
    fn poids<'b>(&'b self, ann: &'b Annotation) -> Vec<(&'b str, f64)> {
        let mut poids: Vec<(&str, f64)> = Vec::new();
        let mut ajouter = |portes: &'b [DomainAssignment]| {
            for d in portes {
                if !poids.iter().any(|(id, _)| *id == d.domain_id) {
                    poids.push((&d.domain_id, d.weight.clamp(0.0, 1.0)));
                }
            }
        };
        ajouter(ann.domains());
        let mut dans = ann.membrane_id();
        // Une appartenance en boucle, dans un document abîmé, s'arrête au bout du compte.
        for _ in 0..self.membranes.len() {
            let Some((portes, mere)) = dans.and_then(|m| self.membranes.get(m)) else {
                break;
            };
            ajouter(portes);
            dans = *mere;
        }
        poids.retain(|(id, p)| *p > 0.0 && self.teintes.get(id).is_some());
        poids.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
        poids
    }

    /// **Les quatre coins de ce texte** : le premier sujet à gauche, le second à droite.
    pub(super) fn autour(&self, ann: &Annotation) -> Option<[[f32; 4]; 4]> {
        let poids = self.poids(ann);
        let Some(&(premier, fort)) = poids.first() else {
            return self.famille(ann);
        };
        let somme: f64 = poids.iter().map(|(_, p)| p).sum();
        // Net quand un sujet domine, pâle quand le texte se partage entre plusieurs.
        let carres: f64 = poids.iter().map(|(_, p)| p * p).sum();
        let force = (CALME * fort * carres.sqrt() / somme) as f32;
        let second = poids.get(1).filter(|(_, p)| p / somme >= SECOND);
        let couleur = |id: &str| Some(uni(self.teintes.get(id)?.rgb, force));
        let a = couleur(premier)?;
        let b = second.map_or(Some(a), |(id, _)| couleur(id))?;
        Some([a, b, a, b])
    }

    /// La couleur de sa famille ; rien pour un texte dont l'IA ne dit rien.
    fn famille(&self, ann: &Annotation) -> Option<[[f32; 4]; 4]> {
        let couleur = self.familles.couleur_a_prendre(ann)?;
        let surete = self.familles.lueur(ann).1;
        Some([uni(couleur, CALME as f32 * surete); 4])
    }
}
