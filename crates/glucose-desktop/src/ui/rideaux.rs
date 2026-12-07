//! **Les languettes des rideaux** (RIDEAU-2, fiche 277) : en focus sur une membrane, une languette
//! par rideau au bord droit de l'écran, à la couleur de son propriétaire, puis « + » qui en crée
//! un ; dans un rideau, une seule, qui ramène à sa membrane. Le bord droit est celui des rideaux
//! dans Glucose Tauri (languettes de 30 px, fiche 07 § 6) ; le rail tient le bord gauche.
//!
//! L'application dit ce qui se montre ([`Rideaux`]) ; ce module en tire la place des languettes,
//! les dessine dans un tampon tenu par son cache, comme le rail, et répond au clic.

use super::{UiAction, UiState};
use crate::renderer::parse_hex_rgb;
use crate::renderer::scale::fill_crisp;
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use glucose_core::report::Melange;
use glucose_core::store::Store;
use tiny_skia::{Color, Pixmap, PixmapMut, Rect};

/// Une languette : sa largeur, sa hauteur, l'écart entre deux (points d'interface).
const LANGUETTE: (f32, f32, f32) = (28.0, 96.0, 8.0);
/// Le liseré à la couleur du propriétaire, du côté de l'écran.
const LISERE: f32 = 3.0;
/// La taille du signe dans la languette.
const SIGNE: f32 = 16.0;

/// La couleur du propriétaire d'un rideau, quand elle se lit.
pub type Couleur = Option<(u8, u8, u8)>;

/// **Ce qu'une languette fait** quand on clique dessus.
#[derive(Debug, Clone, PartialEq)]
pub enum Geste {
    /// Ouvrir ce rideau (l'identifiant de son tableau).
    Ouvrir(String),
    /// Créer un rideau à la membrane du focus.
    Creer,
    /// Revenir du rideau à sa membrane.
    Revenir,
}

/// **Ce qui se montre**, décidé par l'application à chaque changement de focus ou de tableau.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rideaux {
    /// Chaque languette, de haut en bas : son geste et la couleur de son propriétaire.
    pub languettes: Vec<(Geste, Couleur)>,
}

impl Rideaux {
    /// En focus sur une membrane : ses rideaux, puis « + ».
    pub fn d_une_membrane(rideaux: Vec<(String, Couleur)>) -> Self {
        let mut languettes: Vec<_> = (rideaux.into_iter())
            .map(|(tableau, c)| (Geste::Ouvrir(tableau), c))
            .collect();
        languettes.push((Geste::Creer, None));
        Self { languettes }
    }

    /// Dans un rideau : le retour à sa membrane.
    pub fn d_un_rideau() -> Self {
        Self {
            languettes: vec![(Geste::Revenir, None)],
        }
    }
}

/// Ce qui a décidé les languettes : le tableau actif, la membrane du focus, la version du document.
pub(super) type Vu = (Option<String>, Option<String>, u64);

/// **Décide les languettes** — seulement quand le tableau, le focus ou le document changent : dans
/// un rideau, le retour ; en focus sur une membrane, ses rideaux et « + » ; sinon rien.
pub fn decider(ui: &mut UiState, store: &Store, membrane: Option<&str>) {
    let actif = store.active_board().map(|b| b.id.clone());
    let vu = (actif, membrane.map(str::to_string), store.version);
    if ui.rideaux_vus.as_ref() == Some(&vu) {
        return;
    }
    let montre = match (vu.0.as_deref(), membrane) {
        (Some(t), _) if store.membrane_du_rideau(t).is_some() => Some(Rideaux::d_un_rideau()),
        (_, Some(m)) => Some(Rideaux::d_une_membrane(
            (store.rideaux_de(m).iter())
                .filter_map(|c| Some((c.board_id.clone()?, parse_hex_rgb(&c.owner_color))))
                .collect(),
        )),
        _ => None,
    };
    ui.rideaux_vus = Some(vu);
    ui.rideaux = montre;
}

pub type Boite = (f32, f32, f32, f32);

/// **La place de chaque languette** : collées au bord droit, centrées dans la hauteur du canevas.
pub fn places(ui: &UiState, (largeur, hauteur): (f32, f32)) -> Vec<Boite> {
    let Some(r) = ui.rideaux.as_ref() else {
        return Vec::new();
    };
    let s = ui.scale();
    let (w, h, ecart) = (LANGUETTE.0 * s, LANGUETTE.1 * s, LANGUETTE.2 * s);
    let n = r.languettes.len() as f32;
    let haut = ui.header_height();
    let total = n * h + (n - 1.0).max(0.0) * ecart;
    let y0 = haut + ((hauteur - haut - total) / 2.0).max(0.0);
    let x = largeur - w;
    (0..r.languettes.len())
        .map(|i| (x, y0 + i as f32 * (h + ecart), w, h))
        .collect()
}

/// **Un clic sur une languette** : `None` s'il n'y est pas — le clic continue sa descente.
pub fn clic((x, y): (f32, f32), ecran: (f32, f32), ui: &UiState) -> Option<UiAction> {
    let r = ui.rideaux.as_ref()?;
    let i = (places(ui, ecran).iter())
        .position(|&(bx, by, bw, bh)| x >= bx && x < bx + bw && y >= by && y < by + bh)?;
    Some(match &r.languettes[i].0 {
        Geste::Ouvrir(tableau) => UiAction::OuvrirLeRideau(tableau.clone()),
        Geste::Creer => UiAction::CreerUnRideau,
        Geste::Revenir => UiAction::RevenirALaMembrane,
    })
}

/// Ce dont le dessin dépend : les languettes, leurs places, l'échelle et le thème.
type Cle = (Rideaux, Vec<[u32; 4]>, u32, u64);

/// Les languettes déjà dessinées, et ce qui l'a décidé.
pub struct RideauxCache {
    /// Partagé avec la carte, qui le lit sans copie quand il change (CHROME-1).
    pub(super) pixmap: std::rc::Rc<Pixmap>,
    cle: Cle,
    origine: (f32, f32),
    pub(super) dessins: u64,
}

/// **Tient les languettes à jour**, depuis leur cache si rien n'a changé.
pub(super) fn tenir(ui: &mut UiState, typo: &Typography, theme: &Theme, ecran: (f32, f32)) {
    let Some(r) = ui.rideaux.clone() else {
        return;
    };
    let boites = places(ui, ecran);
    let (Some(&premiere), Some(&derniere)) = (boites.first(), boites.last()) else {
        return;
    };
    let s = ui.scale();
    let cle = (
        r.clone(),
        boites
            .iter()
            .map(|b| [b.0, b.1, b.2, b.3].map(f32::to_bits))
            .collect(),
        s.to_bits(),
        theme.empreinte(),
    );
    if ui.rideaux_cache.as_ref().is_some_and(|c| c.cle == cle) {
        return;
    }
    let origine = (premiere.0, premiere.1);
    let taille = (
        premiere.2.ceil() as u32,
        (derniere.1 + derniere.3 - origine.1).ceil() as u32,
    );
    let Some(mut tampon) = Pixmap::new(taille.0.max(1), taille.1.max(1)) else {
        return;
    };
    for ((geste, couleur), b) in r.languettes.iter().zip(&boites) {
        let boite = (b.0 - origine.0, b.1 - origine.1, b.2, b.3);
        dessiner(
            &mut tampon.as_mut(),
            boite,
            (geste, *couleur),
            (typo, theme),
            s,
        );
    }
    let dessins = ui.rideaux_cache.as_ref().map_or(0, |c| c.dessins) + 1;
    ui.rideaux_cache = Some(RideauxCache {
        pixmap: std::rc::Rc::new(tampon),
        cle,
        origine,
        dessins,
    });
}

/// **Ce que les languettes donnent à poser**, quand elles sont là.
pub(super) fn morceau(ui: &UiState) -> Option<super::chrome::Morceau<'_>> {
    ui.rideaux.as_ref()?;
    let cache = ui.rideaux_cache.as_ref()?;
    Some(super::chrome::Morceau::Tampon {
        nom: "rideaux",
        dessins: cache.dessins,
        pixmap: &cache.pixmap,
        origine: cache.origine,
        melange: Melange::Composer,
    })
}

/// Une languette : le fond de la bande, un filet, le liseré du propriétaire côté écran, et son
/// signe — « ‹ » tire le rideau, « + » en crée un, « › » le rend.
fn dessiner(
    tampon: &mut PixmapMut,
    (x, y, w, h): Boite,
    (geste, couleur): (&Geste, Couleur),
    (typo, theme): (&Typography, &Theme),
    s: f32,
) {
    if let Some(r) = Rect::from_xywh(x, y, w, h) {
        fill_crisp(tampon, r, theme.bg_header);
    }
    if let Some(r) = Rect::from_xywh(x, y, s.max(1.0), h) {
        fill_crisp(tampon, r, theme.border_subtle);
    }
    if let (Some((cr, cg, cb)), Some(r)) = (couleur, Rect::from_xywh(x, y, LISERE * s, h)) {
        fill_crisp(tampon, r, Color::from_rgba8(cr, cg, cb, 255));
    }
    let signe = match geste {
        Geste::Ouvrir(_) => "‹",
        Geste::Creer => "+",
        Geste::Revenir => "›",
    };
    let style = TextStyle {
        size: SIGNE * s,
        color: theme.text_primary,
        face: Face::Regular,
    };
    let (lw, lh) = typo.measure_text(signe, style.size, style.face);
    typo.draw_text(tampon, signe, x + (w - lw) / 2.0, y + (h - lh) / 2.0, style);
}

#[cfg(test)]
mod tests;
