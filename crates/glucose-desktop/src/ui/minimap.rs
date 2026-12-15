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

use super::TOTAL_HEADER_HEIGHT;
use crate::renderer::sens::SensDesTextes;
use crate::theme::Theme;
use glucose_core::store::Store;
use glucose_core::types::Annotation;
use tiny_skia::{Color, Paint, PathBuilder, PixmapMut, Rect, Stroke, Transform};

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
/// # Pourquoi la clé tient malgré le pan
///
/// Le cadrage de la minimap englobe le contenu **et** la caméra : c'est ce qui permet de voir
/// où l'on est quand on s'éloigne du document. Tant qu'on travaille à l'intérieur du contenu —
/// le cas normal — la caméra ne change rien aux bornes, et la clé reste identique d'une image à
/// l'autre. Ce n'est qu'en sortant du document que le cadrage bouge, et le fond se refait alors
/// le temps du déplacement.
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
    /// Partagé avec la carte, qui le lit sans copie quand le fond change (CHROME-1).
    pixmap: std::rc::Rc<tiny_skia::Pixmap>,
    key: MinimapKey,
    /// Combien de fois le fond a été **réellement** dessiné : ce qui dit à la carte qu'il a
    /// changé, et aux épreuves qu'il ne se refait pas pour rien.
    pub(super) dessins: u64,
}

/// Ce qui, s'il change, oblige à refaire le fond de la minimap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MinimapKey {
    /// La version du document : toute modification la fait avancer.
    version: u64,
    /// La taille de la vignette en pixels entiers — elle change avec l'échelle de l'interface.
    size: (u32, u32),
    /// Les bornes du cadrage, en bits : deux `f64` égaux ont les mêmes bits, et c'est la seule
    /// comparaison qui ait un sens ici (on ne veut pas d'un seuil arbitraire).
    bounds: [u64; 4],
    /// **Le thème** (THEME-2, fiche 221) : ses couleurs changées refont le fond d'elles-mêmes.
    theme: u64,
    /// **Les couleurs des textes** (🐞 114) : une famille qui change de teinte refait le fond.
    sens: u64,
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

/// Le bord entre la minimap et le coin de l'écran, en points (fiche 06 § 9 : `bottom: 12px`,
/// `right: 12px`) — et celui qu'une barre du bas garde avec les côtés ([`super::bas`]).
pub const BORD: f32 = 12.0;

/// **L'emprise de la minimap** `(x, y, largeur, hauteur)` : 180 × 120 points, calés sur `coin`, le
/// coin bas-droit de ce que le système laisse voir ([`super::UiState::ecran_visible`]). La minimap
/// s'y dessine, et les barres du bas l'évitent ([`super::bas::poser`]) : une seule géométrie.
pub fn emprise(coin: (f32, f32), s: f32) -> (f32, f32, f32, f32) {
    let (w, h) = (180.0 * s, 120.0 * s);
    (coin.0 - w - BORD * s, coin.1 - h - BORD * s, w, h)
}

/// `retrait` : ce que le système prend à droite et en bas (BORD-1) — la minimap s'accroche
/// au coin qu'il laisse ; le cadre de la caméra, lui, se mesure sur l'écran entier.
pub fn layout_minimap(
    store: &Store,
    screen_w: f32,
    screen_h: f32,
    scale: f32,
    retrait: (f32, f32),
) -> Option<MinimapBounds> {
    let board = store.active_board()?;
    let s = crate::theme::clamp_ui_scale(scale);
    let (mm_x, mm_y, mm_w, mm_h) = emprise((screen_w - retrait.0, screen_h - retrait.1), s);
    let header_h = TOTAL_HEADER_HEIGHT * s;

    // Les bornes du contenu sont une question qu'on pose au document ; la minimap n'a pas à
    // les recalculer avec ses propres tailles. Un tableau vide n'en a pas : la caméra seule
    // fait alors la carte.
    let contenu = store.content_bounds(&board.id);
    let (mut min_x, mut min_y, mut max_x, mut max_y) = match contenu {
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

    min_x = min_x.min(cam_left) - 200.0;
    min_y = min_y.min(cam_top) - 200.0;
    max_x = max_x.max(cam_left + vp_w) + 200.0;
    max_y = max_y.max(cam_top + vp_h) + 200.0;

    // Garde-fou : un viewport corrompu (échelle nulle, NaN) ou un board vide
    // laisserait des bornes infinies, puis des coordonnées NaN transmises au
    // rasterizer. On renonce alors à la minimap plutôt que de dessiner du bruit.
    let finite = [min_x, min_y, max_x, max_y, cam_left, cam_top, vp_w, vp_h];
    if finite.iter().any(|v| !v.is_finite()) {
        return None;
    }

    let span_x = (max_x - min_x).max(1.0);
    let span_y = (max_y - min_y).max(1.0);

    let scale_x = (mm_w - 12.0 * s) / span_x as f32;
    let scale_y = (mm_h - 12.0 * s) / span_y as f32;
    let minimap_scale = scale_x.min(scale_y);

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
    (scale, retrait): (f32, (f32, f32)),
    cache: &mut Option<MinimapCache>,
) -> Option<MinimapBounds> {
    let s = crate::theme::clamp_ui_scale(scale);
    let mb = layout_minimap(store, w, h, s, retrait)?;
    store.active_board()?;
    let cle = MinimapKey {
        version: store.version,
        size: (mb.mm_w.ceil() as u32, mb.mm_h.ceil() as u32),
        bounds: [
            mb.min_x.to_bits(),
            mb.min_y.to_bits(),
            mb.max_x.to_bits(),
            mb.max_y.to_bits(),
        ],
        theme: theme.empreinte(),
        sens: sens.revision(),
    };
    if cache.as_ref().map(|c| c.key) != Some(cle) {
        let dessins = cache.as_ref().map_or(0, |c| c.dessins) + 1;
        *cache = dessine_fond(store, (theme, sens), &mb, s).map(|pixmap| MinimapCache {
            pixmap: std::rc::Rc::new(pixmap),
            key: cle,
            dessins,
        });
    }
    Some(mb)
}

/// La minimap tenue puis posée, comme la voie processeur le fait — pour les épreuves.
#[cfg(test)]
pub fn render_minimap(
    pixmap: &mut PixmapMut,
    store: &Store,
    (theme, sens): (&Theme, &SensDesTextes),
    (w, h): (f32, f32),
    (scale, retrait): (f32, (f32, f32)),
    cache: &mut Option<MinimapCache>,
) {
    let Some(mb) = tenir_la_minimap(store, (theme, sens), (w, h), (scale, retrait), cache) else {
        return;
    };
    for m in morceaux(cache, theme, (&mb, scale)).into_iter().flatten() {
        m.poser(pixmap);
    }
}

/// **Ce que la minimap donne à poser** : son fond, puis le rectangle de la vue par-dessus.
///
/// Par REPORT-1, comme les panneaux du dock : le fond est un tampon posé à une position
/// entière, exactement le cas où le chemin exact s'applique.
pub(super) fn morceaux<'a>(
    cache: &'a Option<MinimapCache>,
    theme: &Theme,
    (mb, scale): (&MinimapBounds, f32),
) -> [Option<super::chrome::Morceau<'a>>; 2] {
    let fond = cache.as_ref().map(|c| super::chrome::Morceau::Tampon {
        nom: "minimap",
        dessins: c.dessins,
        pixmap: &c.pixmap,
        origine: (mb.mm_x, mb.mm_y),
        melange: glucose_core::report::Melange::Composer,
    });
    let s = crate::theme::clamp_ui_scale(scale);
    let cadre = super::chrome::Morceau::Cadre(cadre_de_la_vue(theme, mb, s));
    [fond, Some(cadre)]
}

/// Dessine le fond de la minimap — tout sauf le rectangle de caméra — dans un pixmap à part.
///
/// Les coordonnées y sont relatives au coin de la vignette, puisqu'elle sera composée à sa
/// place : c'est la seule différence avec le dessin direct d'avant.
/// Peint un rectangle **opaque** en écrivant les pixels, sans construire de chemin.
///
/// # Pourquoi cette fonction existe
///
/// La minimap dessinait un `fill_rect` par nœud. Sur un document d'un million, cela fait un
/// million de chemins construits, alloués et rastérisés — pour une vignette de 180 × 120,
/// soit **trente-cinq rectangles par pixel**. Mesuré : 1 700 ms à chaque mutation du
/// document, le premier poste de l'application.
///
/// Un nœud y occupe deux à quatre pixels. Construire un chemin pour cela est hors de
/// proportion : le rectangle se réduit à quelques écritures directes.
///
/// # Ce que cela change à l'image, et pourquoi c'est admis
///
/// L'anti-crénelage disparaît sur ces rectangles : un pixel est peint si son **centre** tombe
/// dans le rectangle, sans demi-teinte sur les bords. C'est la règle que `tiny-skia` applique
/// lui-même quand on lui désactive le lissage, et sur des marques de deux pixels le résultat
/// est plus net plutôt que moins fidèle (R-46). Le cadre de la minimap et les dossiers, eux,
/// gardent leur tracé : ce sont des traits fins, où le lissage compte vraiment.
///
/// La couleur doit être opaque — c'est le cas de toutes celles qui passent ici — sans quoi il
/// faudrait composer au lieu d'écrire.
fn remplir_net(pixmap: &mut tiny_skia::PixmapMut, x: f32, y: f32, w: f32, h: f32, color: Color) {
    let (largeur, hauteur) = (pixmap.width() as i32, pixmap.height() as i32);
    // Un pixel est peint quand son centre — en `i + 0,5` — tombe dans le rectangle.
    let borne = |de: f32, a: f32, max: i32| {
        let d = (de - 0.5).ceil().max(0.0) as i32;
        let f = (a - 0.5).ceil().clamp(0.0, max as f32) as i32;
        (d.min(max), f)
    };
    let (x0, x1) = borne(x, x + w, largeur);
    let (y0, y1) = borne(y, y + h, hauteur);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let pixel = tiny_skia::PremultipliedColorU8::from_rgba(
        (color.red() * 255.0).round() as u8,
        (color.green() * 255.0).round() as u8,
        (color.blue() * 255.0).round() as u8,
        255,
    )
    .unwrap_or_else(|| tiny_skia::PremultipliedColorU8::from_rgba(0, 0, 0, 255).expect("noir"));
    let pixels = pixmap.pixels_mut();
    for ligne in y0..y1 {
        let debut = (ligne * largeur + x0) as usize;
        let fin = (ligne * largeur + x1) as usize;
        pixels[debut..fin].fill(pixel);
    }
}

/// Le cadre de la minimap : son fond plein et sa bordure.
fn dessine_le_cadre(pixmap: &mut PixmapMut, theme: &Theme, mb: &MinimapBounds, s: f32) {
    // Le fond est un rectangle aligné sur les axes : l'anti-aliasing ne lui apporte rien et
    // lui coûte deux demi-teintes sur chaque bord (SCALE-3).
    if let Some(rect) = Rect::from_xywh(mb.mm_x, mb.mm_y, mb.mm_w, mb.mm_h) {
        crate::renderer::scale::fill_crisp(pixmap, rect, theme.minimap_bg);
    }
    let mut border_paint = Paint::default();
    border_paint.set_color(theme.minimap_border);
    let stroke = Stroke {
        width: 1.0 * s,
        ..Default::default()
    };
    let mut pb = PathBuilder::new();
    pb.move_to(mb.mm_x, mb.mm_y);
    pb.line_to(mb.mm_x + mb.mm_w, mb.mm_y);
    pb.line_to(mb.mm_x + mb.mm_w, mb.mm_y + mb.mm_h);
    pb.line_to(mb.mm_x, mb.mm_y + mb.mm_h);
    pb.close();
    if let Some(path) = pb.finish() {
        pixmap.stroke_path(&path, &border_paint, &stroke, Transform::identity(), None);
    }
}

/// Où une boîte du monde tombe dans la vignette, et de quelle taille — jamais sous
/// `plancher`, sans quoi un nœud disparaîtrait de la carte.
fn place_dans_la_carte(
    mb: &MinimapBounds,
    boite: glucose_core::geometry::Rect,
    pad: f32,
    plancher: f32,
) -> (f32, f32, f32, f32) {
    (
        mb.mm_x + pad + ((boite.left - mb.min_x) as f32 * mb.scale),
        mb.mm_y + pad + ((boite.top - mb.min_y) as f32 * mb.scale),
        (boite.width as f32 * mb.scale).max(plancher),
        (boite.height as f32 * mb.scale).max(plancher),
    )
}

/// Mélange opaque de `fond` vers `encre` : `t` = 0 rend le fond, 1 l'encre.
fn melange(fond: Color, encre: Color, t: f32) -> Color {
    let m = |a: f32, b: f32| a + (b - a) * t;
    Color::from_rgba(
        m(fond.red(), encre.red()),
        m(fond.green(), encre.green()),
        m(fond.blue(), encre.blue()),
        1.0,
    )
    .unwrap_or(fond)
}

/// **Ce que la minimap montre du contenu** (🐞 67, fiche 297) : elle sert à se déplacer, donc à
/// reconnaître ses régions.
///
/// Diagnostic sur le tableau du chef : les membranes se peignaient en un gris opaque (le même
/// que les photos), et les textes, un gris plus sombre (`text_muted`), par-dessus — ou
/// dessous, selon l'ordre du document. Sur un tableau étalé sur 14 000 unités, une grande
/// membrane devenait un aplat gris où les textes, de deux pixels, disparaissaient ; ses couleurs
/// n'étaient jamais lues.
///
/// Maintenant : les membranes d'abord, **les grandes avant les petites** (une imbriquée reste
/// visible), en teinte de leur couleur fondue dans le fond, avec un filet de leur couleur ;
/// puis les photos ; puis chaque texte et chaque note, en marque d'au moins trois pixels,
/// par-dessus tout. Une marque par nœud : jamais un nœud qui disparaît.
///
/// **Sa couleur, celle que le canevas lui donne** (🐞 114 : tous blancs) : un texte, celle de son
/// halo — la choisie, sinon sa famille, sinon le gris d'un texte seul ([`SensDesTextes::teinte`],
/// la même source) ; une note, son papier ([`crate::renderer::note::papier`]).
fn dessine_le_contenu(
    pixmap: &mut PixmapMut,
    board: &glucose_core::types::Board,
    (theme, sens): (&Theme, &SensDesTextes),
    mb: &MinimapBounds,
    (pad, s): (f32, f32),
) {
    let fond = theme.minimap_bg;
    // **La place dessinée** (fiche 299, décision du chef du 10/12) : ce qu'une minimisée réduit se voit
    // dans sa boîte, pas à sa place vraie — la carte montre ce que l'œil voit.
    let carte = glucose_core::membrane_reduite::carte_des_reductions(board, None);
    let vue = |id: &str, r| crate::renderer::reduites::boite_dessinee(carte.as_ref(), id, r);
    let mut membranes: Vec<(&Annotation, glucose_core::geometry::Rect)> = board
        .annotations
        .iter()
        .filter(|a| matches!(a, Annotation::Membrane { .. }))
        .filter_map(|a| Some((a, vue(a.id(), a.rect()?))))
        .collect();
    membranes.sort_by(|a, b| {
        (b.1.width * b.1.height)
            .partial_cmp(&(a.1.width * a.1.height))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for (ann, boite) in membranes {
        let Annotation::Membrane { color, .. } = ann else {
            continue;
        };
        let (r, g, b) =
            crate::renderer::parse_hex_color(color.as_deref().unwrap_or(""), 136, 136, 136);
        let encre = Color::from_rgba8(r, g, b, 255);
        let (x, y, w, h) = place_dans_la_carte(mb, boite, pad, 4.0 * s);
        remplir_net(pixmap, x, y, w, h, melange(fond, encre, 0.30));
        let epaisseur = s.round().max(1.0);
        let filet = melange(fond, encre, 0.85);
        remplir_net(pixmap, x, y, w, epaisseur, filet);
        remplir_net(pixmap, x, y + h - epaisseur, w, epaisseur, filet);
        remplir_net(pixmap, x, y, epaisseur, h, filet);
        remplir_net(pixmap, x + w - epaisseur, y, epaisseur, h, filet);
    }
    for img in &board.images {
        let (x, y, w, h) = place_dans_la_carte(mb, vue(&img.id, img.rect()), pad, 2.0 * s);
        remplir_net(pixmap, x, y, w, h, theme.minimap_element);
    }
    // Une flèche n'a pas de boîte et ne se dessine pas ici ; les textes et les notes ont la
    // leur, taille de naissance comprise, et un plancher de trois pixels pour rester visibles.
    for ann in &board.annotations {
        let (Annotation::Text { .. } | Annotation::Sticky { .. }) = ann else {
            continue;
        };
        let Some(boite) = ann.rect().map(|r| vue(ann.id(), r)) else {
            continue;
        };
        let couleur = match ann {
            Annotation::Sticky { bg_color, .. } => {
                crate::renderer::note::papier(bg_color.as_deref(), theme)
            }
            _ => {
                let (r, g, b) = sens.teinte(ann);
                Color::from_rgba8(r, g, b, 255)
            }
        };
        let (x, y, w, h) = place_dans_la_carte(mb, boite, pad, 3.0 * s);
        remplir_net(pixmap, x, y, w, h, couleur);
    }
}

/// Les dossiers — fiche 06 § 9 : en pointillés, à LEUR couleur, et non en gris comme le reste
/// du contenu. C'est ce qui les distingue d'une membrane à l'œil, sur une carte de 180 px.
fn dessine_les_dossiers(
    pixmap: &mut PixmapMut,
    board: &glucose_core::types::Board,
    mb: &MinimapBounds,
    (pad, s): (f32, f32),
) {
    let folder_stroke = Stroke {
        width: 1.0 * s,
        dash: tiny_skia::StrokeDash::new(vec![2.0 * s, 2.0 * s], 0.0),
        ..Default::default()
    };
    let carte = glucose_core::membrane_reduite::carte_des_reductions(board, None);
    for f in &board.folders {
        let boite = glucose_core::geometry::Rect::new(f.x, f.y, f.width, f.height);
        let boite = crate::renderer::reduites::boite_dessinee(carte.as_ref(), &f.id, boite);
        let (fx, fy, fw, fh) = place_dans_la_carte(mb, boite, pad, 4.0 * s);
        let (r, g, b) = crate::renderer::parse_hex_color(f.teinte(), 136, 136, 136);
        let mut folder_paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        folder_paint.set_color(Color::from_rgba8(r, g, b, 179));
        let mut fpb = PathBuilder::new();
        fpb.move_to(fx, fy);
        fpb.line_to(fx + fw, fy);
        fpb.line_to(fx + fw, fy + fh);
        fpb.line_to(fx, fy + fh);
        fpb.close();
        if let Some(path) = fpb.finish() {
            pixmap.stroke_path(
                &path,
                &folder_paint,
                &folder_stroke,
                Transform::identity(),
                None,
            );
        }
    }
}

fn dessine_fond(
    store: &Store,
    (theme, sens): (&Theme, &SensDesTextes),
    mb: &MinimapBounds,
    s: f32,
) -> Option<tiny_skia::Pixmap> {
    let board = store.active_board()?;
    let mut vignette = tiny_skia::Pixmap::new(mb.mm_w.ceil() as u32, mb.mm_h.ceil() as u32)?;
    let pixmap = &mut vignette.as_mut();
    // Le fond se dessine à l'origine de sa propre vignette.
    let mb = &MinimapBounds {
        mm_x: 0.0,
        mm_y: 0.0,
        ..mb.clone()
    };
    let pad = 6.0 * s;
    dessine_le_cadre(pixmap, theme, mb, s);
    dessine_le_contenu(pixmap, board, (theme, sens), mb, (pad, s));
    dessine_les_dossiers(pixmap, board, mb, (pad, s));
    Some(vignette)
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
    (s, retrait): (f32, (f32, f32)),
) -> Option<(f64, f64)> {
    let mb = layout_minimap(store, screen_w, screen_h, s, retrait)?;
    let pad = 6.0 * s;
    if x < mb.mm_x || x > mb.mm_x + mb.mm_w || y < mb.mm_y || y > mb.mm_y + mb.mm_h {
        return None;
    }
    let rel_x = ((x - mb.mm_x - pad) / (mb.mm_w - 2.0 * pad).max(1.0)).clamp(0.0, 1.0) as f64;
    let rel_y = ((y - mb.mm_y - pad) / (mb.mm_h - 2.0 * pad).max(1.0)).clamp(0.0, 1.0) as f64;
    Some((mb.min_x + rel_x * mb.span_x, mb.min_y + rel_y * mb.span_y))
}

#[cfg(test)]
mod tests;
