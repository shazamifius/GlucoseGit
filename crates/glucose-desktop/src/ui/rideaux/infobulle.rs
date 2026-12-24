//! **Ce que dit une languette au survol** (🐞 85 : « les boutons du bord ne disent
//! pas ce qu'ils font ») : son nom, puis une phrase qui dit l'effet. Une bulle, à gauche de la
//! languette survolée, dessinée dans son propre tampon et tenue par son cache comme les languettes.

use super::{places, Geste, UiState};
use crate::params::Pointer;
use crate::renderer::scale::fill_crisp;
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use glucose_core::report::Melange;
use glucose_core::store::Ouverture;
use glucose_core::types::MembraneMode;
use tiny_skia::{Pixmap, Rect};

/// Le corps du nom et celui de la phrase, la marge, l'air entre les deux lignes et l'écart à la
/// languette (points d'interface). 14 et 13, de l'air entre les lignes : sans lui, la bulle
/// paraissait « écrasée » (🐞 104).
const NOM: f32 = 14.0;
const PHRASE: f32 = 13.0;
const MARGE: f32 = 10.0;
const ENTRE: f32 = 6.0;
const ECART: f32 = 8.0;

/// **Le nom d'un geste, et ce qu'il fait** — en toutes lettres, sans jargon.
pub fn dire(geste: &Geste, ouvert: Option<Ouverture>) -> (&'static str, &'static str) {
    match geste {
        Geste::Ouvrir(_) => (
            "Ouvrir le rideau",
            "l'autre espace de cette membrane vient prendre la place de l'écran",
        ),
        Geste::Creer => (
            "Nouveau rideau",
            "ton propre espace, à côté de cette membrane, sans toucher à son contenu",
        ),
        Geste::Revenir => (
            "Revenir à la membrane",
            "retour à la membrane que ce rideau accompagne",
        ),
        Geste::Ailleurs(_) => (
            "Repris sur un autre de tes appareils",
            "c'est là-bas que tu le retrouves ; un clic pour le reprendre ici",
        ),
        Geste::Partager => match ouvert {
            Some(Ouverture::Partage) => (
                "Rideau partagé",
                "tous ceux de ce canevas le voient et y écrivent ; un clic pour en décider",
            ),
            Some(Ouverture::Montre) => (
                "Rideau montré",
                "tous ceux de ce canevas le voient, toi seul y écris ; un clic pour en décider",
            ),
            _ => (
                "Rideau à toi seul",
                "les autres ne le voient pas ; un clic pour en décider",
            ),
        },
        Geste::Mode(MembraneMode::Minimized) => (
            "Minimiser",
            "le contenu rapetisse, la membrane garde sa taille",
        ),
        Geste::Mode(_) => (
            "Étirer",
            "la membrane s'étire pour contenir ce qu'elle porte, et pousse ses voisines",
        ),
    }
}

/// La languette sous le pointeur, s'il y en a une.
pub fn survolee(ui: &UiState, ecran: (f32, f32), pointer: Pointer) -> Option<usize> {
    let r = ui.rideaux.as_ref()?;
    places(ui, ecran)
        .iter()
        .take(r.languettes.len())
        .position(|&(x, y, w, h)| {
            pointer.x >= x && pointer.x < x + w && pointer.y >= y && pointer.y < y + h
        })
}

/// La bulle déjà dessinée, et ce qui l'a décidée.
pub struct InfobulleCache {
    pub(in crate::ui) pixmap: std::rc::Rc<Pixmap>,
    cle: (usize, String, u32, u64),
    origine: (f32, f32),
    pub(in crate::ui) dessins: u64,
}

/// **Tient la bulle à jour** : dessinée seulement quand la languette survolée change ; effacée
/// quand le pointeur la quitte.
pub(in crate::ui) fn tenir(
    ui: &mut UiState,
    typo: &Typography,
    theme: &Theme,
    (ecran, pointer): ((f32, f32), Pointer),
) {
    let Some(i) = survolee(ui, ecran, pointer) else {
        ui.infobulle_cache = None;
        return;
    };
    let Some(r) = ui.rideaux.as_ref() else {
        return;
    };
    let (nom, phrase) = dire(&r.languettes[i].0, r.ouvert);
    let s = ui.scale();
    let cle = (i, nom.to_string(), s.to_bits(), theme.empreinte());
    if ui.infobulle_cache.as_ref().is_some_and(|c| c.cle == cle) {
        return;
    }
    let Some(tampon) = peindre((nom, phrase), s, (typo, theme)) else {
        return;
    };
    let (w, h) = (tampon.width() as f32, tampon.height() as f32);
    // À gauche de la languette, centrée sur elle, sans sortir de l'écran.
    let (lx, ly, _, lh) = places(ui, ecran)[i];
    let x = (lx - ECART * s - w).max(0.0);
    let y = (ly + (lh - h) / 2.0).clamp(0.0, (ecran.1 - h).max(0.0));
    let dessins = ui.infobulle_cache.as_ref().map_or(0, |c| c.dessins) + 1;
    ui.infobulle_cache = Some(InfobulleCache {
        pixmap: std::rc::Rc::new(tampon),
        cle,
        origine: (x, y),
        dessins,
    });
}

/// **Peint une bulle** : un nom, et sous lui ce qu'il faut en savoir — s'il y a quelque chose à en dire.
pub(in crate::ui) fn peindre(
    (nom, phrase): (&str, &str),
    s: f32,
    (typo, theme): (&Typography, &Theme),
) -> Option<Pixmap> {
    let (lw_nom, h_nom) = typo.measure_text(nom, NOM * s, Face::Bold);
    let (lw_phrase, h_phrase) = match phrase {
        "" => (0.0, 0.0),
        _ => typo.measure_text(phrase, PHRASE * s, Face::Regular),
    };
    let largeur = lw_nom.max(lw_phrase) + 2.0 * MARGE * s;
    // Autant de marge en haut qu'en bas ; entre les deux lignes, leur air.
    let haut = MARGE * s * 0.75;
    let entre = if phrase.is_empty() { 0.0 } else { ENTRE * s };
    let hauteur = h_nom + entre + h_phrase + 2.0 * haut;
    let mut tampon = Pixmap::new(largeur.ceil() as u32, hauteur.ceil() as u32)?;
    let (w, h) = (largeur.ceil(), hauteur.ceil());
    if let Some(r) = Rect::from_xywh(0.0, 0.0, w, h) {
        fill_crisp(&mut tampon.as_mut(), r, theme.border_subtle);
    }
    let bord = s.max(1.0);
    if let Some(r) = Rect::from_xywh(bord, bord, w - 2.0 * bord, h - 2.0 * bord) {
        fill_crisp(&mut tampon.as_mut(), r, theme.bg_header);
    }
    let style = |taille: f32, face| TextStyle {
        size: taille * s,
        color: theme.text_primary,
        face,
    };
    let (x, vue) = (MARGE * s, &mut tampon.as_mut());
    typo.draw_text(vue, nom, x, haut, style(NOM, Face::Bold));
    let y = haut + h_nom + entre;
    typo.draw_text(vue, phrase, x, y, style(PHRASE, Face::Regular));
    Some(tampon)
}

/// **Ce que la bulle donne à poser**, quand une languette est survolée.
pub(in crate::ui) fn morceau(ui: &UiState) -> Option<crate::ui::chrome::Morceau<'_>> {
    let c = ui.infobulle_cache.as_ref()?;
    Some(crate::ui::chrome::Morceau::Tampon {
        nom: "infobulle-rideaux",
        dessins: c.dessins,
        pixmap: &c.pixmap,
        origine: c.origine,
        melange: Melange::Composer,
    })
}
