//! **Toutes les couleurs à la fois** (fiche 707) : autour d'un texte, ses sujets — les domaines du document, dans leur couleur. Deux
//! au plus, chacun son côté du bord : un mélange ne se lit pas, l'œil n'en retrouve pas les deux couleurs une fois sur deux. Un
//! texte qui ne parle nettement de rien reste presque éteint.
//!
//! **Un document sans domaines a quand même des sujets** : la couleur que ce texte a déjà, choisie ou trouvée par l'IA de Glucose ;
//! et quand elle n'est sûre de rien, celle de la membrane qui le porte. Une seule couleur alors.

use super::tube::{self, uni};
use super::Passe;
use crate::renderer::domain::DomainTints;
use crate::renderer::parse_hex_rgb;
use crate::renderer::sens::SensDesTextes;
use glucose_core::types::{Annotation, Board, DomainAssignment};
use std::collections::HashMap;

/// Sous cette part, un second sujet ne se voit pas : il ne prend pas son côté.
const SECOND: f64 = 0.3;
/// Le plus fort d'une couleur : une page entière de textes colorés se lit des heures.
const CALME: f64 = 0.8;
/// Sous cette sûreté, la couleur d'une famille est presque grise : elle ne dit rien.
const SURE: f32 = 0.3;
/// Ce que vaut la couleur d'une membrane pour ce qu'elle porte : moins que le sujet du texte lui-même.
const DE_LA_MEMBRANE: f32 = 0.6;

/// Une membrane : ses sujets, qui valent pour ce qu'elle contient (DOM-6), sa couleur, et celle qui la porte.
struct Porteuse<'a> {
    sujets: &'a [DomainAssignment],
    couleur: Option<&'a str>,
    mere: Option<&'a str>,
}

/// Ce que les textes d'un tableau peuvent porter.
pub(super) struct Sujets<'a> {
    teintes: &'a DomainTints,
    familles: &'a SensDesTextes,
    membranes: HashMap<&'a str, Porteuse<'a>>,
}

impl<'a> Sujets<'a> {
    pub(super) fn de(
        board: &'a Board,
        (teintes, familles): (&'a DomainTints, &'a SensDesTextes),
    ) -> Self {
        let membranes = (board.annotations_avec_rang())
            .map(|(_, a)| a)
            .filter_map(|a| match a {
                Annotation::Membrane { color, .. } => Some((
                    a.id(),
                    Porteuse {
                        sujets: a.domains(),
                        couleur: color.as_deref(),
                        mere: a.membrane_id(),
                    },
                )),
                _ => None,
            })
            .collect();
        Self {
            teintes,
            familles,
            membranes,
        }
    }

    /// Les membranes qui portent ce texte, la plus proche d'abord.
    fn autour_de_lui<'b>(&'b self, ann: &'b Annotation) -> impl Iterator<Item = &'b Porteuse<'a>> {
        let porteuse = |m: Option<&str>| m.and_then(|m| self.membranes.get(m));
        // Une appartenance en boucle, dans un document abîmé, s'arrête au bout du compte.
        std::iter::successors(porteuse(ann.membrane_id()), move |m| porteuse(m.mere))
            .take(self.membranes.len())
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
        self.autour_de_lui(ann).for_each(|m| ajouter(m.sujets));
        poids.retain(|(id, p)| *p > 0.0 && self.teintes.get(id).is_some());
        poids.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
        poids
    }

    /// **Les quatre coins de ce texte** : le premier sujet à gauche, le second à droite.
    pub(super) fn autour(&self, ann: &Annotation) -> Option<[[f32; 4]; 4]> {
        let poids = self.poids(ann);
        let Some(&(premier, fort)) = poids.first() else {
            return self.sa_couleur(ann);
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

    /// Sa couleur, si elle dit quelque chose, sinon celle de sa membrane.
    fn sa_couleur(&self, ann: &Annotation) -> Option<[[f32; 4]; 4]> {
        let surete = self.familles.lueur(ann).1;
        let sienne = (self.familles.couleur_a_prendre(ann)).filter(|_| surete >= SURE);
        let (couleur, part) = match sienne {
            Some(c) => (c, surete),
            None => {
                let mut porteuses = self.autour_de_lui(ann);
                let c = porteuses.find_map(|m| parse_hex_rgb(m.couleur?))?;
                (c, DE_LA_MEMBRANE)
            }
        };
        Some([uni(couleur, CALME as f32 * part); 4])
    }
}

/// **Une seule couleur pour ce texte** (fiche 731) : celle qu'une main lui a choisie, puis son premier sujet, puis celle de sa membrane.
pub(super) fn une_seule(
    passe: &Passe<'_>,
    board: &Board,
    ann: &Annotation,
) -> Option<(u8, u8, u8)> {
    tube::couleur_choisie(ann).or_else(|| {
        let sujets = Sujets::de(board, (passe.kit.tints, passe.kit.sens));
        let [[r, v, b, _], ..] = sujets.autour(ann)?;
        let octet = |c: f32| (c * 255.0).round() as u8;
        Some((octet(r), octet(v), octet(b)))
    })
}

/// Un texte au moins de ce tableau a-t-il des couleurs à montrer ?
pub(crate) fn un_texte_a_des_couleurs(
    board: &Board,
    dites: (&DomainTints, &SensDesTextes),
) -> bool {
    let sujets = Sujets::de(board, dites);
    let texte = |a: &Annotation| matches!(a, Annotation::Text { .. });
    (board.annotations_avec_rang()).any(|(_, a)| texte(a) && sujets.autour(a).is_some())
}
