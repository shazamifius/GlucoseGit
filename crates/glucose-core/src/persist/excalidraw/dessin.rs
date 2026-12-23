//! **Ce qui est dessiné reste un dessin** : un tracé à main levée, un trait, une forme vide n'ont pas de
//! nœud à eux dans Glucose. Ils deviennent une image de ce tracé, que l'application peint.
//!
//! **Ce qui se touche va ensemble** : une écriture à la main est faite de cent traits, une icône de dix
//! formes. Cent images ne se déplaceraient pas.

use super::noeuds::ecrite_de;
use super::ranger::{Plan, Role};
use super::{
    autour, nom, omettre, tourner, Contour, Dedans, Element, Lecture, Matiere, Sorte, TRACE,
};
use crate::couleur::Oklch;
use crate::geometry::{line_intersects_rect, Point, Rect};
use crate::types::BoardImage;
use std::collections::HashMap;

type Rvb = (u8, u8, u8);

/// Un trait à peindre, ses points comptés depuis le coin de son image.
#[derive(Debug, Clone, PartialEq)]
pub struct Trait {
    pub points: Vec<(f64, f64)>,
    pub ferme: bool,
    /// Ses points se rejoignent par des courbes.
    pub courbe: bool,
    pub tirets: bool,
    pub encre: Option<Rvb>,
    pub fond: Option<Rvb>,
    pub epaisseur: f64,
}

/// En combien de points un ovale se trace, reliés par des courbes.
const OVALE: usize = 24;
/// **La clarté la plus basse d'une encre** (Oklab) : leur page est blanche, la nôtre presque noire, et
/// un trait noir y disparaîtrait. À celle-ci il se lit sur les deux.
const CLARTE: f64 = 0.7;

/// Au-delà, un trait est une surface.
const EPAISSEUR_MAX: f64 = 100.0;

/// Ce qui se peint, avec ce qu'il faut pour savoir qui le touche.
struct Pose {
    rang: usize,
    r: Rect,
    membrane: Option<usize>,
}

fn epaisseur(e: &Element) -> f64 {
    e.v.nombre("strokeWidth")
        .unwrap_or(2.0)
        .clamp(0.1, EPAISSEUR_MAX)
}

fn main_levee(e: &Element) -> bool {
    matches!(e.v.texte("type"), Some("freedraw" | "draw"))
}

/// Ces deux tracés se touchent-ils ? D'une écriture à la main, deux lettres aussi proches que la plus
/// petite n'est grande.
fn se_touchent(a: &Element, b: &Element) -> bool {
    let (ra, rb) = (a.r, b.r);
    let entre = |a: f64, b: f64, c: f64, d: f64| (c - b).max(a - d).max(0.0);
    let ecart = entre(ra.left, ra.right(), rb.left, rb.right()).max(entre(
        ra.top,
        ra.bottom(),
        rb.top,
        rb.bottom(),
    ));
    let grand = |r: Rect| r.width.max(r.height);
    let lettre = grand(ra).min(grand(rb));
    // Bien plus loin que l'un et que l'autre : le plus souvent, on s'arrête ici.
    if ecart > lettre.max(EPAISSEUR_MAX) {
        return false;
    }
    if main_levee(a) && main_levee(b) {
        return ecart <= lettre;
    }
    if ecart > (epaisseur(a) + epaisseur(b)) / 2.0 {
        return false;
    }
    // La boîte d'un trait en biais entoure ce qu'il ne touche pas.
    let coupe = |t: &Element, r: Rect| match t.points[..] {
        [p, q] if !main_levee(t) => {
            line_intersects_rect(Point::new(p.0, p.1), Point::new(q.0, q.1), r)
                || r.contains_point(Point::new(p.0, p.1))
        }
        _ => true,
    };
    coupe(a, rb) && coupe(b, ra)
}

/// La tête d'un ensemble, en raccourcissant le chemin qui y mène.
fn tete(tetes: &mut [usize], mut i: usize) -> usize {
    while tetes[i] != i {
        tetes[i] = tetes[tetes[i]];
        i = tetes[i];
    }
    i
}

impl Lecture<'_> {
    /// Les tracés, chacun une image ; une flèche tenue à l'une de ses formes tient à elle.
    pub(super) fn les_dessins(&mut self, plan: &mut Plan) -> Vec<Dedans> {
        let mut poses = Vec::new();
        for rang in (0..self.els.len()).filter(|&i| plan.roles[i] == Role::Dessin) {
            let r = self.els[rang].r;
            poses.push(Pose {
                rang,
                r,
                membrane: self.membrane(plan, rang, r),
            });
        }
        let mut dessins = Vec::new();
        for ensemble in self.ensembles(&poses) {
            for p in &ensemble[1..] {
                plan.roles[p.rang] = Role::Dans(ensemble[0].rang);
            }
            omettre(&mut self.omis, TRACE);
            dessins.push(self.un_dessin(&ensemble));
        }
        dessins
    }

    /// Ceux qui se touchent, ou qu'on avait groupés, dans l'ordre où ils sont dessinés.
    fn ensembles<'p>(&self, poses: &'p [Pose]) -> Vec<Vec<&'p Pose>> {
        let mut tetes: Vec<usize> = (0..poses.len()).collect();
        let mut groupes = HashMap::new();
        for (i, a) in poses.iter().enumerate() {
            let ea = &self.els[a.rang];
            // Le groupe le plus large est le dernier de la liste.
            if let Some(crate::persist::tauri::Valeur::Texte(g)) = ea.v.liste("groupIds").last() {
                let premier = *groupes.entry(g.as_str()).or_insert(i);
                let (x, y) = (tete(&mut tetes, premier), tete(&mut tetes, i));
                tetes[x.max(y)] = x.min(y);
            }
            for (j, b) in poses[..i].iter().enumerate() {
                // Déjà ensemble : rien à regarder de plus. Un dessin dont tout se touche irait sinon au pire.
                let deja = tetes[i] == tetes[j];
                if !deja && a.membrane == b.membrane && se_touchent(ea, &self.els[b.rang]) {
                    let (x, y) = (tete(&mut tetes, j), tete(&mut tetes, i));
                    tetes[x.max(y)] = x.min(y);
                }
            }
        }
        let mut ensembles: Vec<Vec<&Pose>> = poses.iter().map(|_| Vec::new()).collect();
        for (i, p) in poses.iter().enumerate() {
            ensembles[tete(&mut tetes, i)].push(p);
        }
        ensembles.retain(|e| !e.is_empty());
        ensembles
    }

    fn un_dessin(&self, poses: &[&Pose]) -> Dedans {
        let mut traits: Vec<Trait> = poses
            .iter()
            .map(|p| self.un_trait(&self.els[p.rang]))
            .collect();
        // Leur boîte, l'épaisseur des traits comprise.
        let bords = traits.iter().flat_map(|t| {
            let m = t.epaisseur;
            (t.points.iter()).flat_map(move |(x, y)| [(x - m, y - m), (x + m, y + m)])
        });
        let r = autour(bords).unwrap_or(self.grandi(poses[0].r));
        for (x, y) in traits.iter_mut().flat_map(|t| &mut t.points) {
            (*x, *y) = (*x - r.left, *y - r.top);
        }
        let c = r.center();
        let mut image = BoardImage::new(nom(poses[0].rang), c.x, c.y, r.width, r.height);
        image.membrane_id = poses[0].membrane.map(nom);
        Dedans {
            image,
            matiere: Matiere::Trace(traits),
        }
    }

    fn un_trait(&self, e: &Element) -> Trait {
        let (r, c) = (e.r, e.r.center());
        let (mut points, ferme, courbe) = match e.sorte {
            Sorte::Forme(Contour::Losange) => (
                vec![
                    (c.x, r.top),
                    (r.right(), c.y),
                    (c.x, r.bottom()),
                    (r.left, c.y),
                ],
                true,
                false,
            ),
            Sorte::Forme(Contour::Ovale) => {
                let un = |i: usize| {
                    let (s, co) = (i as f64 * std::f64::consts::TAU / OVALE as f64).sin_cos();
                    (c.x + co * r.width / 2.0, c.y + s * r.height / 2.0)
                };
                ((0..OVALE).map(un).collect(), true, true)
            }
            Sorte::Forme(Contour::Rectangle) => {
                let (d, b) = (r.right(), r.bottom());
                (
                    vec![(r.left, r.top), (d, r.top), (d, b), (r.left, b)],
                    true,
                    false,
                )
            }
            _ => {
                let boucle = e.points.len() > 2 && e.points.first() == e.points.last();
                let courbe = main_levee(e) || e.v.champ("roundness").is_some();
                (e.points.clone(), boucle, courbe)
            }
        };
        tourner(&mut points, (c.x, c.y), e.angle);
        for (x, y) in &mut points {
            (*x, *y) = (*x * self.k, *y * self.k);
        }
        Trait {
            points,
            ferme,
            courbe,
            tirets: matches!(e.v.texte("strokeStyle"), Some("dashed" | "dotted")),
            encre: ecrite_de(e, "strokeColor").map(lisible),
            fond: ecrite_de(e, "backgroundColor").filter(|_| ferme),
            epaisseur: epaisseur(e) * self.k,
        }
    }
}

/// La même couleur, assez claire pour se lire sur les deux fonds.
fn lisible(c: Rvb) -> Rvb {
    let mut o = Oklch::des_octets(c);
    if o.l >= CLARTE {
        return c;
    }
    o.l = CLARTE;
    o.c = o.c.min(Oklch::chroma_maximale(o.l, o.h));
    o.octets()
}
