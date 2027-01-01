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
use glucose_core::geometry::Rect as MondeRect;
use glucose_core::store::Store;
use tiny_skia::{Pixmap, Rect};

mod fond;
pub mod presence;
pub mod taille;

/// **La minicarte, telle qu'elle est réglée** : sa taille, et quand elle se montre.
#[derive(Default)]
pub struct Reglee {
    pub taille: taille::Taille,
    pub presence: presence::Presence,
}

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
/// # La carte ne bouge pas quand on se déplace (MINICARTE-1, 🐞 232)
///
/// Son cadrage est celui **du contenu seul** : ni le pan, ni le zoom n'y entrent, donc ni dans la
/// clé, et chaque marque reste au même pixel. Jusqu'au 22/12 il englobait aussi la vue, pour montrer
/// où l'on est loin du document : dès qu'elle dépassait du contenu, toute la carte changeait
/// d'échelle à chaque image, et l'étirer en mouvement (🐞 113) lissait le saut sans l'ôter.
/// Où l'on est, le rectangle de la vue le dit seul, coupé au bord ([`cadre_de_la_vue`]).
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
    /// **Le contenu**, sur un fond transparent : il change sans que le cadre reparte (🐞 184).
    contenu: std::rc::Rc<Pixmap>,
    key: MinimapKey,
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
    tableau: String,
    /// La taille de la vignette en pixels entiers — elle change avec l'échelle de l'interface.
    size: (u32, u32),
    /// **Le thème** (THEME-2, fiche 221) : ses couleurs changées refont le fond d'elles-mêmes.
    theme: u64,
    /// **Les couleurs des textes** (🐞 114) : une famille qui change de teinte refait le fond.
    sens: u64,
    /// **La membrane où l'on est entré** (🐞 229) : une minimisée s'y montre à sa taille vraie.
    focus: Option<String>,
    /// **Le mot allumé** (ALLUME-1), par son numéro : la carte montre où sont les siens.
    allumes: Option<u64>,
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

/// **`contenu` au milieu de `interieur`** (la vignette moins ses marges) : ce que la carte montre du
/// monde, qui la remplit, et l'échelle qui y fait tenir le contenu en entier.
fn cadrer(contenu: MondeRect, interieur: (f32, f32)) -> (MondeRect, f32) {
    let (l, h) = (contenu.width + 2.0 * MARGE, contenu.height + 2.0 * MARGE);
    let (il, ih) = (f64::from(interieur.0), f64::from(interieur.1));
    let k = (il / l).min(ih / h);
    let (large, haut) = (il / k, ih / k);
    let gauche = contenu.left - (large - contenu.width) / 2.0;
    let dessus = contenu.top - (haut - contenu.height) / 2.0;
    (MondeRect::new(gauche, dessus, large, haut), k as f32)
}

/// Le bord entre la minimap et le coin de l'écran, en points (fiche 06 § 9 : `bottom: 12px`,
/// `right: 12px`) — et celui qu'une barre du bas garde avec les côtés ([`super::bas`]).
pub const BORD: f32 = 12.0;

/// **L'emprise de la minimap** `(x, y, largeur, hauteur)` : la taille choisie ([`taille::cotes`]),
/// calée au coin bas-droit de ce que le système laisse voir ([`super::UiState::ecran_visible`]). La
/// minimap s'y dessine, et les barres du bas l'évitent ([`super::bas::poser`]) : une seule géométrie.
/// Rien quand le clavier du téléphone tient le bas, ni quand elle ne fait que passer : les barres
/// sauteraient au-dessus d'elle, puis redescendraient, à chaque mouvement de la vue.
pub fn emprise(visible: Visible, s: f32) -> Option<(f32, f32, f32, f32)> {
    (visible.minicarte_tient && !visible.clavier).then(|| au_repos(visible, s))
}

/// Sa place dans son coin, quand rien ne l'en écarte.
fn au_repos(visible: Visible, s: f32) -> (f32, f32, f32, f32) {
    let (w, h) = taille::cotes(visible, s);
    let y = visible.h - visible.au_dessus - h - BORD * s + visible.coin_libre;
    (visible.w - w - BORD * s, y, w, h)
}

/// **Là où elle se voit à cette image**, et là où le doigt la trouve : dans son coin, ou au-dessus de ce
/// qui le tient quand elle ne fait que passer ([`presence`]). Rien quand elle est partie.
pub fn place(visible: Visible, s: f32) -> Option<(f32, f32, f32, f32)> {
    let (x, y, w, h) = au_repos(visible, s);
    let monte = visible.minicarte_dessous?.round();
    (visible.minicarte_opacite > 0.0 && !visible.clavier).then_some((x, y - monte, w, h))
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
    let (mm_x, mm_y, mm_w, mm_h) = place(visible, s)?;
    let header_h = TOTAL_HEADER_HEIGHT * s;

    let vp = &board.viewport;
    let vp_w = screen_w as f64 / vp.scale;
    let vp_h = (screen_h as f64 - header_h as f64) / vp.scale;
    let cam_left = -vp.x / vp.scale;
    let cam_top = -vp.y / vp.scale;

    // **Le contenu seul fait la carte** (MINICARTE-1) : ses bornes sont une question qu'on pose au
    // document. Un tableau vide n'en a pas : la vue en tient lieu, et il n'y a rien à voir bouger.
    let contenu = (store.bornes_vues(&board.id))
        .unwrap_or_else(|| MondeRect::new(cam_left, cam_top, vp_w, vp_h));

    // Garde-fou : un viewport corrompu (échelle nulle, NaN) laisserait des coordonnées infinies ou
    // NaN transmises au rasterizer. On renonce alors à la minimap plutôt que de dessiner du bruit.
    let (c, v) = (contenu, [cam_left, cam_top, vp_w, vp_h]);
    let finite = [c.left, c.top, c.width, c.height].into_iter().chain(v);
    if finite.into_iter().any(|v| !v.is_finite()) {
        return None;
    }
    let interieur = (mm_w - 12.0 * s, mm_h - 12.0 * s);
    let (montre, minimap_scale) = cadrer(contenu, interieur);

    Some(MinimapBounds {
        mm_x,
        mm_y,
        mm_w,
        mm_h,
        min_x: montre.left,
        min_y: montre.top,
        max_x: montre.right(),
        max_y: montre.bottom(),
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
    let cle = MinimapKey {
        version: store.version,
        tableau: store.active_board()?.id.clone(),
        size: (mb.mm_w.ceil() as u32, mb.mm_h.ceil() as u32),
        theme: theme.empreinte(),
        sens: sens.revision(),
        focus: store.focus.clone(),
        allumes: store.allumes().map(|a| a.numero()),
    };
    if cache.as_ref().is_none_or(|c| c.key != cle) {
        let fond = fond::dessine_fond(store, (theme, sens), &mb, s);
        let ancien = cache.take();
        *cache = fond.map(|neuf| renouveler(ancien, neuf, cle));
        let dessins = cache.as_ref().map_or(0, |c| c.dessins);
        crate::perf::compteur("minimap_dessins", dessins as f64);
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
) -> MinimapCache {
    use std::rc::Rc;
    // Le même tampon s'il a les mêmes pixels ; sinon le neuf, et un dessin de plus.
    let garde = |vieux: Option<(&Rc<Pixmap>, u64)>, neuf: Pixmap| match vieux {
        Some((v, n)) if v.width() == neuf.width() && v.data() == neuf.data() => (Rc::clone(v), n),
        v => (Rc::new(neuf), v.map_or(0, |(_, n)| n) + 1),
    };
    let a = ancien.as_ref();
    let (cadre, dessins_du_cadre) = garde(a.map(|c| (&c.cadre, c.dessins_du_cadre)), cadre);
    let (contenu, dessins) = garde(a.map(|c| (&c.contenu, c.dessins)), contenu);
    MinimapCache {
        cadre,
        contenu,
        key,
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
    for m in morceaux(cache, theme, (&mb, scale, visible.minicarte_opacite))
        .into_iter()
        .flatten()
    {
        m.poser(pixmap);
    }
}

/// **Ce que la minimap donne à poser** : son cadre, son contenu, puis le rectangle de la vue
/// par-dessus.
///
/// Par REPORT-1, comme les panneaux du dock : les deux tampons se posent à une position entière,
/// exactement le cas où le chemin exact s'applique.
pub(super) fn morceaux<'a>(
    cache: &'a Option<MinimapCache>,
    theme: &Theme,
    (mb, scale, opacite): (&MinimapBounds, f32, f32),
) -> [Option<super::chrome::Morceau<'a>>; 3] {
    let s = crate::theme::clamp_ui_scale(scale);
    let tampon = |nom, dessins, pixmap| super::chrome::Morceau::Tampon {
        nom,
        dessins,
        pixmap,
        origine: (mb.mm_x, mb.mm_y),
        melange: glucose_core::report::Melange::Composer,
        opacite,
    };
    let c = cache.as_ref();
    let cadre = c.map(|c| tampon("minimap", c.dessins_du_cadre, &c.cadre));
    let contenu = c.map(|c| tampon("minimap-contenu", c.dessins, &c.contenu));
    let mut filets = cadre_de_la_vue(theme, mb, s);
    for f in &mut filets {
        f.couleur.apply_opacity(opacite);
    }
    let vue = super::chrome::Morceau::Cadre(filets);
    [cadre, contenu, Some(vue)]
}

/// **Le rectangle de la vue**, en quatre filets et un voile, sur la grille de pixels
/// (CHROME-1).
///
/// **Coupé au bord de la carte** (MINICARTE-1) : ce qui en sort s'arrête à son trait. Une vue plus
/// grande que tout le contenu fait donc le tour de la carte ; une vue toute dehors s'y réduit à une
/// marque pleine, du côté où elle est.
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
    let e = s.round().max(1.0);
    // Sur un axe : où le trait commence et finit, et si la vue est tout entière dehors.
    let axe = |bord: f32, taille: f32, depuis: f64, etendue: f64| {
        let debut = f64::from(bord + pad) + depuis * f64::from(mb.scale);
        let fin = debut + etendue * f64::from(mb.scale);
        // Le milieu d'un trait collé, dedans, à la bordure de la carte.
        let (min, max) = (bord + 1.5 * e, bord + taille - 1.5 * e);
        let coupe = |v: f64| v.clamp(f64::from(min), f64::from(max)) as f32;
        let a = coupe(debut).min(max - 4.0 * s);
        let b = coupe(fin).max(a + 4.0 * s);
        let dehors = fin < f64::from(min) || debut > f64::from(max);
        ((a - e / 2.0).round(), (b + e / 2.0).round(), dehors)
    };
    let (g, d, a_cote) = axe(mb.mm_x, mb.mm_w, mb.cam_left - mb.min_x, mb.vp_w);
    let (h, b, au_dela) = axe(mb.mm_y, mb.mm_h, mb.cam_top - mb.min_y, mb.vp_h);
    let trait_ = |rect| (rect, theme.minimap_viewport);
    let boites = if a_cote || au_dela || d - g <= 2.0 * e || b - h <= 2.0 * e {
        // Dehors, ou trop petit pour avoir un intérieur : le trait couvre tout.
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
