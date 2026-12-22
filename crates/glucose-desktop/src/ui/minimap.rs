//! La minimap : la carte du document en bas à droite, et ce qu'on y clique.
//!
//! # Deux dessins, et un seul est cher
//!
//! Le **fond** — le cadre, les nœuds, les dossiers — ne dépend que du document et du cadrage
//! de la carte : il est gardé d'une image à l'autre ([`MinimapCache`]). Le **rectangle de
//! caméra**, lui, bouge à chaque déplacement, mais c'est un rectangle, pas un par nœud.
//!
//! Avant ce partage, la minimap dessinait un rectangle par nœud à chaque image : 5,1 ms sur
//! les 9,4 d'une image à dix mille nœuds, pour redessiner à l'identique ce qui était déjà là.

use super::visible::Visible;
use super::TOTAL_HEADER_HEIGHT;
use crate::renderer::sens::SensDesTextes;
use crate::theme::Theme;
use glucose_core::store::Store;
use tiny_skia::{Pixmap, Rect};

mod fond;
pub mod taille;

/// Le fond de la minimap, gardé d'une image à l'autre.
///
/// # Pourquoi
///
/// La minimap dessinait **un rectangle par nœud du tableau, à chaque image**, dans une vignette
/// de 180 × 120 pixels où la plupart tombent les uns sur les autres. Le banc a chiffré ce que
/// cela coûte : **5,1 ms sur les 9,4 d'une image** à dix mille nœuds, soit plus de la moitié du
/// budget, pour redessiner à l'identique ce qui était déjà là.
///
/// Or ce fond ne dépend que de deux choses : le document, et le cadrage de la carte. Le
/// rectangle de caméra, lui, bouge à chaque déplacement — mais c'est **un** rectangle, et il se
/// dessine par-dessus.
///
/// # Pourquoi la clé tient malgré le pan et le zoom
///
/// Le cadrage de la minimap englobe le contenu **et** la caméra : c'est ce qui permet de voir
/// où l'on est quand on s'éloigne du document. Jusqu'au 15/12, la clé en dépendait : chaque pas
/// de zoom qui faisait déborder la vue du document refaisait tout le fond, et chaque marque se
/// réarrondissait au pixel à sa façon — au téléphone, des sauts (🐞 113). Désormais la carte fait
/// comme le canevas (NETTETE-1, REPOS-4) : **en mouvement, elle étire son dernier dessin**, posé
/// au cadrage d'aujourd'hui ([`pose_du_contenu`]) ; **au repos, elle se redessine nette**, une
/// fois. Le repos se lit sans horloge : le cadrage n'a pas bougé depuis l'image d'avant. Ni le pan,
/// ni le zoom n'entrent dans la clé.
///
/// # Ce que la composition coûte vraiment, et qui n'était pas ce que je croyais
///
/// « Source par-dessus » est associatif **en réels** : composer le fond puis la scène donne le
/// même résultat que tout composer d'un coup. Il ne l'est pas **en entiers de huit bits**, où
/// chaque étape arrondit. Passer par un pixmap intermédiaire ajoute donc un arrondi, et l'écart
/// atteint un niveau de quantification sur les pixels semi-transparents.
///
/// L'empreinte de la scène témoin a changé pour cette raison, et la capture a été regardée :
/// la minimap y est identique à l'œil. Un niveau sur 255 est en dessous de ce qu'un écran
/// distingue — mais il fallait le mesurer, pas le supposer, et surtout pas écrire « au bit
/// près » comme je l'avais fait.
pub struct MinimapCache {
    /// Le cadre : son fond plein et sa bordure. Partagé avec la carte, qui le lit sans copie quand
    /// le fond change (CHROME-1).
    cadre: std::rc::Rc<Pixmap>,
    /// **Le contenu**, sur un fond transparent, dessiné au cadrage [`Self::cadrage`] (🐞 113).
    contenu: std::rc::Rc<Pixmap>,
    key: MinimapKey,
    /// Le cadrage où le contenu a été dessiné : celui de la carte au dernier repos.
    cadrage: Cadrage,
    /// Le cadrage de la carte à l'image d'avant : le même deux fois de suite, c'est le repos.
    derniere_vue: Cadrage,
    /// Combien de fois le contenu a **réellement** changé : ce qui dit à la carte graphique de le
    /// reprendre, et aux épreuves qu'il ne se refait pas pour rien.
    pub(super) dessins: u64,
    /// De même pour le cadre, qui a le sien (🐞 184) : il ne change qu'avec la taille ou le thème.
    pub(super) dessins_du_cadre: u64,
}

/// Ce qui, s'il change, oblige à refaire le fond de la minimap.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MinimapKey {
    /// La version du document : toute modification la fait avancer.
    version: u64,
    /// La taille de la vignette en pixels entiers — elle change avec l'échelle de l'interface.
    size: (u32, u32),
    /// **Le thème** (THEME-2, fiche 221) : ses couleurs changées refont le fond d'elles-mêmes.
    theme: u64,
    /// **Les couleurs des textes** (🐞 114) : une famille qui change de teinte refait le fond.
    sens: u64,
    /// **La membrane où l'on est entré** (🐞 229) : une minimisée s'y montre à sa taille vraie.
    focus: Option<String>,
}

/// Le mot d'accueil, posé par l'application au démarrage — pas par le constructeur.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct MinimapBounds {
    pub mm_x: f32,
    pub mm_y: f32,
    pub mm_w: f32,
    pub mm_h: f32,
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
    pub span_x: f64,
    pub span_y: f64,
    pub scale: f32,
    pub cam_left: f64,
    pub cam_top: f64,
    pub vp_w: f64,
    pub vp_h: f64,
}

/// **Un cadrage de la carte** : le point du monde qui tombe au coin intérieur de la vignette (sa
/// marge passée), et combien de pixels vaut une unité du monde.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cadrage {
    pub min_x: f64,
    pub min_y: f64,
    pub scale: f32,
}

impl Cadrage {
    /// Le cadrage de la carte `mb`.
    pub fn de(mb: &MinimapBounds) -> Self {
        Self {
            min_x: mb.min_x,
            min_y: mb.min_y,
            scale: mb.scale,
        }
    }
}

/// La marge autour de ce que la carte cadre, en unités du monde.
const MARGE: f64 = 200.0;

/// **Le cadrage de `(min_x, min_y, max_x, max_y)` dans `interieur`** (la vignette moins ses
/// marges) : ses étendues, et l'échelle qui le fait tenir en entier.
fn cadrer(
    (min_x, min_y, max_x, max_y): (f64, f64, f64, f64),
    interieur: (f32, f32),
) -> (f64, f64, f32) {
    let span_x = (max_x - min_x).max(1.0);
    let span_y = (max_y - min_y).max(1.0);
    let scale = (interieur.0 / span_x as f32).min(interieur.1 / span_y as f32);
    (span_x, span_y, scale)
}

/// Le bord entre la minimap et le coin de l'écran, en points (fiche 06 § 9 : `bottom: 12px`,
/// `right: 12px`) — et celui qu'une barre du bas garde avec les côtés ([`super::bas`]).
pub const BORD: f32 = 12.0;

/// **L'emprise de la minimap** `(x, y, largeur, hauteur)` : la taille choisie ([`taille::cotes`]),
/// calée au coin bas-droit de ce que le système laisse voir ([`super::UiState::ecran_visible`]). La
/// minimap s'y dessine, et les barres du bas l'évitent ([`super::bas::poser`]) : une seule géométrie.
pub fn emprise(visible: Visible, s: f32) -> (f32, f32, f32, f32) {
    let (w, h) = taille::cotes(visible, s);
    (visible.w - w - BORD * s, visible.h - h - BORD * s, w, h)
}

/// `visible` : ce que le système laisse voir (BORD-1) — la minimap s'accroche à son coin ; le
/// cadre de la caméra, lui, se mesure sur l'écran entier.
pub fn layout_minimap(
    store: &Store,
    screen_w: f32,
    screen_h: f32,
    scale: f32,
    visible: Visible,
) -> Option<MinimapBounds> {
    let board = store.active_board()?;
    let s = crate::theme::clamp_ui_scale(scale);
    let (mm_x, mm_y, mm_w, mm_h) = emprise(visible, s);
    let header_h = TOTAL_HEADER_HEIGHT * s;

    // Les bornes du contenu sont une question qu'on pose au document ; la minimap n'a pas à
    // les recalculer avec ses propres tailles. Un tableau vide n'en a pas : la caméra seule
    // fait alors la carte.
    let contenu = store.bornes_vues(&board.id);
    let (min_x, min_y, max_x, max_y) = match contenu {
        Some(r) => (r.left, r.top, r.right(), r.bottom()),
        None => (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ),
    };

    let vp = &board.viewport;
    let vp_w = screen_w as f64 / vp.scale;
    let vp_h = (screen_h as f64 - header_h as f64) / vp.scale;
    let cam_left = -vp.x / vp.scale;
    let cam_top = -vp.y / vp.scale;

    // La vue entre dans le cadrage : la carte montre où l'on est, même loin du document.
    let min_x = min_x.min(cam_left) - MARGE;
    let min_y = min_y.min(cam_top) - MARGE;
    let max_x = max_x.max(cam_left + vp_w) + MARGE;
    let max_y = max_y.max(cam_top + vp_h) + MARGE;

    // Garde-fou : un viewport corrompu (échelle nulle, NaN) ou un board vide
    // laisserait des bornes infinies, puis des coordonnées NaN transmises au
    // rasterizer. On renonce alors à la minimap plutôt que de dessiner du bruit.
    let finite = [min_x, min_y, max_x, max_y, cam_left, cam_top, vp_w, vp_h];
    if finite.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let interieur = (mm_w - 12.0 * s, mm_h - 12.0 * s);
    let (span_x, span_y, minimap_scale) = cadrer((min_x, min_y, max_x, max_y), interieur);

    Some(MinimapBounds {
        mm_x,
        mm_y,
        mm_w,
        mm_h,
        min_x,
        min_y,
        max_x,
        max_y,
        span_x,
        span_y,
        scale: minimap_scale,
        cam_left,
        cam_top,
        vp_w,
        vp_h,
    })
}

/// **Tient le fond de la minimap à jour**, et dit où elle se pose — ou rien quand il n'y a
/// pas de minimap. La poser revient à la voie qui l'emploie ([`super::chrome`]).
pub(super) fn tenir_la_minimap(
    store: &Store,
    (theme, sens): (&Theme, &SensDesTextes),
    (w, h): (f32, f32),
    (scale, visible): (f32, Visible),
    cache: &mut Option<MinimapCache>,
) -> Option<MinimapBounds> {
    let s = crate::theme::clamp_ui_scale(scale);
    let mb = layout_minimap(store, w, h, s, visible)?;
    store.active_board()?;
    let cle = MinimapKey {
        version: store.version,
        size: (mb.mm_w.ceil() as u32, mb.mm_h.ceil() as u32),
        theme: theme.empreinte(),
        sens: sens.revision(),
        focus: store.focus.clone(),
    };
    // **Garder le dessin** : le document est le même, et soit le cadrage aussi, soit il bouge
    // encore — il a changé depuis l'image d'avant. Au repos, un cadrage qui a changé se redessine.
    let vue = Cadrage::de(&mb);
    let garder = |c: &MinimapCache| c.key == cle && (c.cadrage == vue || c.derniere_vue != vue);
    match cache.as_mut() {
        Some(c) if garder(c) => c.derniere_vue = vue,
        _ => {
            let fond = fond::dessine_fond(store, (theme, sens), &mb, s);
            let ancien = cache.take();
            *cache = fond.map(|neuf| renouveler(ancien, neuf, cle, vue));
            let dessins = cache.as_ref().map_or(0, |c| c.dessins);
            crate::perf::compteur("minimap_dessins", dessins as f64);
        }
    }
    Some(mb)
}

/// **Le fond neuf, tampon par tampon** (🐞 184) : un tampon n'est annoncé neuf à la carte
/// graphique que si ses pixels ont changé. Le document avance à chaque lettre qui élargit sa
/// boîte, mais la vignette ne bouge que d'un pixel de temps en temps, et son cadre jamais. Avant,
/// les deux tampons partaient à chaque fois : deux textures refaites par frappe au téléphone.
/// La clé n'est plus une approximation de ce qui est dessiné (la version du document) : c'est le
/// dessin même.
fn renouveler(
    ancien: Option<MinimapCache>,
    (cadre, contenu): (Pixmap, Pixmap),
    key: MinimapKey,
    vue: Cadrage,
) -> MinimapCache {
    use std::rc::Rc;
    // Le même tampon s'il a les mêmes pixels ; sinon le neuf, et un dessin de plus.
    let garde = |vieux: Option<(&Rc<Pixmap>, u64)>, neuf: Pixmap| match vieux {
        Some((v, n)) if v.width() == neuf.width() && v.data() == neuf.data() => (Rc::clone(v), n),
        v => (Rc::new(neuf), v.map_or(0, |(_, n)| n) + 1),
    };
    let a = ancien.as_ref();
    let (cadre, dessins_du_cadre) = garde(a.map(|c| (&c.cadre, c.dessins_du_cadre)), cadre);
    // Même à un autre cadrage : des pixels égaux au dessin neuf sont le dessin neuf.
    let (contenu, dessins) = garde(a.map(|c| (&c.contenu, c.dessins)), contenu);
    MinimapCache {
        cadre,
        contenu,
        key,
        cadrage: vue,
        derniere_vue: vue,
        dessins,
        dessins_du_cadre,
    }
}

/// La minimap tenue puis posée, comme la voie processeur le fait — pour les épreuves.
#[cfg(test)]
pub fn render_minimap(
    pixmap: &mut tiny_skia::PixmapMut,
    store: &Store,
    (theme, sens): (&Theme, &SensDesTextes),
    (w, h): (f32, f32),
    (scale, visible): (f32, Visible),
    cache: &mut Option<MinimapCache>,
) {
    let Some(mb) = tenir_la_minimap(store, (theme, sens), (w, h), (scale, visible), cache) else {
        return;
    };
    for m in morceaux(cache, theme, (&mb, scale)).into_iter().flatten() {
        m.poser(pixmap);
    }
}

/// **Ce que la minimap donne à poser** : son cadre, son contenu, puis le rectangle de la vue
/// par-dessus.
///
/// Par REPORT-1, comme les panneaux du dock : le cadre est un tampon posé à une position
/// entière, exactement le cas où le chemin exact s'applique — le contenu aussi, au repos ; en
/// mouvement, il se pose étiré au cadrage d'aujourd'hui ([`pose_du_contenu`]).
pub(super) fn morceaux<'a>(
    cache: &'a Option<MinimapCache>,
    theme: &Theme,
    (mb, scale): (&MinimapBounds, f32),
) -> [Option<super::chrome::Morceau<'a>>; 3] {
    let s = crate::theme::clamp_ui_scale(scale);
    let tampon = |nom, dessins, pixmap, origine, echelle| super::chrome::Morceau::Tampon {
        nom,
        dessins,
        pixmap,
        origine,
        echelle,
        melange: glucose_core::report::Melange::Composer,
    };
    let cadre = cache.as_ref().map(|c| {
        tampon(
            "minimap",
            c.dessins_du_cadre,
            &c.cadre,
            (mb.mm_x, mb.mm_y),
            1.0,
        )
    });
    let contenu = cache.as_ref().map(|c| {
        let (k, (ox, oy)) = pose_du_contenu(mb, &c.cadrage, s);
        let origine = (mb.mm_x + ox, mb.mm_y + oy);
        tampon("minimap-contenu", c.dessins, &c.contenu, origine, k)
    });
    let vue = super::chrome::Morceau::Cadre(cadre_de_la_vue(theme, mb, s));
    [cadre, contenu, Some(vue)]
}

/// **Où le contenu, dessiné au cadrage `c`, tombe dans celui de la carte `mb`** : son échelle
/// et son décalage dans la vignette (🐞 113). Un point du monde `p` est en
/// `pad + (p − c.min) × c.scale` dans le tampon, et doit tomber en `pad + (p − min) × scale` dans
/// la vignette, là où le rectangle de la vue le place.
///
/// C'est **le seul calcul qu'une image de mouvement refait** : deux multiplications, au lieu d'un
/// dessin par nœud. Au repos, `c` est le cadrage de la carte : l'échelle vaut 1 et le décalage
/// 0, exactement — le tampon se pose pixel pour pixel.
pub(super) fn pose_du_contenu(mb: &MinimapBounds, c: &Cadrage, s: f32) -> (f32, (f32, f32)) {
    let pad = 6.0 * s;
    let k = mb.scale / c.scale;
    let decale = |de: f64, min: f64| pad * (1.0 - k) + (de - min) as f32 * mb.scale;
    (k, (decale(c.min_x, mb.min_x), decale(c.min_y, mb.min_y)))
}

impl MinimapCache {
    /// **Le contenu attend-il son dessin net ?** Il est étiré : la carte a bougé depuis. L'image
    /// d'arrêt le redessine (NETTETE-1 : une image qui n'est pas finie demande la suivante).
    pub fn etire(&self) -> bool {
        self.cadrage != self.derniere_vue
    }

    /// Le cadrage où le contenu a été dessiné.
    pub fn cadrage(&self) -> &Cadrage {
        &self.cadrage
    }
}

/// **Le rectangle de la vue**, en quatre filets et un voile, sur la grille de pixels
/// (CHROME-1).
///
/// Il bouge à chaque déplacement, donc il n'est jamais mis en cache — mais c'est **un**
/// rectangle, pas un par nœud. Et ce qui bouge à chaque image doit être un **nombre**, pas une
/// image : la carte le pose d'après ces boîtes, comme Chromium déplace une couche sans la
/// rastériser à nouveau ; le processeur remplit les mêmes. Une seule définition, donc les
/// mêmes pixels sur les deux voies.
///
/// **Ce que Glucose Tauri traçait** (`Minimap.tsx`) : un trait d'**un** point, blanc à 0,35,
/// centré sur le bord, puis un voile blanc à 0,04 dedans. Glucose Rust traçait 1,5 point et
/// avait perdu le voile (fiche 06 § 9 le notait « à vérifier »). Le trait garde un point,
/// ramené au pixel entier — au moins un ; sa toile de 180 × 120, agrandie par le navigateur, le
/// rendait flou, Glucose le pose net. Rien ne se recouvre : les couleurs sont translucides, et
/// un coin peint deux fois serait plus clair que le reste.
pub(super) fn cadre_de_la_vue(
    theme: &Theme,
    mb: &MinimapBounds,
    s: f32,
) -> Vec<crate::renderer::zone::Rectangle> {
    let pad = 6.0 * s;
    let cx = mb.mm_x + pad + ((mb.cam_left - mb.min_x) as f32 * mb.scale);
    let cy = mb.mm_y + pad + ((mb.cam_top - mb.min_y) as f32 * mb.scale);
    let cw = (mb.vp_w as f32 * mb.scale).max(4.0 * s);
    let ch = (mb.vp_h as f32 * mb.scale).max(4.0 * s);
    let e = s.round().max(1.0);
    let (g, h) = ((cx - e / 2.0).round(), (cy - e / 2.0).round());
    let (d, b) = ((cx + cw + e / 2.0).round(), (cy + ch + e / 2.0).round());
    let trait_ = |rect| (rect, theme.minimap_viewport);
    let boites = if d - g <= 2.0 * e || b - h <= 2.0 * e {
        // Trop petit pour avoir un intérieur : le trait couvre tout.
        vec![trait_(Rect::from_ltrb(g, h, d, b))]
    } else {
        vec![
            trait_(Rect::from_ltrb(g, h, d, h + e)),
            trait_(Rect::from_ltrb(g, b - e, d, b)),
            trait_(Rect::from_ltrb(g, h + e, g + e, b - e)),
            trait_(Rect::from_ltrb(d - e, h + e, d, b - e)),
            (
                Rect::from_ltrb(g + e, h + e, d - e, b - e),
                theme.minimap_viewport_fond,
            ),
        ]
    };
    boites
        .into_iter()
        .filter_map(|(rect, couleur)| {
            Some(crate::renderer::zone::Rectangle {
                rect: rect?,
                couleur,
            })
        })
        .collect()
}

/// Le point du monde que la minimap désigne sous `(x, y)`, ou rien si le curseur est ailleurs.
///
/// Extraite du traitement du clic parce qu'elle sert **deux fois** : à l'appui, et à chaque
/// mouvement tant que le bouton tient. Sans cela, suivre le curseur sur la minimap aurait
/// demandé de recopier la conversion — donc deux formules à tenir d'accord, et une minimap
/// qui viserait à côté le jour où l'une des deux bougerait.
pub fn point_minimap(
    store: &Store,
    x: f32,
    y: f32,
    (screen_w, screen_h): (f32, f32),
    (s, visible): (f32, Visible),
) -> Option<(f64, f64)> {
    let mb = layout_minimap(store, screen_w, screen_h, s, visible)?;
    let pad = 6.0 * s;
    if x < mb.mm_x || x > mb.mm_x + mb.mm_w || y < mb.mm_y || y > mb.mm_y + mb.mm_h {
        return None;
    }
    // **L'inverse exact du dessin** (🐞 123) : la carte place un point en `pad + (p − min) × scale`,
    // une seule échelle pour les deux axes. L'ancienne formule étirait chaque axe sur toute la
    // vignette : sur l'axe que l'échelle ne limite pas, le clic visait à côté.
    let monde = |v: f32, bord: f32, min: f64, max: f64| {
        (min + f64::from((v - bord - pad) / mb.scale)).clamp(min, max)
    };
    Some((
        monde(x, mb.mm_x, mb.min_x, mb.max_x),
        monde(y, mb.mm_y, mb.min_y, mb.max_y),
    ))
}

#[cfg(test)]
mod tests;
