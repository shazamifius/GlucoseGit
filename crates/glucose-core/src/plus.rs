//! **Le « + » aux bords du nœud choisi** (fiche 666) : le tirer sur un nœud relie, le tirer dans le vide y fait naître une
//! idée déjà reliée.
//!
//! Ici, une seule question : **où il se montre**. Le dessin et le clic lisent la même liste (loi L4). Trois refus :
//!
//! * un nœud trop petit à l'écran pour porter ses poignées n'a pas de « + » non plus (POIGNEE-1) ;
//! * un côté d'où part, ou où arrive déjà, une flèche : elle y est, elle suffit ;
//! * un côté où la prise toucherait un voisin : elle lui volerait son clic.
//!
//! **Jamais zéro pour autant** (fiche 708) : quand les quatre côtés sont gênés, le moins gêné garde le sien, par-dessus son voisin. De
//! loin, au téléphone, deux blocs proches n'en avaient plus aucun, et rien ne disait pourquoi : un geste qui disparaît sans raison est
//! un geste perdu. Le bloc est choisi : c'est lui qu'on tire ; ailleurs, le toucher va au voisin.

use crate::arrow::{path_with, Noeuds};
use crate::geometry::Rect;
use crate::hit_priority::handle_side_px;
use crate::hit_priority::pick_consts::HANDLE_SLOP_PX;
use crate::quadtree::{noeud_au_rang, Noeud};
use crate::types::{Annotation, Board};

/// La demi-prise à la souris, en pixels logiques : un carré de 24, celui des cases de l'interface.
pub const PRISE_A_LA_SOURIS: f64 = 12.0;
/// La demi-prise au doigt : 48 points, la cible d'Android.
pub const PRISE_AU_DOIGT: f64 = 24.0;
/// Du bord du nœud au centre du « + » : la prise d'une poignée, puis la demi-prise de la souris. Les deux se touchent sans se
/// disputer un pixel.
pub const ECART: f64 = HANDLE_SLOP_PX + PRISE_A_LA_SOURIS;

/// Un côté du nœud.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cote {
    Droite,
    Dessous,
    Gauche,
    Dessus,
}

impl Cote {
    pub const TOUS: [Self; 4] = [Self::Droite, Self::Dessous, Self::Gauche, Self::Dessus];

    /// Le milieu de ce côté.
    pub fn milieu(self, r: Rect) -> (f64, f64) {
        let c = r.center();
        match self {
            Self::Droite => (r.right(), c.y),
            Self::Dessous => (c.x, r.bottom()),
            Self::Gauche => (r.left, c.y),
            Self::Dessus => (c.x, r.top),
        }
    }

    /// Le point à `d` de ce bord, vers le dehors.
    pub fn au_large(self, (x, y): (f64, f64), d: f64) -> (f64, f64) {
        match self {
            Self::Droite => (x + d, y),
            Self::Dessous => (x, y + d),
            Self::Gauche => (x - d, y),
            Self::Dessus => (x, y - d),
        }
    }

    /// Le côté de `r` dont `p` est le plus près.
    fn plus_proche(r: Rect, (x, y): (f64, f64)) -> Self {
        let ecart = |c: Self| match c {
            Self::Droite => (x - r.right()).abs(),
            Self::Dessous => (y - r.bottom()).abs(),
            Self::Gauche => (x - r.left).abs(),
            Self::Dessus => (y - r.top).abs(),
        };
        let mut meilleur = Self::Droite;
        for c in Self::TOUS {
            if ecart(c) < ecart(meilleur) {
                meilleur = c;
            }
        }
        meilleur
    }

    /// **Où se pose une boîte de cette taille** pour que la flèche tirée de ce côté l'atteigne en `bout` : par le milieu du
    /// côté qui fait face.
    pub fn poser(self, (x, y): (f64, f64), (l, h): (f64, f64)) -> (f64, f64) {
        match self {
            Self::Droite => (x, y - h / 2.0),
            Self::Dessous => (x - l / 2.0, y),
            Self::Gauche => (x - l, y - h / 2.0),
            Self::Dessus => (x - l / 2.0, y - h),
        }
    }
}

/// Un « + », dans le monde.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plus {
    pub cote: Cote,
    /// Le milieu du côté : d'où la flèche part.
    pub bord: (f64, f64),
    pub centre: (f64, f64),
}

impl Plus {
    /// Son carré, à `demi` unités du monde de son centre.
    pub fn carre(&self, demi: f64) -> Rect {
        let (x, y) = self.centre;
        Rect::new(x - demi, y - demi, 2.0 * demi, 2.0 * demi)
    }

    /// Ce point est-il dans sa prise ?
    pub fn est_vise(&self, (x, y): (f64, f64), demi: f64) -> bool {
        (x - self.centre.0).abs() <= demi && (y - self.centre.1).abs() <= demi
    }
}

/// **La zone du monde où un « + » de ce nœud peut se poser**, prise comprise : ce qu'il faut demander à l'index.
pub fn zone(boite: Rect, (zoom, prise): (f64, f64)) -> (f64, f64, f64, f64) {
    let d = (ECART + prise) / zoom;
    (
        boite.left - d,
        boite.top - d,
        boite.right() + d,
        boite.bottom() + d,
    )
}

/// **Les « + » du nœud `id`**, de boîte `boite`, à ce `zoom` (pixels logiques par unité du monde). `rangs` : les nœuds de sa
/// [`zone`] ; `noeuds` : de quoi savoir où une flèche touche. `montrable` : ceux que l'écran peut montrer, et qu'aucune poignée ne
/// couvre.
pub fn les_plus(
    board: &Board,
    rangs: &[u32],
    (id, boite): (&str, Rect),
    (zoom, prise): (f64, f64),
    noeuds: impl Noeuds + Copy,
    montrable: impl Fn(&Plus) -> bool,
) -> Vec<Plus> {
    if handle_side_px(boite.width.min(boite.height) * zoom).is_none() {
        return Vec::new();
    }
    let mut offerts: Vec<(Gene, Plus)> = Cote::TOUS
        .into_iter()
        .map(|cote| {
            let bord = cote.milieu(boite);
            let centre = cote.au_large(bord, ECART / zoom);
            Plus { cote, bord, centre }
        })
        .filter(montrable)
        .map(|p| (Gene::default(), p))
        .collect();
    for noeud in rangs.iter().filter_map(|&k| noeud_au_rang(board, k)) {
        match noeud {
            Noeud::Annotation(fleche) if matches!(fleche, Annotation::Arrow { .. }) => {
                let pris = cotes_pris(fleche, (id, boite), noeuds);
                for (gene, p) in &mut offerts {
                    gene.fleche |= pris.contains(&Some(p.cote));
                }
            }
            voisin if voisin.id() != id => {
                // Ce que l'œil voit de lui : un texte à sa hauteur d'ici, une membrane et son titre.
                let vu = match voisin {
                    Noeud::Annotation(a) => noeuds.boite_montree(a).or_else(|| Some(a.encre())),
                    autre => autre.rect(),
                };
                let Some(r) = vu else { continue };
                // La membrane qui l'entoure n'est pas un voisin ; son bord, si.
                let region = matches!(voisin, Noeud::Annotation(Annotation::Membrane { .. }));
                for (gene, p) in &mut offerts {
                    let carre = p.carre(prise / zoom);
                    if !r.overlaps(carre) || region && r.contains_rect(carre) {
                        continue;
                    }
                    gene.couvert += commune(r, carre);
                }
            }
            _ => {}
        }
    }
    let libre = |g: &Gene| !g.fleche && g.couvert <= 0.0;
    if offerts.iter().any(|(g, _)| libre(g)) {
        offerts.retain(|(g, _)| libre(g));
    } else {
        // Le moins gêné ; à égalité, le premier de l'ordre.
        offerts.sort_by(|(a, _), (b, _)| {
            (a.fleche.cmp(&b.fleche)).then(a.couvert.total_cmp(&b.couvert))
        });
        offerts.truncate(1);
    }
    offerts.into_iter().map(|(_, p)| p).collect()
}

/// Ce qui gêne un « + » : une flèche qui a déjà son côté, et ce que ses voisins couvrent de sa prise, en unités du monde.
#[derive(Default)]
struct Gene {
    fleche: bool,
    couvert: f64,
}

/// La surface que ces deux boîtes ont en commun ; jamais nulle si elles se touchent.
fn commune(a: Rect, b: Rect) -> f64 {
    let l = a.right().min(b.right()) - a.left.max(b.left);
    let h = a.bottom().min(b.bottom()) - a.top.max(b.top);
    (l.max(0.0) * h.max(0.0)).max(f64::MIN_POSITIVE)
}

/// Les côtés que cette flèche occupe : celui d'où elle part, celui où elle arrive.
fn cotes_pris(
    fleche: &Annotation,
    (id, boite): (&str, Rect),
    noeuds: impl Noeuds,
) -> [Option<Cote>; 2] {
    let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = fleche
    else {
        return [None; 2];
    };
    let est_lui = |bout: &Option<String>| bout.as_deref() == Some(id);
    let (part, arrive) = (est_lui(source_id), est_lui(target_id));
    if !part && !arrive {
        return [None; 2];
    }
    let points = path_with(fleche, noeuds).unwrap_or_default();
    let cote =
        |ici: bool, p: Option<&(f64, f64)>| p.filter(|_| ici).map(|&p| Cote::plus_proche(boite, p));
    [cote(part, points.first()), cote(arrive, points.last())]
}

#[cfg(test)]
mod tests;
