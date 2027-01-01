//! **Un mot allumé, à l'écran** (ALLUME-1, fiche 714) : une phrase en haut dit le mot et combien de nœuds le
//! portent, et la toucher l'éteint ; **des ronds au bord disent où sont ceux qu'on ne voit pas**, et
//! combien. En toucher un vole vers le plus proche des siens.
//!
//! **Rien ne se perd** : chaque nœud du tableau qui porte le mot se voit, ou se compte dans un rond. Ceux
//! des autres tableaux n'ont pas de direction : la phrase les compte.
//!
//! **Seize ronds au plus** ([`RONDS`]), quel que soit l'écran : deux ronds plus proches que le seizième du
//! tour n'en font qu'un, à leur milieu. C'est la seule distance d'ici, et elle suit l'écran d'elle-même.
//!
//! Le dessin et la main lisent la même place (loi L4) : celle de la dernière image ([`Places`]).

use super::chrome::Morceau;
use super::{minimap, UiState};
use crate::commandes::dire::selon_la_main;
use crate::portee::Portee;
use crate::theme::{Theme, CIBLE_DU_DOIGT};
use crate::typography::{Face, TextStyle, Typography};
use glucose_core::geometry::Rect;
use glucose_core::lentille::Allumes;
use glucose_core::report::Melange;
use glucose_core::store::Store;
use glucose_core::types::{Board, Id, Viewport};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};

/// Combien de ronds au plus autour de l'écran, et le nom de chacun pour la carte graphique.
pub const RONDS: usize = 16;
const NOMS: [&str; RONDS] = [
    "allume-0",
    "allume-1",
    "allume-2",
    "allume-3",
    "allume-4",
    "allume-5",
    "allume-6",
    "allume-7",
    "allume-8",
    "allume-9",
    "allume-10",
    "allume-11",
    "allume-12",
    "allume-13",
    "allume-14",
    "allume-15",
];

/// Le rayon d'un rond, le corps de son nombre, son écart au bord et à la phrase (points d'interface).
const RAYON: f32 = 14.0;
const NOMBRE: f32 = 12.0;
const ECART: f32 = 8.0;
/// Un mot plus long se coupe, dans la phrase.
const SIGNES: usize = 24;

/// **Un mot allumé.** Ce qu'il allume est dans le document qu'on regarde ([`Store::allumes`]).
pub struct Allumage {
    pub mot: String,
    /// L'identité du document où il l'a été : un autre document l'éteint.
    pub document: String,
    /// La version où on l'a cherché : le document change, on le cherche encore.
    pub pour: Option<u64>,
    /// Ce qui, du tableau montré, le porte, et pour quoi cette liste vaut.
    boites: Vec<(Id, Rect)>,
    de: Option<Cle>,
    places: Places,
    phrase: Option<Tampon>,
    ronds: Vec<Tampon>,
}

/// Le numéro de l'allumage, la version, le tableau, la membrane où l'on est entré.
type Cle = (u64, u64, Id, Option<String>);

/// Un petit dessin gardé, et la clé qui l'a décidé.
struct Tampon {
    cle: u64,
    pixmap: Rc<Pixmap>,
}

/// **Où sont la phrase et les ronds** : ce que la dernière image a montré.
#[derive(Default)]
struct Places {
    phrase: (f32, f32),
    ronds: Vec<Rond>,
}

/// **Un rond** : son centre à l'écran, combien de nœuds il compte, le plus proche d'entre eux.
#[derive(Debug, Clone, PartialEq)]
pub struct Rond {
    pub centre: (f32, f32),
    pub nombre: usize,
    pub vers: Id,
    /// Son dessin, parmi ceux qu'on garde.
    dessin: u64,
}

/// Ce que la main touche.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cible {
    Eteindre,
    Vers(Id),
}

impl Allumage {
    pub fn nouveau(mot: &str, document: &str) -> Self {
        Self {
            mot: mot.trim().to_string(),
            document: document.to_string(),
            pour: None,
            boites: Vec::new(),
            de: None,
            places: Places::default(),
            phrase: None,
            ronds: Vec::new(),
        }
    }

    /// Les ronds de la dernière image.
    #[cfg(test)]
    pub(crate) fn ronds(&self) -> &[Rond] {
        &self.places.ronds
    }
}

/// **Tient la phrase et les ronds à jour** : la vue bouge à chaque image, les ronds aussi.
pub(super) fn tenir(
    ui: &mut UiState,
    store: &Store,
    kit: (&Typography, &Theme),
    ecran: (f32, f32),
) {
    let Some(mut a) = ui.allumage.take() else {
        return;
    };
    if let (Some(allumes), Some(board)) = (store.allumes(), store.active_board()) {
        a.relire((store, board), allumes);
        a.placer(ui, (allumes, board), kit, ecran);
    }
    ui.allumage = Some(a);
}

impl Allumage {
    /// Les nœuds de ce tableau qui portent le mot, là où l'œil les voit : relus quand quelque chose change.
    fn relire(&mut self, (store, board): (&Store, &Board), allumes: &Allumes) {
        let focus = store.focus.clone();
        let cle = (allumes.numero(), store.version, board.id.clone(), focus);
        if self.de.as_ref() == Some(&cle) {
            return;
        }
        self.boites = boites(board, store.focus.as_deref(), allumes);
        self.de = Some(cle);
    }

    fn placer(
        &mut self,
        ui: &UiState,
        (allumes, board): (&Allumes, &Board),
        kit: (&Typography, &Theme),
        ecran: (f32, f32),
    ) {
        let (s, visible) = (ui.scale(), ui.ecran_visible(ecran));
        let mots = dire(&self.mot, allumes.nombre(), self.boites.len());
        let cle = empreinte(&mots, s, kit.1);
        if self.phrase.as_ref().is_none_or(|p| p.cle != cle) {
            let dessinee =
                super::rideaux::infobulle::peindre((mots.0.as_str(), mots.1.as_str()), s, kit);
            self.phrase = dessinee.map(|p| Tampon {
                cle,
                pixmap: Rc::new(p),
            });
        }
        let (pl, ph) = (self.phrase.as_ref()).map_or((0.0, 0.0), |p| {
            (p.pixmap.width() as f32, p.pixmap.height() as f32)
        });
        let (gauche, haut) = (ui.marges.gauche, ui.header_height());
        let x = gauche + (visible.w - gauche - pl) / 2.0;
        self.places.phrase = (x.max(gauche).round(), (haut + ECART * s).round());

        // Ce qu'on voit du tableau ; et où les ronds se posent, sous la phrase.
        let vue = [gauche, haut, visible.w, visible.h];
        let bord = (RAYON + ECART) * s;
        let sous = self.places.phrase.1 + ph;
        let tour = [
            gauche + bord,
            sous + bord,
            visible.w - bord,
            visible.h - bord,
        ];
        let mut ronds = ronds(&self.boites, &board.viewport, vue, tour);
        // La minicarte garde son coin : un rond qui y tomberait monte juste au-dessus.
        if let Some((mx, my, ..)) = minimap::place(visible, s) {
            for r in &mut ronds {
                if r.centre.0 + bord > mx && r.centre.1 + bord > my {
                    r.centre.1 = my - bord;
                }
            }
        }
        self.places.ronds = ronds;
        self.dessiner_les_ronds(s, kit);
    }

    /// Un dessin par nombre montré : celui d'avant s'il y est déjà.
    fn dessiner_les_ronds(&mut self, s: f32, kit: (&Typography, &Theme)) {
        let mut gardes = std::mem::take(&mut self.ronds);
        for r in &mut self.places.ronds {
            let texte = match r.nombre {
                n @ 0..=99 => n.to_string(),
                _ => "99+".to_string(),
            };
            let cle = empreinte(&texte, s, kit.1);
            r.dessin = cle;
            if self.ronds.iter().any(|t| t.cle == cle) {
                continue;
            }
            let garde = gardes.iter().position(|t| t.cle == cle);
            let neuf = || {
                disque(&texte, s, kit).map(|p| Tampon {
                    cle,
                    pixmap: Rc::new(p),
                })
            };
            self.ronds
                .extend(garde.map(|i| gardes.swap_remove(i)).or_else(neuf));
        }
    }
}

/// **Ce que la phrase dit** : le mot et combien le portent, puis combien sont ailleurs, et comment éteindre.
fn dire(mot: &str, total: usize, ici: usize) -> (String, String) {
    let court: String = mot.chars().take(SIGNES).collect();
    let suite = if court.len() < mot.len() { "…" } else { "" };
    let compte = match total {
        0 => "plus aucun résultat".to_string(),
        1 => "1 résultat".to_string(),
        n => format!("{n} résultats"),
    };
    let ailleurs = match total.saturating_sub(ici) {
        0 => String::new(),
        1 => "Dont 1 dans un autre tableau. ".to_string(),
        n => format!("Dont {n} dans d'autres tableaux. "),
    };
    let eteindre = selon_la_main("Échap éteint.", "Touche pour éteindre.");
    (
        format!("« {court}{suite} » : {compte}"),
        format!("{ailleurs}{eteindre}"),
    )
}

fn empreinte(quoi: &impl Hash, s: f32, theme: &Theme) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (quoi, s.to_bits(), theme.empreinte()).hash(&mut h);
    h.finish()
}

/// La boîte de chaque nœud allumé de ce tableau : une flèche, là où elle se trace ; ce qu'une minimisée
/// réduit, dans sa boîte.
fn boites(board: &Board, focus: Option<&str>, allumes: &Allumes) -> Vec<(Id, Rect)> {
    let carte = glucose_core::membrane_reduite::carte_des_reductions(board, focus);
    let toutes = glucose_core::arrow::boites_du_tableau(board);
    let encre = |a| glucose_core::arrow::encre_vue(a, |n: &str| toutes.get(n).copied());
    let images = (board.les_images())
        .filter(|i| allumes.porte(&i.id))
        .map(|i| (i.id.as_str(), i.rect()));
    let annotations = (board.annotations_avec_rang())
        .map(|(_, a)| a)
        .filter(|a| allumes.porte(a.id()))
        .map(|a| (a.id(), encre(a)));
    let vue = |id: &str, r| crate::renderer::reduites::boite_dessinee(carte.as_ref(), id, r);
    (images.chain(annotations))
        .map(|(id, r)| (id.to_string(), vue(id, r)))
        .collect()
}

/// Plusieurs nœuds hors de l'écran, dans la même direction : la somme de leurs places sur le tour, leur
/// nombre, et le plus proche — sa distance, son rang.
#[derive(Clone, Copy)]
struct Amas {
    somme: f64,
    nombre: usize,
    proche: (f64, usize),
}

impl Amas {
    fn milieu(&self) -> f64 {
        self.somme / self.nombre as f64
    }

    /// Les deux n'en font qu'un ; `apres` : l'autre est un tour plus loin.
    fn avec(self, autre: Self, apres: f64) -> Self {
        Self {
            somme: self.somme + autre.somme + apres * autre.nombre as f64,
            nombre: self.nombre + autre.nombre,
            proche: if autre.proche.0 < self.proche.0 {
                autre.proche
            } else {
                self.proche
            },
        }
    }
}

/// **Les ronds de cette vue** : chaque nœud qu'on ne voit pas, là où la ligne du milieu vers lui touche le
/// tour ; les trop proches n'en font qu'un. `vue` et `tour` : gauche, haut, droite, bas, à l'écran.
pub fn ronds(boites: &[(Id, Rect)], vp: &Viewport, vue: [f32; 4], tour: [f32; 4]) -> Vec<Rond> {
    let [vg, vh, vd, vb] = vue.map(f64::from);
    let [g, h, d, b] = tour.map(f64::from);
    let (l, ht) = (d - g, b - h);
    if l <= 0.0 || ht <= 0.0 {
        return Vec::new();
    }
    let (mx, my) = ((g + d) / 2.0, (h + b) / 2.0);
    let mut amas: Vec<Amas> = Vec::new();
    for (rang, (_, r)) in boites.iter().enumerate() {
        let (x1, y1) = vp.vers_l_ecran((r.left, r.top));
        let (x2, y2) = vp.vers_l_ecran((r.right(), r.bottom()));
        if x2 > vg && x1 < vd && y2 > vh && y1 < vb {
            continue;
        }
        let (dx, dy) = ((x1 + x2) / 2.0 - mx, (y1 + y2) / 2.0 - my);
        amas.push(Amas {
            somme: sur_le_tour((dx, dy), (l, ht)),
            nombre: 1,
            proche: (dx.hypot(dy), rang),
        });
    }
    amas.sort_by(|a, b| a.somme.total_cmp(&b.somme));
    let longueur = 2.0 * (l + ht);
    (fondre(amas, longueur).into_iter())
        .map(|a| {
            let (x, y) = du_tour(a.milieu().rem_euclid(longueur), (l, ht));
            Rond {
                centre: ((g + x) as f32, (h + y) as f32),
                nombre: a.nombre,
                vers: boites[a.proche.1].0.clone(),
                dessin: 0,
            }
        })
        .collect()
}

/// **Les amas trop proches n'en font qu'un**, dans l'ordre du tour, le dernier et le premier compris.
fn fondre(tries: Vec<Amas>, longueur: f64) -> Vec<Amas> {
    let pas = longueur / RONDS as f64;
    let mut fondus: Vec<Amas> = Vec::new();
    let poser = |fondus: &mut Vec<Amas>, mut a: Amas| {
        while let Some(avant) = fondus.pop_if(|avant| a.milieu() - avant.milieu() < pas) {
            a = avant.avec(a, 0.0);
        }
        fondus.push(a);
    };
    for a in tries {
        poser(&mut fondus, a);
    }
    while let [premier, .., dernier] = fondus.as_slice() {
        if premier.milieu() + longueur - dernier.milieu() >= pas {
            break;
        }
        let dernier = dernier.avec(*premier, longueur);
        fondus.remove(0);
        fondus.pop();
        poser(&mut fondus, dernier);
    }
    fondus
}

/// Où cette direction touche le tour, compté depuis son coin haut gauche, dans le sens d'une montre.
fn sur_le_tour((dx, dy): (f64, f64), (l, h): (f64, f64)) -> f64 {
    let (tx, ty) = (l / 2.0 / dx.abs(), h / 2.0 / dy.abs());
    let t = tx.min(ty);
    let (x, y) = (l / 2.0 + dx * t, h / 2.0 + dy * t);
    match (tx < ty, dx > 0.0, dy > 0.0) {
        (true, true, _) => l + y,
        (true, false, _) => 2.0 * l + h + (h - y),
        (false, _, false) => x,
        (false, _, true) => l + h + (l - x),
    }
}

/// L'inverse : le point du tour à cette distance de son coin haut gauche.
fn du_tour(t: f64, (l, h): (f64, f64)) -> (f64, f64) {
    if t < l {
        (t, 0.0)
    } else if t < l + h {
        (l, t - l)
    } else if t < 2.0 * l + h {
        (2.0 * l + h - t, h)
    } else {
        (0.0, 2.0 * (l + h) - t)
    }
}

/// Un rond, à l'encre du thème — la couleur des lueurs qu'il compte — et son nombre.
fn disque(texte: &str, s: f32, (typo, theme): (&Typography, &Theme)) -> Option<Pixmap> {
    let cote = (2.0 * RAYON * s).ceil();
    let mut tampon = Pixmap::new(cote as u32, cote as u32)?;
    let mut encre = Paint {
        anti_alias: true,
        ..Default::default()
    };
    encre.set_color(theme.text_primary);
    let rond = PathBuilder::from_circle(cote / 2.0, cote / 2.0, cote / 2.0)?;
    let vue = &mut tampon.as_mut();
    vue.remplir(&rond, &encre, FillRule::Winding, Transform::identity());
    let style = TextStyle {
        size: NOMBRE * s,
        color: theme.bg_canvas,
        face: Face::Bold,
    };
    let (w, h) = typo.measure_text(texte, style.size, style.face);
    typo.draw_text(vue, texte, (cote - w) / 2.0, (cote - h) / 2.0, style);
    Some(tampon)
}

/// **Ce que l'image pose** : les ronds, puis la phrase. Rien tant que le mot n'a pas été cherché.
pub(super) fn morceaux(ui: &UiState) -> impl Iterator<Item = Morceau<'_>> {
    let a = ui.allumage.as_ref().filter(|a| a.de.is_some());
    let ronds = a.into_iter().flat_map(|a| {
        (a.places.ronds.iter().zip(NOMS)).filter_map(move |(r, nom)| {
            let t = a.ronds.iter().find(|t| t.cle == r.dessin)?;
            let moitie = t.pixmap.width() as f32 / 2.0;
            Some(t.a_poser(nom, (r.centre.0 - moitie, r.centre.1 - moitie)))
        })
    });
    let phrase = a.and_then(|a| Some(a.phrase.as_ref()?.a_poser("allume-mot", a.places.phrase)));
    ronds.chain(phrase)
}

impl Tampon {
    fn a_poser(&self, nom: &'static str, origine: (f32, f32)) -> Morceau<'_> {
        Morceau::Tampon {
            nom,
            dessins: self.cle,
            pixmap: &self.pixmap,
            origine: (origine.0.round(), origine.1.round()),
            melange: Melange::Composer,
            opacite: 1.0,
        }
    }
}

/// **Ce qui est sous ce point** : la phrase, ou un rond — toute la cible d'un doigt autour de lui.
pub fn sous(ui: &UiState, (x, y): (f32, f32)) -> Option<Cible> {
    let a = ui.allumage.as_ref().filter(|_| !ui.sans_interface())?;
    let phrase = a.phrase.as_ref()?;
    let (px, py) = a.places.phrase;
    let (l, h) = (phrase.pixmap.width() as f32, phrase.pixmap.height() as f32);
    if x >= px && x < px + l && y >= py && y < py + h {
        return Some(Cible::Eteindre);
    }
    let portee = CIBLE_DU_DOIGT / 2.0 * ui.scale();
    (a.places.ronds.iter())
        .map(|r| ((r.centre.0 - x).hypot(r.centre.1 - y), r))
        .filter(|(d, _)| *d <= portee)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, r)| Cible::Vers(r.vers.clone()))
}

#[cfg(test)]
mod tests;
