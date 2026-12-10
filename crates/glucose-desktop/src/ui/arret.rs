//! **L'avertissement de Mary** (fiche 314, le chef, 10/12) : une étirée arrêtée par une photo
//! verrouillée le dit. Un anneau jaune entoure **la photo qui l'arrête** (Mary veut savoir laquelle),
//! et une étiquette, sous le coin bas droit de l'étirée, le dit en mots ; un clic sur l'étiquette
//! vole jusqu'à la photo. Quand le mur la laisse passer, l'étirée finit de grandir et l'avertissement
//! tombe : il n'est que la lecture de `Store::membranes_arretees`, gardée par version du document.
//!
//! La mise en page est une fonction pure ([`placer`]) : le dessin et la main lisent la même (L4).

use super::UiState;
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use glucose_core::geometry::Rect;
use glucose_core::store::Store;
use tiny_skia::{Paint, PathBuilder, PixmapMut, Stroke, Transform};

const LIBELLE: &str = "Arrêtée par une photo verrouillée · voir";
/// Le corps de l'étiquette, son rembourrage, son écart sous l'étirée ; l'anneau, autour du mur.
const CORPS: f32 = 12.0;
const REMBOURRAGE: f32 = 8.0;
const SOUS: f32 = 6.0;
const ANNEAU: f32 = 6.0;
const TRAIT: f32 = 3.0;

/// Un rectangle `(x, y, largeur, hauteur)`, en points de l'écran.
pub type Boite = (f32, f32, f32, f32);

/// **Ce que le document dit, à sa version** : par étirée arrêtée, sa boîte et ses murs (monde).
#[derive(Debug, Clone, Default)]
pub struct Vus {
    version: u64,
    tableau: String,
    arrets: Vec<(Rect, Vec<(String, Rect)>)>,
}

impl Vus {
    /// **Une étirée au moins est arrêtée** : le calque des décisions se peint pour la montrer.
    pub fn avertit(&self) -> bool {
        !self.arrets.is_empty()
    }
}

/// **Un avertissement posé à l'écran** : l'étiquette, et les anneaux des murs.
#[derive(Debug, Clone, PartialEq)]
pub struct Avertissement {
    pub etiquette: Boite,
    pub mur: String,
    pub anneaux: Vec<Boite>,
}

/// **Relit les étirées arrêtées** quand le document ou le tableau a changé — une fois par version.
pub fn tenir(store: &Store, ui: &mut UiState) {
    let tableau = &store.project.active_board_id;
    if ui
        .arrets
        .as_ref()
        .is_some_and(|v| v.version == store.version && &v.tableau == tableau)
    {
        return;
    }
    let boite = |id: &str| store.boite_d_un_noeud(tableau, id).ok();
    let arrets = (store.membranes_arretees(tableau).into_iter())
        .filter_map(|a| {
            let murs = (a.murs.iter()).filter_map(|m| Some((m.clone(), boite(m)?)));
            Some((boite(&a.membrane)?, murs.collect()))
        })
        .collect();
    ui.arrets = Some(Vus {
        version: store.version,
        tableau: tableau.clone(),
        arrets,
    });
}

/// **Pose les avertissements** sur la vue du tableau actif.
pub fn placer(store: &Store, ui: &UiState, typo: &Typography) -> Vec<Avertissement> {
    let (Some(vus), Some(board)) = (ui.arrets.as_ref(), store.active_board()) else {
        return Vec::new();
    };
    let vp = board.viewport;
    let ecran = |r: Rect| {
        let (x, y) = crate::canvas::world_to_screen(r.left, r.top, &vp);
        let k = vp.scale;
        (
            x as f32,
            y as f32,
            (r.width * k) as f32,
            (r.height * k) as f32,
        )
    };
    let s = ui.scale();
    let (l, h) = typo.measure_text(LIBELLE, CORPS * s, Face::Bold);
    let (lp, hp) = (l + 2.0 * REMBOURRAGE * s, h + REMBOURRAGE * s);
    (vus.arrets.iter())
        .filter_map(|(membrane, murs)| {
            let (x, y, w, hm) = ecran(*membrane);
            let a = ANNEAU * s;
            Some(Avertissement {
                etiquette: (x + w - lp, y + hm + SOUS * s, lp, hp),
                mur: murs.first()?.0.clone(),
                anneaux: (murs.iter())
                    .map(|(_, r)| {
                        let (mx, my, mw, mh) = ecran(*r);
                        (mx - a, my - a, mw + 2.0 * a, mh + 2.0 * a)
                    })
                    .collect(),
            })
        })
        .collect()
}

fn dans(&(x, y, l, h): &Boite, (px, py): (f32, f32)) -> bool {
    px >= x && px < x + l && py >= y && py < y + h
}

/// **Un clic sur une étiquette** : la photo qui arrête son étirée, vers laquelle voler.
pub fn clic(p: (f32, f32), store: &Store, ui: &UiState, typo: &Typography) -> Option<String> {
    (placer(store, ui, typo).into_iter())
        .find(|a| dans(&a.etiquette, p))
        .map(|a| a.mur)
}

/// **Dessine les avertissements** : l'anneau de chaque mur, l'étiquette sous son étirée — au jaune
/// d'emphase, l'unique accent (`docs/style.md` : « alerte douce »), jamais en fond : l'étiquette est
/// une surface de la chrome, bordée et écrite en jaune (le chef, 10/12 19 h 44).
pub fn dessiner(pixmap: &mut PixmapMut, store: &Store, ui: &UiState, kit: (&Typography, &Theme)) {
    let (typo, theme) = kit;
    let s = ui.scale();
    let mut jaune = Paint::default();
    jaune.set_color(theme.accent_primary);
    let trait_ = Stroke {
        width: TRAIT * s,
        ..Default::default()
    };
    for a in placer(store, ui, typo) {
        for &(x, y, l, h) in &a.anneaux {
            if let Some(r) = tiny_skia::Rect::from_xywh(x, y, l, h) {
                let chemin = PathBuilder::from_rect(r);
                pixmap.stroke_path(&chemin, &jaune, &trait_, Transform::identity(), None);
            }
        }
        let (x, y, l, h) = a.etiquette;
        if let Some(r) = tiny_skia::Rect::from_xywh(x, y, l, h) {
            // Le bord, net sur la grille des pixels : le jaune entier, puis le fond un trait dedans.
            crate::renderer::scale::fill_crisp(pixmap, r, theme.accent_primary);
            if let Some(dedans) = tiny_skia::Rect::from_xywh(x + s, y + s, l - 2.0 * s, h - 2.0 * s)
            {
                crate::renderer::scale::fill_crisp(pixmap, dedans, theme.bg_panel);
            }
        }
        let style = TextStyle {
            size: CORPS * s,
            color: theme.accent_primary,
            face: Face::Bold,
        };
        let texte = (x + REMBOURRAGE * s, y + REMBOURRAGE * s / 2.0);
        typo.draw_text(pixmap, LIBELLE, texte.0, texte.1, style);
    }
}

#[cfg(test)]
#[path = "arret_tests.rs"]
mod tests;
