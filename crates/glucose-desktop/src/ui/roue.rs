//! **ROUE-1 — la roue de couleur** (fiche 99) : au-dessus de la barre de couleur, un disque
//! teinte × saturation et un curseur de clarté — le sélecteur de Blender, dans Oklch
//! ([`glucose_core::couleur::roue`]). Demande du 9/11/2026 : *« le même système de palette que
//! Blender, avec la roue — elle est extrêmement ergonomique »*.
//!
//! **OPACITE-1** (fiche 133) : quand un dossier est choisi, un second curseur, à droite de la
//! clarté, règle l'opacité de son corps — chaque ligne y montre la couleur posée sur le fond du
//! canevas à cette opacité : ce que le dossier sera.
//!
//! # La mise en page est une fonction pure
//!
//! [`placer`] rend les rectangles sans rien dessiner ; le dessin et le clic lisent la même mise en
//! page (loi L4), comme la barre sous elle.

use super::action_bar::{dans, fond_arrondi, pastille};
use crate::interactions::roue::RoueOuverte;
use crate::portee::Portee;
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use glucose_core::couleur::roue::{point_de, PlaceDansLaRoue};
use tiny_skia::{Color, Paint, PathBuilder, PixmapMut, PixmapPaint, Stroke, Transform};

/// Les mesures de la roue, à l'échelle un.
const MARGE: f32 = 12.0;
const DIAMETRE: f32 = 168.0;
const ECART: f32 = 12.0;
const CURSEUR: f32 = 18.0;
const APERCU: f32 = 24.0;
/// La ligne des valeurs RGB/HSV, sous les aperçus.
const VALEURS: f32 = 16.0;

/// La roue, une fois placée : rectangles `(x, y, largeur, hauteur)` à l'écran.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoueAPlat {
    pub rect: (f32, f32, f32, f32),
    /// Le disque : son coin haut-gauche et son diamètre (un nombre entier de pixels).
    pub disque: (f32, f32, f32),
    pub curseur: (f32, f32, f32, f32),
    /// Le curseur de l'opacité, quand un dossier est choisi (OPACITE-1).
    pub opacite: Option<(f32, f32, f32, f32)>,
    /// La couleur d'avant la roue, et celle qu'elle pose.
    pub avant: (f32, f32, f32, f32),
    pub apres: (f32, f32, f32, f32),
    /// Le champ où s'écrit la couleur, en `#rrggbb` — un clic l'ouvre à la frappe.
    pub code: (f32, f32, f32, f32),
    /// Le bouton de la pipette : le clic suivant sur le canevas prend la couleur d'un nœud.
    pub pipette: (f32, f32, f32, f32),
    /// La ligne des valeurs `RGB … · HSV …`, sous la rangée du bas (VALEURS-1).
    pub valeurs: (f32, f32, f32, f32),
}

/// **Le diamètre du disque**, en pixels entiers : sa texture ne se pose qu'au pixel.
pub fn diametre(scale: f32) -> u32 {
    (DIAMETRE * crate::theme::clamp_ui_scale(scale)).round() as u32
}

/// **Le disque à cette clarté**, prêt à poser : les pixels du noyau
/// ([`glucose_core::couleur::roue::pixels_du_disque`]), prémultipliés. Le grand disque de la roue et
/// le petit de la barre de couleur.
pub(crate) fn disque(clarte: f64, diametre: u32) -> tiny_skia::Pixmap {
    let d = diametre.max(1);
    let mut octets = Vec::with_capacity((d * d * 4) as usize);
    for [r, g, b, a] in glucose_core::couleur::roue::pixels_du_disque(clarte, d) {
        let pre = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
        octets.extend([pre(r), pre(g), pre(b), a]);
    }
    let taille = tiny_skia::IntSize::from_wh(d, d).expect("un disque d'au moins un pixel");
    tiny_skia::Pixmap::from_vec(octets, taille).expect("autant d'octets que de pixels")
}

/// **Ce que la roue surmonte** : la barre de couleur de ce qui est choisi ; pour une couleur de
/// l'interface (THEME-2), qui n'en a pas, le bas de l'écran visible, au milieu.
pub fn sous_la_roue(
    roue: &RoueOuverte,
    store: &glucose_core::store::Store,
    typo: &Typography,
    (visible, scale): (super::visible::Visible, f32),
) -> Option<(f32, f32, f32, f32)> {
    // Dans l'interface neuve, les couleurs sont dans la rangée du bas : la roue se pose sur elle.
    let dans_la_rangee = visible.en_ligne && !store.couleurs_choisies().is_empty();
    if roue.interface.is_some() || dans_la_rangee {
        return Some((0.0, visible.h - visible.supprimer, visible.w, 0.0));
    }
    super::couleurs::layout_barre_de_couleur(store, typo, visible, scale).map(|b| b.rect)
}

/// **La roue au-dessus de la barre `sous`**, centrée sur elle et tenue dans l'écran ; avec le
/// curseur de l'opacité si `opacite` (un dossier est choisi).
pub fn placer(
    sous: (f32, f32, f32, f32),
    screen: (f32, f32),
    scale: f32,
    opacite: bool,
) -> RoueAPlat {
    let s = crate::theme::clamp_ui_scale(scale);
    let d = diametre(scale) as f32;
    let colonne = ECART * s + CURSEUR * s;
    let colonnes = if opacite { 2.0 } else { 1.0 };
    let largeur = MARGE * s * 2.0 + d + colonne * colonnes;
    let hauteur = MARGE * s * 2.0 + d + ECART * s + APERCU * s + VALEURS * s;
    let x = (sous.0 + sous.2 / 2.0 - largeur / 2.0).clamp(0.0, (screen.0 - largeur).max(0.0));
    // L'écart de toutes les barres du bas, l'une sur l'autre.
    let y = (sous.1 - super::bas::AU_DESSUS * s - hauteur).max(0.0);
    let (gauche, haut) = ((x + MARGE * s).round(), (y + MARGE * s).round());
    let bas = haut + d + ECART * s;
    let a = APERCU * s;
    // La rangée du bas : les deux aperçus, le champ du code, la pipette au droit du curseur.
    let contenu = d + ECART * s + CURSEUR * s;
    let code_x = gauche + a * 2.5 + ECART * s;
    let pipette_x = gauche + contenu - a * 1.75;
    RoueAPlat {
        rect: (x, y, largeur, hauteur),
        disque: (gauche, haut, d),
        curseur: (gauche + d + ECART * s, haut, CURSEUR * s, d),
        opacite: opacite.then_some((gauche + d + colonne + ECART * s, haut, CURSEUR * s, d)),
        avant: (gauche, bas, a * 1.25, a),
        apres: (gauche + a * 1.25, bas, a * 1.25, a),
        code: (code_x, bas, pipette_x - ECART * s - code_x, a),
        pipette: (pipette_x, bas, a * 1.75, a),
        valeurs: (gauche, bas + a + 2.0 * s, contenu, VALEURS * s - 2.0 * s),
    }
}

/// Ce qu'un point de l'écran touche dans la roue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Endroit {
    /// Le disque : le point, depuis son centre, en fractions de son rayon.
    Disque(f64, f64),
    /// Le curseur : la clarté sous le point, de 0 (en bas) à 1 (en haut).
    Clarte(f64),
    /// Le curseur de l'opacité, de 0 (en bas) à 1 (en haut) — OPACITE-1.
    Opacite(f64),
    /// Le champ du code `#rrggbb`.
    Code,
    /// Le bouton de la pipette.
    Pipette,
    /// La roue, ailleurs que sur ceux-là.
    Ailleurs,
}

/// **Ce qu'un clic en `(px, py)` touche**, ou `None` hors de la roue.
pub fn endroit(roue: &RoueAPlat, px: f32, py: f32) -> Option<Endroit> {
    if !dans(roue.rect, px, py) {
        return None;
    }
    let (x, y, d) = roue.disque;
    let r = d / 2.0;
    let (dx, dy) = (f64::from((px - x - r) / r), f64::from((py - y - r) / r));
    if dx.hypot(dy) <= 1.0 {
        return Some(Endroit::Disque(dx, dy));
    }
    // La hauteur du point dans un curseur, de 0 (en bas) à 1 (en haut).
    let hauteur =
        |(_, cy, _, ch): (f32, f32, f32, f32)| f64::from(1.0 - (py - cy) / ch).clamp(0.0, 1.0);
    if dans(roue.curseur, px, py) {
        return Some(Endroit::Clarte(hauteur(roue.curseur)));
    }
    if let Some(rect) = roue.opacite.filter(|&r| dans(r, px, py)) {
        return Some(Endroit::Opacite(hauteur(rect)));
    }
    if dans(roue.code, px, py) {
        return Some(Endroit::Code);
    }
    if dans(roue.pipette, px, py) {
        return Some(Endroit::Pipette);
    }
    Some(Endroit::Ailleurs)
}

/// **Dessine la roue** ouverte au-dessus de la barre `sous`.
pub fn draw_roue(
    pixmap: &mut PixmapMut,
    roue: &RoueOuverte,
    sous: (f32, f32, f32, f32),
    (typography, theme): (&Typography, &Theme),
    (screen, scale): ((f32, f32), f32),
) {
    let s = crate::theme::clamp_ui_scale(scale);
    let plat = placer(sous, screen, scale, roue.opacite.is_some());
    pastille(pixmap, plat.rect, s, theme);
    let (x, y, d) = plat.disque;
    pixmap.poser(
        (x as i32, y as i32),
        roue.disque.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
    );
    let (px, py) = point_de(roue.place);
    let r = d / 2.0;
    anneau(pixmap, (x + r + px as f32 * r, y + r + py as f32 * r), s);
    dessiner_le_curseur(pixmap, plat.curseur, roue.place, s);
    if let (Some(rect), Some(opacite)) = (plat.opacite, roue.opacite) {
        let couleur = roue.apres.unwrap_or((136, 136, 136));
        dessiner_l_opacite(pixmap, rect, (couleur, opacite), theme.bg_canvas, s);
    }
    apercu(pixmap, plat.avant, roue.avant, theme);
    // Armée, la case « après » montre ce que la pipette prendrait (PIPETTE-2).
    apercu(pixmap, plat.apres, roue.vise.unwrap_or(roue.apres), theme);
    dessiner_le_code(pixmap, roue, plat.code, (typography, theme, s));
    dessiner_les_valeurs(pixmap, roue, plat.valeurs, (typography, theme, s));
    super::action_bar::bouton(pixmap, plat.pipette, (s, roue.pipette), theme);
    let encre = if roue.pipette {
        theme.text_accent
    } else {
        theme.text_secondary
    };
    dessiner_la_pipette(pixmap, plat.pipette, encre, s);
}

/// Ce que le code dit quand la pipette armée ne vise aucune couleur (PIPETTE-2) : le mot d'un
/// champ de couleur vide, qui tient dans le champ à toutes les échelles (« Rien à prendre » n'y
/// tenait pas — l'épreuve `pipette_2_rien_a_prendre_tient_dans_le_code`).
pub const RIEN_A_PRENDRE: &str = "Aucune";

/// **Ce que dit le champ du code** : à la frappe, ce qu'on tape ; la pipette armée, ce qu'elle
/// prendrait sous la souris, ou qu'il n'y a rien à prendre (PIPETTE-2) — rien ne se tait ; sinon la
/// couleur posée, ou « Par défaut ».
pub fn texte_du_code(roue: &RoueOuverte) -> String {
    match &roue.code {
        Some(saisie) => format!("#{}", saisie.text()),
        None => match roue.vise {
            Some(None) => RIEN_A_PRENDRE.to_string(),
            Some(Some(couleur)) => glucose_core::couleur::roue::hex(couleur),
            None => roue.apres.map_or_else(
                || super::couleurs::PAR_DEFAUT.to_string(),
                glucose_core::couleur::roue::hex,
            ),
        },
    }
}

/// **Les valeurs RGB et HSV** de la couleur que dit le champ du code (celle de la pipette quand
/// elle vise, sinon celle posée) ; rien quand il n'y a pas de couleur (« Par défaut », « Aucune »).
pub fn texte_des_valeurs(roue: &RoueOuverte) -> Option<String> {
    let couleur = match roue.vise {
        Some(vise) => vise,
        None => roue.apres,
    };
    couleur.map(glucose_core::couleur::roue::valeurs)
}

fn dessiner_les_valeurs(
    pixmap: &mut PixmapMut,
    roue: &RoueOuverte,
    rect: (f32, f32, f32, f32),
    (typography, theme, s): (&Typography, &Theme, f32),
) {
    let Some(texte) = texte_des_valeurs(roue) else {
        return;
    };
    let style = TextStyle {
        size: 10.0 * s,
        color: theme.text_muted,
        face: Face::Regular,
    };
    typography.draw_text(pixmap, &texte, rect.0 + 2.0 * s, rect.1 + 1.0 * s, style);
}

/// Le champ du code : la couleur posée en `#rrggbb` (ou « Par défaut ») ; à la frappe, ce qu'on
/// tape, dans un bouton allumé, et son curseur.
fn dessiner_le_code(
    pixmap: &mut PixmapMut,
    roue: &RoueOuverte,
    rect: (f32, f32, f32, f32),
    (typography, theme, s): (&Typography, &Theme, f32),
) {
    let (cx, cy, _, ch) = rect;
    let corps = 12.0 * s;
    let texte = texte_du_code(roue);
    if roue.code.is_some() {
        super::action_bar::bouton(pixmap, rect, (s, true), theme);
    }
    let style = TextStyle {
        size: corps,
        color: theme.text_secondary,
        face: Face::Regular,
    };
    let (x, y) = (cx + 4.0 * s, cy + (ch - corps) / 2.0);
    typography.draw_text(pixmap, &texte, x, y, style);
    if roue.code.is_some() {
        let largeur = typography.measure_text(&texte, corps, Face::Regular).0;
        let ecran = crate::renderer::scale::WorldScale::new(1.0, s);
        crate::renderer::curseur::poser(pixmap, (x + largeur, y), corps, ecran, theme.text_primary);
    }
}

/// **La pipette** (demande du 23/11 : *« le logo […] fonctionne SUPER mal »* — un trait et un point
/// de 2,6 px, qu'on ne reconnaissait pas) : en biais, la pointe en bas à gauche, **le tube** fin, **la
/// bague** en travers, **la poire** épaisse en haut à droite — la silhouette des pipettes de Blender
/// et de Material (« colorize »), à l'encre du bouton.
fn dessiner_la_pipette(pixmap: &mut PixmapMut, rect: (f32, f32, f32, f32), encre: Color, s: f32) {
    let (x, y, w, h) = rect;
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let r = h * 0.34;
    // `t` le long de la pipette, de la pointe (0) au bout de la poire (1) ; `n` en travers.
    let k = std::f32::consts::FRAC_1_SQRT_2;
    let point = |t: f32, n: f32| (cx - r + 2.0 * r * t + n * k, cy + r - 2.0 * r * t + n * k);
    let mut paint = Paint::default();
    paint.set_color(encre);
    paint.anti_alias = true;
    let mut trait_ = |de: (f32, f32), a: (f32, f32), largeur: f32| {
        let mut pb = PathBuilder::new();
        pb.move_to(de.0, de.1);
        pb.line_to(a.0, a.1);
        if let Some(chemin) = pb.finish() {
            let stroke = Stroke {
                width: largeur,
                line_cap: tiny_skia::LineCap::Round,
                ..Stroke::default()
            };
            pixmap.tracer(&chemin, &paint, &stroke, Transform::identity());
        }
    };
    trait_(point(0.0, 0.0), point(0.55, 0.0), 1.8 * s);
    trait_(point(0.55, -3.2 * s), point(0.55, 3.2 * s), 1.8 * s);
    trait_(point(0.72, 0.0), point(1.0, 0.0), 4.4 * s);
}

/// Le curseur de clarté : la couleur de la place à chaque clarté, de 1 en haut à 0 en bas, et
/// l'encoche de la clarté choisie.
fn dessiner_le_curseur(
    pixmap: &mut PixmapMut,
    (cx, cy, cw, ch): (f32, f32, f32, f32),
    place: PlaceDansLaRoue,
    s: f32,
) {
    let lignes = ch.round().max(1.0) as u32;
    for i in 0..lignes {
        let clarte = 1.0 - (f64::from(i) + 0.5) / f64::from(lignes);
        let (r, g, b) = PlaceDansLaRoue { clarte, ..place }.couleur().octets();
        let rect = tiny_skia::Rect::from_xywh(cx, cy + i as f32, cw, 1.0);
        if let Some(rect) = rect {
            crate::renderer::scale::fill_crisp(pixmap, rect, Color::from_rgba8(r, g, b, 255));
        }
    }
    encoche(pixmap, (cx, cy, cw, ch), place.clarte as f32, s);
}

/// **Le curseur de l'opacité** (OPACITE-1) : à chaque hauteur, la couleur posée sur le fond du
/// canevas à cette opacité — opaque en haut, le fond seul en bas —, et l'encoche de l'opacité du
/// dossier. Un dossier sans couleur choisie montre son gris de naissance.
fn dessiner_l_opacite(
    pixmap: &mut PixmapMut,
    (cx, cy, cw, ch): (f32, f32, f32, f32),
    ((r, g, b), opacite): ((u8, u8, u8), u8),
    fond: Color,
    s: f32,
) {
    let lignes = ch.round().max(1.0) as u32;
    let sur_le_fond = |c: u8, f: f32, a: f32| f32::from(c) / 255.0 * a + f * (1.0 - a);
    for i in 0..lignes {
        let a = 1.0 - (i as f32 + 0.5) / lignes as f32;
        let couleur = Color::from_rgba(
            sur_le_fond(r, fond.red(), a),
            sur_le_fond(g, fond.green(), a),
            sur_le_fond(b, fond.blue(), a),
            1.0,
        );
        let rect = tiny_skia::Rect::from_xywh(cx, cy + i as f32, cw, 1.0);
        if let (Some(rect), Some(couleur)) = (rect, couleur) {
            crate::renderer::scale::fill_crisp(pixmap, rect, couleur);
        }
    }
    encoche(pixmap, (cx, cy, cw, ch), f32::from(opacite) / 255.0, s);
}

/// L'encoche d'un curseur à la hauteur `part` (0 en bas, 1 en haut) : sombre, puis claire,
/// lisible sur toute couleur.
fn encoche(pixmap: &mut PixmapMut, (cx, cy, cw, ch): (f32, f32, f32, f32), part: f32, s: f32) {
    let y = cy + (1.0 - part) * ch;
    for (epaisseur, couleur) in [(3.0 * s, (20, 20, 20)), (1.0 * s, (240, 240, 240))] {
        let rect = tiny_skia::Rect::from_xywh(cx - s, y - epaisseur / 2.0, cw + 2.0 * s, epaisseur);
        if let Some(rect) = rect {
            let (r, g, b) = couleur;
            crate::renderer::scale::fill_crisp(pixmap, rect, Color::from_rgba8(r, g, b, 255));
        }
    }
}

/// L'anneau qui marque la place sur le disque : clair, bordé de sombre, lisible sur toute teinte.
fn anneau(pixmap: &mut PixmapMut, (x, y): (f32, f32), s: f32) {
    let Some(cercle) = PathBuilder::from_circle(x, y, 5.0 * s) else {
        return;
    };
    for (largeur, (r, g, b)) in [(3.5 * s, (20, 20, 20)), (1.5 * s, (240, 240, 240))] {
        let mut paint = Paint::default();
        paint.set_color_rgba8(r, g, b, 255);
        paint.anti_alias = true;
        let trait_ = Stroke {
            width: largeur,
            ..Stroke::default()
        };
        pixmap.tracer(&cercle, &paint, &trait_, Transform::identity());
    }
}

/// Un aperçu : la couleur, ou « par défaut » — le panneau, barré.
fn apercu(
    pixmap: &mut PixmapMut,
    rect: (f32, f32, f32, f32),
    couleur: Option<(u8, u8, u8)>,
    theme: &Theme,
) {
    match couleur {
        Some((r, g, b)) => fond_arrondi(pixmap, rect, 3.0, Color::from_rgba8(r, g, b, 255), None),
        None => fond_arrondi(pixmap, rect, 3.0, theme.bg_panel, Some(theme.text_muted)),
    }
}
