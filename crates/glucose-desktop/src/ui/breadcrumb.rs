//! Le fil d'Ariane des dossiers (fiche 08 § 5.2).
//!
//! # Ce qu'il répare
//!
//! Le store tenait `folder_stack` depuis longtemps, testé, et **rien ne l'affichait**. Entrer
//! dans un dossier changeait le canevas sans dire où l'on était ni comment revenir : la seule
//! sortie était un raccourci que personne ne pouvait deviner.
//!
//! # Où il se place, et pourquoi il n'apparaît qu'au besoin
//!
//! Sous la barre d'onglets, aligné à gauche. À la racine du projet, il **ne s'affiche pas** :
//! un fil d'Ariane à un seul segment n'apprend rien et volerait une bande de canevas à tous
//! les utilisateurs qui n'entrent jamais dans un dossier. Il apparaît dès le premier niveau.
//!
//! # La mise en page est une fonction pure
//!
//! [`layout_breadcrumb`] rend les rectangles des segments sans rien dessiner : le rendu et le
//! clic lisent la même liste, donc ne peuvent pas viser des endroits différents. C'est la même
//! discipline que `layout_minimap` et `compute_panel_layouts`.

use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use glucose_core::store::Store;
use tiny_skia::{Color, PixmapMut, Rect, Transform};

/// Hauteur de la bande du fil d'Ariane, en pixels logiques.
pub const HEIGHT: f32 = 26.0;
/// Marge à gauche et retrait sous la barre d'onglets.
pub const MARGIN: f32 = 12.0;
/// Taille de police des segments.
pub const FONT: f32 = 12.0;
/// Le séparateur entre deux segments.
pub const SEPARATOR: &str = "  ›  ";
/// Longueur au-delà de laquelle un segment est tronqué.
pub const SEGMENT_MAX_CHARS: usize = 24;

/// Un segment cliquable du fil d'Ariane.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    /// Le texte affiché, déjà tronqué.
    pub label: String,
    /// La profondeur à laquelle un clic remonte : 0 pour la racine.
    pub depth: usize,
    /// Le rectangle cliquable, en pixels écran.
    pub rect: (f32, f32, f32, f32),
    /// Vrai pour le dernier segment — celui où l'on est déjà, donc sans effet.
    pub current: bool,
}

/// **Le coin où le fil commence** : sous la bande, après l'encoche et la languette du téléphone, qui couvrait le premier
/// nom (735). Le dessin et le clic le prennent ici.
pub fn coin(ui: &super::UiState) -> (f32, f32) {
    (super::rail::bord_pris(ui), ui.header_height())
}

/// Les segments du fil d'Ariane, ou une liste vide à la racine du projet.
///
/// Fonction pure : elle ne dessine rien et ne lit que le store et la typographie. C'est ce qui
/// permet au clic et au rendu de partager exactement la même géométrie.
pub fn layout_breadcrumb(
    store: &Store,
    typography: &Typography,
    (gauche, top): (f32, f32),
    scale: f32,
) -> Vec<Segment> {
    let chemin = store.folder_path();
    if chemin.len() < 2 {
        return Vec::new();
    }
    let s = crate::theme::clamp_ui_scale(scale);
    let font = FONT * s;
    let dernier = chemin.len() - 1;
    let mut x = gauche + MARGIN * s;
    let mut segments = Vec::with_capacity(chemin.len());

    for (depth, nom) in chemin.iter().enumerate() {
        let label = crate::renderer::folder::truncate(nom, SEGMENT_MAX_CHARS);
        let (w, _) = typography.measure_text(
            &label,
            font,
            if depth == dernier {
                Face::Bold
            } else {
                Face::Regular
            },
        );
        segments.push(Segment {
            label,
            depth,
            rect: (x, top, w, HEIGHT * s),
            current: depth == dernier,
        });
        x += w;
        if depth != dernier {
            x += typography.measure_text(SEPARATOR, font, Face::Regular).0;
        }
    }
    segments
}

/// Dessine le fil d'Ariane et rend la hauteur qu'il occupe — zéro à la racine.
pub fn draw_breadcrumb(
    pixmap: &mut PixmapMut,
    store: &Store,
    typography: &Typography,
    theme: &Theme,
    (gauche, top): (f32, f32),
    scale: f32,
) -> f32 {
    let segments = layout_breadcrumb(store, typography, (gauche, top), scale);
    let Some(premier) = segments.first() else {
        return 0.0;
    };
    let s = crate::theme::clamp_ui_scale(scale);
    let font = FONT * s;
    let hauteur = HEIGHT * s;

    // Une bande discrète : le fil appartient à la chrome, il ne doit pas concurrencer le
    // canevas qu'il surplombe.
    if let Some(r) = Rect::from_xywh(0.0, top, pixmap.width() as f32, hauteur) {
        let mut bg = tiny_skia::Paint::default();
        bg.set_color(theme.bg_header);
        pixmap.fill_rect(r, &bg, Transform::identity(), None);
    }

    // Les quatre Inter partagent montantes et descentes : une ligne pour le gras et le maigre.
    let base = typography.haut_d_une_ligne_centree(font, Face::Regular, (top, hauteur));
    for seg in &segments {
        // Le segment courant est celui où l'on est : plus clair et gras, les autres en retrait
        // — ce sont eux qu'on clique, et la hiérarchie doit se lire sans réfléchir.
        let couleur = if seg.current {
            theme.text_primary
        } else {
            theme.text_muted
        };
        typography.draw_text(
            pixmap,
            &seg.label,
            seg.rect.0,
            base,
            TextStyle {
                size: font,
                color: couleur,
                face: if seg.current {
                    Face::Bold
                } else {
                    Face::Regular
                },
            },
        );
        if !seg.current {
            typography.draw_text(
                pixmap,
                SEPARATOR,
                seg.rect.0 + seg.rect.2,
                base,
                TextStyle {
                    size: font,
                    color: separator_color(theme),
                    face: Face::Regular,
                },
            );
        }
    }
    let _ = premier;
    hauteur
}

/// Ce dont le fil dépend : le chemin, la largeur de l'écran, où il se pose, l'échelle, le thème
/// (THEME-2, fiche 221).
type CleDuFil = (Vec<String>, u32, [u32; 2], u32, u64);

/// **Le fil déjà dessiné** (CHROME-1) : il ne change qu'en entrant dans un dossier ou en en
/// sortant, et ses lettres coûtaient leur rendu à chaque image.
///
/// Le cache n'est jamais vidé : à la racine, le fil ne se pose simplement pas. Son compte de
/// dessins ne fait donc que monter — c'est lui qui nomme la texture pour la carte, et un nom
/// qui resservirait pour d'autres pixels lui ferait poser l'ancien fil.
pub struct ArianeCache {
    pixmap: std::rc::Rc<tiny_skia::Pixmap>,
    cle: CleDuFil,
    /// La ligne d'écran où le tampon commence : le haut du fil, ramené à l'entier inférieur.
    haut: f32,
    dessins: u64,
}

/// **Tient le fil à jour** quand on est dans un dossier.
///
/// Le tampon commence à la ligne entière sous le haut du fil, et le dessin garde la fraction :
/// ses lettres tombent ainsi exactement sur les pixels du dessin direct (la règle des
/// panneaux, `dock::cache`).
pub(super) fn tenir_le_fil(
    store: &Store,
    (typography, theme): (&Typography, &Theme),
    (largeur, (gauche, top), scale): (f32, (f32, f32), f32),
    cache: &mut Option<ArianeCache>,
) {
    let chemin = store.folder_path();
    if chemin.len() < 2 {
        return;
    }
    let cle = (
        chemin,
        largeur.to_bits(),
        [gauche.to_bits(), top.to_bits()],
        scale.to_bits(),
        theme.empreinte(),
    );
    if cache.as_ref().is_some_and(|c| c.cle == cle) {
        return;
    }
    let hauteur = HEIGHT * crate::theme::clamp_ui_scale(scale);
    let haut = top.floor();
    let taille = (
        largeur.ceil().max(1.0) as u32,
        ((top + hauteur).ceil() - haut).max(1.0) as u32,
    );
    let Some(mut tampon) = tiny_skia::Pixmap::new(taille.0, taille.1) else {
        return;
    };
    draw_breadcrumb(
        &mut tampon.as_mut(),
        store,
        typography,
        theme,
        (gauche, top - haut),
        scale,
    );
    let dessins = cache.as_ref().map_or(0, |c| c.dessins) + 1;
    *cache = Some(ArianeCache {
        pixmap: std::rc::Rc::new(tampon),
        cle,
        haut,
        dessins,
    });
}

/// **Ce que le fil donne à poser**, dans un dossier seulement : son tampon, qui se compose.
pub(super) fn morceau<'a>(
    store: &Store,
    cache: &'a Option<ArianeCache>,
) -> Option<super::chrome::Morceau<'a>> {
    if store.folder_path().len() < 2 {
        return None;
    }
    let cache = cache.as_ref()?;
    Some(super::chrome::Morceau::Tampon {
        nom: "ariane",
        dessins: cache.dessins,
        pixmap: &cache.pixmap,
        origine: (0.0, cache.haut),
        melange: glucose_core::report::Melange::Composer,
        opacite: 1.0,
    })
}

/// La couleur des chevrons : plus effacée encore que les segments cliquables, parce qu'ils ne
/// portent aucune information — ils ponctuent.
fn separator_color(theme: &Theme) -> Color {
    let c = theme.text_muted;
    Color::from_rgba8(
        (c.red() * 255.0) as u8,
        (c.green() * 255.0) as u8,
        (c.blue() * 255.0) as u8,
        128,
    )
}

/// La profondeur à laquelle un clic renvoie, s'il tombe sur un segment remontant.
///
/// Rend `None` pour un clic hors du fil, et pour le segment courant : y cliquer n'est pas une
/// erreur, c'est un geste sans effet.
pub fn hit_breadcrumb(
    store: &Store,
    typography: &Typography,
    coin: (f32, f32),
    scale: f32,
    at: (f32, f32),
) -> Option<usize> {
    layout_breadcrumb(store, typography, coin, scale)
        .into_iter()
        .find(|seg| {
            !seg.current
                && at.0 >= seg.rect.0
                && at.0 <= seg.rect.0 + seg.rect.2
                && at.1 >= seg.rect.1
                && at.1 <= seg.rect.1 + seg.rect.3
        })
        .map(|seg| seg.depth)
}

#[cfg(test)]
mod tests;
