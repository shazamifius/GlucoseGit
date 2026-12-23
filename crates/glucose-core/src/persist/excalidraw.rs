//! **Lire un dessin d'Excalidraw** (`.excalidraw`, du JSON ; fiche 522). Le format n'a pas de norme
//! écrite : il est lu dans leur code (`packages/element/src/types.ts`, `data/restore.ts`), et sur de
//! vrais dessins de projets publics.
//!
//! Pur, comme [`json_canvas`] dont il rend le même [`Canevas`] : un texte entre, un tableau sort, avec
//! le compte de ce qui n'a pas d'équivalent.
//!
//! | Excalidraw | Glucose |
//! |---|---|
//! | une forme qui porte un texte, ou n'entoure que des textes l'un sous l'autre | un post-it de sa couleur |
//! | une forme qui entoure autre chose, un cadre | une membrane ; un texte tout en haut est son titre |
//! | un texte seul | un texte |
//! | une flèche | une flèche, tenue aux mêmes nœuds ; ses coudes la suivent |
//! | une image | une photo : son cadrage, son miroir, son angle, son opacité |
//! | tout le reste (tracé, trait, forme vide) | une image de ce tracé ([`dessin`]) |
//!
//! **Une forme ne perd jamais son texte** : les anciens dessins, et ceux que des scripts écrivent, posent
//! un texte sur une forme sans les lier. La place seule dit alors qu'il est le sien ([`ranger`]).
//!
//! **Les distances grandissent ensemble** jusqu'à ce que les textes tiennent ([`Mesures`]) : Glucose
//! n'a qu'un corps de texte. Un canevas est infini ; un texte coupé, lui, se perd.

use crate::error::CoreError;
use crate::geometry::Rect;
use crate::persist::json_canvas::{omettre, Canevas, Omis};
use crate::persist::tauri::{json, Valeur};
use crate::types::{Annotation, Board, BoardImage};
use std::collections::HashMap;
use std::sync::Arc;

pub mod dessin;
mod images;
mod noeuds;
mod ranger;

use dessin::Trait;

/// **Une image que le dessin porte en lui**, à sa place : ses octets, ou un tracé à peindre.
#[derive(Debug, Clone, PartialEq)]
pub struct Dedans {
    pub image: BoardImage,
    pub matiere: Matiere,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Matiere {
    /// Les mêmes octets servent à toutes ses copies.
    Octets(Arc<Vec<u8>>),
    Trace(Vec<Trait>),
}

/// **Comment Glucose écrit un texte** : son corps, la hauteur d'une ligne, ses marges de côté et de haut.
#[derive(Debug, Clone, Copy)]
pub struct Mesure {
    pub corps: f64,
    pub ligne: f64,
    pub marge: (f64, f64),
}

/// Ce que l'application sait de ses textes, et que la lecture n'a pas à deviner.
#[derive(Debug, Clone, Copy)]
pub struct Mesures {
    pub note: Mesure,
    pub texte: Mesure,
}

pub const SORTE_INCONNUE: &str = "élément d'une sorte inconnue";
pub const SANS_PLACE: &str = "élément sans place ni taille";
pub const CONTOUR: &str = "ovale ou losange devenu un rectangle";
pub const PENCHE: &str = "élément penché, redressé";
pub const TRACE: &str = "tracé devenu une image";
pub const SANS_POINTE: &str = "trait entre deux nœuds, devenu une flèche";
pub const IMAGE_ABSENTE: &str = "image absente du fichier";
pub const LIEN: &str = "lien d'une forme ou d'une flèche";

/// Au-delà, un dessin ne se lit pas : ranger chaque élément dans ce qui l'entoure les compare deux à
/// deux. Le plus gros des quinze lus en a deux cent soixante-dix.
const ELEMENTS_MAX: usize = 50_000;
/// Au-delà, un nombre ne place plus rien dans le monde de Glucose : une place, une taille et un point se
/// doublent en s'ajoutant et en tournant, puis le dessin grandit.
const LOIN: f64 = crate::monde::MONDE / (4.0 * noeuds::AGRANDI_MAX);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Contour {
    Rectangle,
    Losange,
    Ovale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sorte {
    Forme(Contour),
    Texte,
    Fleche,
    Trait,
    Image,
    Cadre,
    /// Une page web posée dans le dessin.
    Page,
}

impl Sorte {
    fn de(nom: &str) -> Option<Self> {
        Some(match nom {
            "rectangle" | "stickynote" => Self::Forme(Contour::Rectangle),
            "diamond" => Self::Forme(Contour::Losange),
            "ellipse" => Self::Forme(Contour::Ovale),
            "text" => Self::Texte,
            "arrow" => Self::Fleche,
            "line" | "freedraw" | "draw" => Self::Trait,
            "image" => Self::Image,
            "frame" | "magicframe" => Self::Cadre,
            "embeddable" | "iframe" => Self::Page,
            _ => return None,
        })
    }
}

/// **Un élément lu**, sa place remise à l'endroit : une largeur négative part de l'autre bord.
struct Element<'a> {
    v: &'a Valeur,
    sorte: Sorte,
    r: Rect,
    /// En radians, autour de son centre.
    angle: f64,
    /// Ceux d'une flèche ou d'un trait, dans le dessin, son angle déjà pris.
    points: Vec<(f64, f64)>,
}

impl<'a> Element<'a> {
    fn lire(v: &'a Valeur, omis: &mut Omis) -> Option<Self> {
        if v.booleen("isDeleted") == Some(true) || v.texte("type") == Some("selection") {
            return None;
        }
        let Some(sorte) = v.texte("type").and_then(Sorte::de) else {
            omettre(omis, SORTE_INCONNUE);
            return None;
        };
        let lu = Self::placer(v, sorte);
        if lu.is_none() {
            omettre(omis, SANS_PLACE);
        }
        lu
    }

    fn placer(v: &'a Valeur, sorte: Sorte) -> Option<Self> {
        let nombre = |cle: &str| v.nombre(cle).filter(|n| n.abs() <= LOIN);
        let (x, y) = (nombre("x")?, nombre("y")?);
        let angle = nombre("angle").unwrap_or(0.0);
        if matches!(sorte, Sorte::Fleche | Sorte::Trait) {
            let points = les_points(v, (x, y), angle)?;
            let r = autour(points.iter().copied())?;
            return Some(Self {
                v,
                sorte,
                r,
                angle: 0.0,
                points,
            });
        }
        let (l, h) = (nombre("width")?, nombre("height")?);
        let r = Rect::new(
            x.min(x + l),
            y.min(y + h),
            l.abs().max(1.0),
            h.abs().max(1.0),
        );
        Some(Self {
            v,
            sorte,
            r,
            angle,
            points: Vec::new(),
        })
    }

    /// Le texte tel qu'on l'a écrit : `text` porte en plus les coupures de ligne de sa boîte.
    fn ecrit(&self) -> &'a str {
        let ecrit = self.v.texte("originalText").filter(|t| !t.is_empty());
        ecrit
            .or_else(|| self.v.texte("text"))
            .unwrap_or_default()
            .trim_end()
    }

    /// Ses lignes à l'écran, coupures de sa boîte comprises.
    fn lignes(&self) -> usize {
        let dit = self.v.texte("text");
        dit.map_or(1, |t| t.trim_end().lines().count()).max(1)
    }

    /// Le corps de son texte : vingt par défaut, comme chez eux.
    fn corps(&self) -> f64 {
        let corps = self.v.nombre("fontSize").unwrap_or(20.0);
        corps.clamp(1.0, LOIN)
    }

    fn lien(&self) -> Option<&'a str> {
        self.v
            .texte("link")
            .map(str::trim)
            .filter(|l| !l.is_empty())
    }
}

/// Un nombre d'une liste, s'il place quelque chose.
fn reel(v: Option<&Valeur>) -> Option<f64> {
    let n = match v? {
        Valeur::Entier(n) => *n as f64,
        Valeur::Flottant(x) => *x,
        _ => return None,
    };
    (n.abs() <= LOIN).then_some(n)
}

/// Les points d'un trait, comptés depuis son origine, puis tournés autour du centre de leur boîte.
fn les_points(v: &Valeur, (x, y): (f64, f64), angle: f64) -> Option<Vec<(f64, f64)>> {
    let un = |p: &Valeur| match p {
        Valeur::Liste(p) => Some((x + reel(p.first())?, y + reel(p.get(1))?)),
        _ => None,
    };
    let mut points: Vec<(f64, f64)> = v.liste("points").iter().filter_map(un).collect();
    let centre = autour(points.iter().copied())?.center();
    tourner(&mut points, (centre.x, centre.y), angle);
    Some(points)
}

fn tourner(points: &mut [(f64, f64)], (cx, cy): (f64, f64), angle: f64) {
    if angle == 0.0 {
        return;
    }
    let (s, c) = angle.sin_cos();
    for (x, y) in points {
        let (dx, dy) = (*x - cx, *y - cy);
        (*x, *y) = (cx + dx * c - dy * s, cy + dx * s + dy * c);
    }
}

/// La boîte qui entoure ces points ; rien s'il n'y en a aucun.
fn autour(points: impl IntoIterator<Item = (f64, f64)>) -> Option<Rect> {
    let mut points = points.into_iter();
    let (x, y) = points.next()?;
    let (mut g, mut h, mut d, mut b) = (x, y, x, y);
    for (x, y) in points {
        (g, h, d, b) = (g.min(x), h.min(y), d.max(x), b.max(y));
    }
    Some(Rect::new(g, h, d - g, b - h))
}

/// **Tout le dessin, lu et rangé** : ce dont chaque nœud se fait.
struct Lecture<'a> {
    els: Vec<Element<'a>>,
    /// Le rang de l'élément qui porte ce nom ; en double, le premier.
    rangs: HashMap<&'a str, usize>,
    /// De combien les distances grandissent.
    k: f64,
    corps_courant: f64,
    mesures: Mesures,
    omis: Omis,
}

/// Le nom d'un nœud. Celui de l'élément n'est pas gardé : l'import renomme tout, et un inconnu peut
/// écrire deux fois le même.
fn nom(rang: usize) -> String {
    format!("e{rang}")
}

/// **Lit un dessin d'Excalidraw.** `adresse` : comment une adresse web s'écrit dans un texte de Glucose.
pub fn lire(
    texte: &str,
    mesures: Mesures,
    adresse: impl Fn(&str) -> String,
) -> Result<Canevas, CoreError> {
    let v = json::lire(texte.trim_start_matches('\u{feff}'))
        .map_err(|_| illisible("ce n'est pas du JSON entier"))?;
    match v.texte("type") {
        Some("excalidraw") => {}
        Some("excalidrawlib") => return Err(illisible("c'est une bibliothèque de formes")),
        _ => return Err(illisible("ce n'est pas un dessin d'Excalidraw")),
    }
    let ecrits = v.liste("elements");
    if ecrits.len() > ELEMENTS_MAX {
        return Err(illisible("il a trop d'éléments"));
    }
    let mut omis = Omis::new();
    let els: Vec<Element> = (ecrits.iter())
        .filter_map(|e| Element::lire(e, &mut omis))
        .collect();
    let mut rangs = HashMap::new();
    for (i, e) in els.iter().enumerate() {
        if let Some(id) = e.v.texte("id") {
            rangs.entry(id).or_insert(i);
        }
    }
    let mut l = Lecture {
        els,
        rangs,
        k: 1.0,
        corps_courant: 0.0,
        mesures,
        omis,
    };
    let mut plan = l.ranger();
    l.corps_courant = l.le_corps_courant();
    l.k = l.agrandissement(&plan);
    let mut tableau = Board::new("main", "Dessin");
    let mut dedans = l.les_images(v.champ("files"), &plan, &mut tableau.annotations);
    dedans.append(&mut l.les_dessins(&mut plan));
    let mut noeuds = l.les_noeuds(&plan, &adresse);
    tableau.annotations.splice(0..0, noeuds.drain(..));
    tableau.annotations.append(&mut l.les_fleches(&plan));
    Ok(Canevas {
        tableau,
        fichiers: Vec::new(),
        dedans,
        domaines: Vec::new(),
        textes_entiers: true,
        omis: l.omis,
    })
}

fn illisible(detail: &str) -> CoreError {
    CoreError::DeserializationError(format!("dessin illisible (Excalidraw) : {detail}"))
}

/// Un post-it de cette couleur, à cette place.
fn post_it(
    id: String,
    texte: String,
    r: Rect,
    (papier, encre): (String, Option<String>),
) -> Annotation {
    let mut a = Annotation::sticky(id, r.left, r.top, texte);
    if let Annotation::Sticky {
        width,
        height,
        color,
        bg_color,
        ..
    } = &mut a
    {
        (*width, *height) = (Some(r.width), Some(r.height));
        (*color, *bg_color) = (encre, Some(papier));
    }
    a
}

#[cfg(test)]
mod tests;
