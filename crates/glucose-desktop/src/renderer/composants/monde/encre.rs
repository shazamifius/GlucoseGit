//! **Ce qu'un texte éclaire de loin** (fiche 675) : les barres mêmes que GRIS-1 pose pour lui, et la couleur de qui l'a écrit.
//!
//! Une barre éclaire de ce qu'elle a de clair : l'encre de sa ligne, un trait, une puce ; un papier sombre, presque rien. Rien n'est
//! mesuré deux fois, et ce que la lumière montre est ce que le gris montre.
//!
//! # Qui, et à quel point
//!
//! La première main qui a écrit ce texte, que l'histoire connaît : chaude pour quelqu'un, froide pour une IA, blanche quand rien
//! ne le dit. Celle d'une IA est aussi trois fois plus faible : qui distingue mal le chaud du froid lit la même chose. La couleur
//! qu'on a choisie pour un texte reste la sienne, et celle d'une famille y entre à la mesure de sa sûreté.
//!
//! # Quand
//!
//! La teinte dit qui, la force dit quand (fiche 681) : ce qu'on a écrit le dernier brille le plus ([`jours`]).

use super::{releve, touche, Lecture, Pavage, Tuile};
use crate::params::ViewPass;
use crate::present::formes_gpu::{Genre, Primitive};
use crate::present::lumiere_gpu::{Encre, Monde};
use crate::present::monde_gpu::{Tuile as TuileGpu, Vue};
use crate::renderer::{card, halo, PaintKit};
use crate::theme::Theme;
use glucose_core::couleur::Rgb;
use glucose_core::store::journal::Provenance;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, Viewport};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

pub(super) mod jours;

/// Les mains de ce tableau, nœud par nœud.
pub(super) type Ecrits<'a> = Option<&'a HashMap<String, Provenance>>;

/// La lumière de quelqu'un, d'une IA, et de ce dont on ne sait rien : sa teinte à l'écran, et sa force.
const QUELQU_UN: ([f32; 3], f32) = ([1.0, 0.86, 0.67], 1.5);
const UNE_IA: ([f32; 3], f32) = ([0.70, 0.79, 0.94], 0.55);
const PERSONNE: ([f32; 3], f32) = ([1.0, 0.965, 0.91], 1.0);

/// **Les mains de ce tableau**, si la lumière les dit : éteinte, elle ne lit rien.
pub(super) fn ecrits<'a>(store: &'a Store, kit: PaintKit<'_>, tableau: &str) -> Ecrits<'a> {
    let tout = &store.journal.provenances;
    tout.get(tableau).filter(|_| kit.theme.eclaire())
}

/// Une valeur d'image, en lumière.
fn vraie(c: f32) -> f32 {
    glucose_core::couleur::lineaire(f64::from(c)) as f32
}

/// **Une IA a-t-elle écrit ces mots la première ?** Par ce que l'histoire sait d'elle, jamais par son nom : quelqu'un qui se
/// nommerait « agent » reste quelqu'un.
fn d_une_ia(p: &Provenance) -> Option<bool> {
    let premiere = p.par.first()?;
    let elle = |a: &glucose_core::persist::histoire::Auteur| {
        a.agent && a.en_mots().as_deref() == Some(premiere.as_str())
    };
    Some(p.autres.iter().any(|(a, _)| elle(a)))
}

/// **La lumière de ce texte**, par point d'encre pleine : qui, quand, et désigné ou non.
pub(super) fn teinte_de(ann: &Annotation, lecture: &Lecture<'_>) -> [f32; 3] {
    let ecrit = lecture.ecrits.and_then(|e| e.get(ann.id()));
    let main = ecrit.and_then(d_une_ia);
    let (teinte, force) = match main {
        None => PERSONNE,
        Some(true) => UNE_IA,
        Some(false) => QUELQU_UN,
    };
    let sens = lecture.kit.sens;
    let (r, v, b) = card::papier_du(lecture.kit).couleurs(sens, ann).teinte;
    let la_sienne = a_clarte_egale([r, v, b].map(|c| f32::from(c) / 255.0));
    let surete = sens.lueur(ann).1.clamp(0.0, 1.0);
    let quand = lecture.jours.force(ecrit.map(|p| p.le));
    let eclat = halo::Eclat::de(ann, lecture.designees).force() * quand;
    std::array::from_fn(|i| {
        (vraie(teinte[i]) * force * (1.0 - surete) + la_sienne[i] * surete) * eclat
    })
}

/// La clarté d'une couleur, en lumière (Rec. 709).
fn clarte([r, v, b]: [f32; 3]) -> f32 {
    0.2126 * vraie(r) + 0.7152 * vraie(v) + 0.0722 * vraie(b)
}

/// **Cette couleur, en lumière, aussi claire que toute autre** (fiche 684) : un bleu nuit garde sa nuance et n'éclaire pas quinze
/// fois moins qu'un jaune. Le noir n'a pas de nuance : il prend la lumière de ce dont on ne sait rien.
fn a_clarte_egale(couleur: [f32; 3]) -> [f32; 3] {
    let part = clarte(PERSONNE.0) / clarte(couleur);
    if part.is_finite() {
        couleur.map(|c| vraie(c) * part)
    } else {
        PERSONNE.0.map(vraie)
    }
}

/// **L'encre qu'on a choisie pour un texte nu** (fiche 684), et la clarté pour laquelle elle compte : celle des mots ordinaires.
///
/// Un rose est deux fois moins clair que l'encre du thème. Compté pour ce qu'il est, un texte rose écrit aujourd'hui brillerait
/// comme un blanc de l'an dernier : la force dit quand, elle ne dit pas la couleur.
pub(super) struct Choisie {
    encre: [f32; 3],
    clarte: f32,
}

impl Choisie {
    pub fn de(encre: Option<Rgb>, theme: &Theme) -> Option<Self> {
        let (r, v, b) = encre?;
        let mots = theme.card_body;
        Some(Self {
            encre: [r, v, b].map(|c| f32::from(c) / 255.0),
            clarte: clarte([mots.red(), mots.green(), mots.blue()]),
        })
    }

    /// Cette couleur est-elle la sienne ? À moins d'un demi-octet : l'opacité y a été multipliée, puis divisée.
    fn est(&self, couleur: [f32; 3]) -> bool {
        (self.encre.iter().zip(couleur)).all(|(e, c)| (e - c).abs() < 0.5 / 255.0)
    }
}

/// **Ce que ces barres éclairent.** Leur couleur est prémultipliée : son opacité dit déjà la part de sa place que l'encre couvre.
pub(super) fn de_ces_formes(
    formes: &[Primitive],
    teinte: [f32; 3],
    choisie: Option<Choisie>,
) -> impl Iterator<Item = Encre> + '_ {
    formes.iter().filter_map(move |p| {
        let Genre::Arrondi { forme, demi } = &p.genre else {
            return None;
        };
        let [r, v, b, a] = p.couleur;
        if *demi > 0.0 || a <= 0.0 {
            return None;
        }
        let couleur = [r / a, v / a, b / a];
        let clarte = match &choisie {
            Some(c) if c.est(couleur) => c.clarte,
            _ => clarte(couleur),
        };
        Some(Encre {
            boite: [forme.gauche, forme.haut, forme.droite, forme.bas],
            lumiere: teinte.map(|t| t * clarte * a),
        })
    })
}

/// **Ce qu'éclaire un texte hors de sa tuile**, à l'écran : celui qu'on glisse, celui d'une membrane minimisée. Le relevé même
/// des tuiles, porté là où la vue le met.
pub(in crate::renderer) fn hors_tuile(
    ann: &Annotation,
    (store, kit, pass): (&Store, PaintKit<'_>, ViewPass<'_>),
    (designees, pavage): (&[(String, f32)], &Pavage),
) -> Vec<Encre> {
    let (Annotation::Text { x, y, .. }, Some(board)) = (ann, pass.board) else {
        return Vec::new();
    };
    let lecture = Lecture {
        kit,
        store,
        eclairages: &[],
        designees,
        ecrits: ecrits(store, kit, &board.id),
        jours: &pavage.jours,
    };
    let mut encres = releve::relever(&[(0, ann)], (*x, *y), &lecture).encres;
    let (dx, dy) = pass.vp.vers_l_ecran((*x, *y));
    let (dx, dy, e) = (dx as f32, dy as f32, pass.vp.scale as f32);
    for encre in &mut encres {
        let [g, h, d, b] = encre.boite;
        encre.boite = [g * e + dx, h * e + dy, d * e + dx, b * e + dy];
    }
    encres
}

impl Pavage {
    /// **Les lignes qui éclairent cet écran** : celles des tuiles qu'il touche, et de celles à moins de `marge` pixels de lui.
    pub(in crate::renderer) fn encres(
        &self,
        vp: &Viewport,
        (largeur, hauteur): (f32, f32),
        marge: f32,
    ) -> Monde {
        let marge = f64::from(marge);
        let (g, h) = vp.vers_le_monde((-marge, -marge));
        let (d, b) = vp.vers_le_monde((f64::from(largeur) + marge, f64::from(hauteur) + marge));
        let mut visibles: Vec<&Tuile> = (self.tuiles.iter())
            .filter(|(c, t)| !self.perimees.contains(*c) && touche(t.boite, [g, h, d, b]))
            .map(|(_, t)| t)
            .collect();
        visibles.sort_by_key(|t| t.rang);
        let tuiles = visibles.into_iter().map(|t| TuileGpu {
            rang: t.rang,
            origine: t.origine,
            version: t.version,
            elements: Arc::clone(&t.encres),
            // La lumière s'additionne : son ordre ne change rien.
            cles: Arc::new(vec![0; t.encres.len()]),
        });
        Monde {
            vue: Vue {
                echelle: vp.scale,
                decalage: (vp.x, vp.y),
            },
            tuiles: tuiles.collect(),
        }
    }
}

/// Ce que la lumière dit d'un nœud entre dans l'empreinte de sa tuile ; éteinte, rien.
pub(super) fn hacher(ann: &Annotation, lecture: &Lecture, h: &mut impl Hasher) {
    if lecture.kit.theme.eclaire() {
        teinte_de(ann, lecture).map(f32::to_bits).hash(h);
    }
}

#[cfg(test)]
mod tests;
