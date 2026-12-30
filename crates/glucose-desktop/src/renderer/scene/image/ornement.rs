//! Ce qu'une image porte **en plus** de ses pixels : son cadre de sélection, ses poignées, et
//! le carré qui la remplace tant que ses octets ne sont pas là.
//!
//! # Pourquoi c'est à part, et pourquoi cela compte pour les tuiles
//!
//! Aucun de ces ornements n'appartient au **document**. La sélection est un état de
//! l'interface ; l'absence d'octets est un état du magasin. Une tuile, elle, ne connaît que
//! le document — c'est ce qui la rend réutilisable. Y peindre un cadre de sélection ferait
//! qu'une image resterait cerclée après avoir été désélectionnée, tant que sa tuile survit.
//!
//! Les ornements se dessinent donc **par-dessus** les tuiles, à chaque image, en direct.

use super::super::super::domain::draw_domain_gauge;
use super::super::super::handles::{draw_rotated_handles, part_des_ornements};
use super::super::super::scale::WorldScale;
use super::super::super::PaintKit;
use crate::portee::Portee;
use crate::renderer::magasin::Cadre;
use crate::renderer::toile::{Prises, Toile};
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use glucose_core::resize::Handle;
use glucose_core::store::Store;
use tiny_skia::{BlendMode, Color, Paint, PathBuilder, PixmapMut, Rect, Stroke, Transform};

/// Comment reporter une image sur le canevas : en remplaçant, ou en composant.
///
/// Le remplacement est plus rapide, mais il écrit **tous** les pixels de la zone couverte. Il
/// n'est donc licite qu'à deux conditions réunies :
///
/// * l'image est opaque — sinon le fond devrait transparaître à travers elle ;
/// * elle n'est pas tournée — sinon la zone couverte est un parallélogramme, et les coins du
///   rectangle qui l'entoure seraient remplacés par du vide, laissant quatre trous ;
/// * elle est pleine — estompée par la frise chronologique (ESTOMPE-1), elle laisse voir ce
///   qu'elle couvre.
///
/// Les trois se constatent, aucune ne s'estime.
pub(super) fn mode_de_report(opaque: bool, rotation: f64, presence: f32) -> BlendMode {
    if opaque && rotation == 0.0 && presence >= 1.0 {
        BlendMode::Source
    } else {
        BlendMode::SourceOver
    }
}

/// Une image dont les octets ne sont pas (encore) là : un cadre gris de la chrome, son libellé
/// dedans — son identifiant, ou de qui elle attend ses octets (Q18, `Magasin::cadre`).
/// Monochrome — ce n'est pas du contenu, c'est son absence ; sauf un fichier introuvable, dont le
/// trait est le rouge des liens rompus ([`trait_du_cadre`]).
pub(in crate::renderer) fn draw_missing_image(
    typography: &Typography,
    theme: &Theme,
    pixmap: &mut PixmapMut,
    at: (f32, f32),
    size: (f32, f32),
    cadre: &Cadre,
    rotation: f64,
) {
    let Some(rect) = Rect::from_xywh(at.0, at.1, size.0, size.1) else {
        return;
    };
    let texte = cadre.texte.as_str();
    // Le carré de remplacement tourne comme tournerait la texture : sans cela, une image
    // introuvable et penchée se dessinerait droite dans un cadre incliné.
    let ts = rotation_at(rotation, at, size);
    let path = PathBuilder::from_rect(rect);
    let mut fill = Paint {
        anti_alias: true,
        ..Default::default()
    };
    fill.set_color(theme.bg_hover);
    pixmap.remplir(&path, &fill, tiny_skia::FillRule::Winding, ts);

    let mut border = Paint {
        anti_alias: true,
        ..Default::default()
    };
    let (stroke, couleur) = trait_du_cadre(theme, cadre);
    border.set_color(couleur);
    match tirets_du_cadre(cadre) {
        Some(tirets) => pixmap.tracer_tirets(&path, &border, &stroke, tirets, ts),
        None => pixmap.tracer(&path, &border, &stroke, ts),
    }

    if let Some(((x, y), style)) = libelle(typography, theme, (at, size), texte) {
        typography.draw_text(pixmap, texte, x, y, style);
    }
}

/// **Le libellé d'une photo en chemin** : son coin, son style — là où
/// [`draw_missing_image`] l'écrit, et le dessin vectoriel avec lui. **S'il ne tient pas dans son
/// cadre, il se tait** : il déborderait sur le canevas, ou la texture le couperait au milieu d'un
/// mot (Q18 : « La photo d'Aigle Émeraude, hors ligne » est plus long qu'un identifiant).
pub(super) fn libelle(
    typography: &Typography,
    theme: &Theme,
    (at, size): ((f32, f32), (f32, f32)),
    texte: &str,
) -> Option<((f32, f32), TextStyle)> {
    let style = TextStyle {
        size: 12.0,
        color: theme.text_muted,
        face: Face::Regular,
    };
    let (marge, demi) = (10.0, style.size / 2.0);
    let (largeur, _) = typography.measure_text(texte, style.size, style.face);
    let tient = largeur + 2.0 * marge <= size.0 && style.size + marge <= size.1;
    tient.then_some(((at.0 + marge, at.1 + size.1 / 2.0 - demi), style))
}

/// **Le cadre d'une photo en chemin, en formes** (fiche 73) : celui de [`draw_missing_image`] —
/// le même rectangle tourné, son trait d'un pixel élargi par le même traceur, son libellé —, que
/// la carte dessine de près au lieu d'en agrandir l'image.
pub(in crate::renderer) fn cadre_manquant_en_vecteurs(
    kit: PaintKit<'_>,
    v: &mut crate::renderer::vectoriel::Releve,
    (at, size): ((f32, f32), (f32, f32)),
    (cadre, rotation): (&Cadre, f64),
) {
    use crate::renderer::vectoriel::Vectoriel;
    let texte = cadre.texte.as_str();
    let Some(rect) = Rect::from_xywh(at.0, at.1, size.0, size.1) else {
        return;
    };
    let ts = rotation_at(rotation, at, size);
    let path = PathBuilder::from_rect(rect);
    if let Some(plein) = path.clone().transform(ts) {
        v.chemin(&plein, kit.theme.bg_hover);
    }
    let (stroke, couleur) = trait_du_cadre(kit.theme, cadre);
    // Le tireté coupé à ce qui se voit, comme sur le processeur (🐞 181).
    let morceaux = match tirets_du_cadre(cadre) {
        Some(tirets) => crate::portee::tiretes(&path, &stroke, tirets, ts, (v.ecran(), 0.0)),
        None => vec![(std::borrow::Cow::Borrowed(&path), stroke)],
    };
    for (morceau, stroke) in morceaux {
        // `Path::stroke` ignore les tirets : tiny-skia ne les découpe qu'en peignant des pixels
        // (`stroke_path`). En formes, on les découpe d'abord (🐞 186 : un trait plein, sinon).
        let morceau = match &stroke.dash {
            Some(tirets) => morceau.dash(tirets, 1.0),
            None => Some(morceau.into_owned()),
        };
        let trait_ = morceau.and_then(|m| m.stroke(&stroke, 1.0));
        if let Some(trait_) = trait_.and_then(|t| t.transform(ts)) {
            v.chemin(&trait_, couleur);
        }
    }
    if let Some((at, style)) = libelle(kit.typography, kit.theme, (at, size), texte) {
        v.texte(kit.typography, at, texte, style);
    }
}

/// **Le trait d'un cadre en chemin**, le même pour les deux voies : gris, d'un pixel ; rouge et
/// pointillé quand son fichier est introuvable (ABSENT-1 ; « liens rompus : bordure pointillée
/// rouge », fiche 08 § 8). Les tirets se comptent en pixels de l'écran, à tout zoom.
fn trait_du_cadre(theme: &Theme, cadre: &Cadre) -> (Stroke, Color) {
    let stroke = Stroke {
        width: 1.0,
        ..Default::default()
    };
    let couleur = if cadre.introuvable {
        theme.danger
    } else {
        theme.border_accent
    };
    (stroke, couleur)
}

/// Les tirets (trait, vide) du cadre, en pixels de l'écran : seulement quand le fichier manque.
/// Ils passent par la porte qui les coupe à ce qui se voit (🐞 181).
fn tirets_du_cadre(cadre: &Cadre) -> Option<(f32, f32)> {
    cadre.introuvable.then_some((4.0, 3.0))
}

/// La transformation qui fait tourner une boîte écran autour de son propre centre.
///
/// Un seul endroit où l'angle devient une matrice : la texture, son carré de remplacement et
/// son cadre de sélection tournent donc exactement pareil, par construction.
fn rotation_at(rotation: f64, at: (f32, f32), size: (f32, f32)) -> Transform {
    if rotation == 0.0 {
        return Transform::identity();
    }
    Transform::from_rotate_at(
        rotation.to_degrees() as f32,
        at.0 + size.0 / 2.0,
        at.1 + size.1 / 2.0,
    )
}

/// Débord du cadre de sélection autour de la texture, en pixels logiques (fiche 06 § 4.2).
const IMAGE_SELECTION_INSET: f32 = 3.0;
/// Épaisseur du cadre de sélection, en pixels logiques (fiche 06 § 4.2).
const IMAGE_SELECTION_STROKE: f32 = 1.25;

/// **Les cadres de sélection des images** — fiche 06 § 4.2 : un liseré blanc pur à 0,80,
/// débordant de 3 px, épais de 1,25 px à l'écran quel que soit le zoom ; celui d'une image
/// verrouillée prend l'encre de l'alerte. Aucun néon : le contour se lit sur une image claire
/// par le liseré des poignées, sur le fond noir par le blanc.
///
/// # Un cadre droit est quatre filets, et un filet ne s'anti-crénèle pas
///
/// Chaque cadre passait par le contour anti-crénelé du rastériseur : 40 µs pièce, presque tout
/// de mise en place, 9,9 ms pour 243 photos sélectionnées (`bench_ornements`). Réunis en un
/// seul tracé, ils coûtaient encore cinq à sept millisecondes : un contour qui couvre l'écran se
/// balaie ligne par ligne, quatre sous-lignes par pixel. Or un cadre **droit** n'a aucun bord
/// oblique — c'est exactement le cas de SCALE-3, où l'anti-crénelage n'apporte rien et coûte
/// tout. Il se pose donc en quatre filets sur la grille, de l'épaisseur entière la plus proche
/// de 1,25 px : un pixel, net.
///
/// Un cadre **penché** garde le contour : ses bords sont obliques. Il entre dans un seul tracé
/// par ses quatre coins tournés — une rotation ne déforme rien, donc tourner le rectangle puis
/// le border revient à border le rectangle puis le tourner.
pub(super) struct Cadres {
    /// Les cadres droits, en rectangles écran, leur épaisseur, et s'ils sont verrouillés.
    droits: Vec<(Rect, f32, bool)>,
    /// Les cadres penchés, chacun son tracé et son épaisseur — rares, et chacun à sa taille.
    penches: Vec<(tiny_skia::Path, f32, bool)>,
    /// L'échelle, qui dit la densité (DPI-1) et la place de chaque nœud à l'écran.
    scale: WorldScale,
}

impl Cadres {
    /// Des cadres à poser à cette échelle.
    pub(super) fn a_l_echelle(scale: WorldScale) -> Self {
        Self {
            droits: Vec::new(),
            penches: Vec::new(),
            scale,
        }
    }

    /// Ajoute le cadre d'une image posée sur la boîte écran `(sx, sy, sw, sh)`.
    pub(super) fn ajouter(
        &mut self,
        img: &glucose_core::types::BoardImage,
        (sx, sy, sw, sh): (f32, f32, f32, f32),
    ) {
        // Débord et trait suivent la place du nœud à l'écran, comme ses poignées (POIGNEE-1).
        let part = part_des_ornements(self.scale, (sw, sh));
        let d = self.scale.screen(IMAGE_SELECTION_INSET) * part;
        let epaisseur = self.scale.screen(IMAGE_SELECTION_STROKE) * part;
        let (at, size) = ((sx - d, sy - d), (sw + 2.0 * d, sh + 2.0 * d));
        if img.rotation == 0.0 {
            if let Some(rect) = Rect::from_xywh(at.0, at.1, size.0, size.1) {
                self.droits.push((rect, epaisseur, img.locked));
            }
            return;
        }
        // Le cadre épouse le nœud : il tourne avec lui, autour du même centre.
        let mut coins = [
            tiny_skia::Point::from_xy(at.0, at.1),
            tiny_skia::Point::from_xy(at.0 + size.0, at.1),
            tiny_skia::Point::from_xy(at.0 + size.0, at.1 + size.1),
            tiny_skia::Point::from_xy(at.0, at.1 + size.1),
        ];
        rotation_at(img.rotation, at, size).map_points(&mut coins);
        let mut trace = PathBuilder::new();
        trace.move_to(coins[0].x, coins[0].y);
        for c in &coins[1..] {
            trace.line_to(c.x, c.y);
        }
        trace.close();
        if let Some(chemin) = trace.finish() {
            self.penches.push((chemin, epaisseur, img.locked));
        }
    }

    /// Pose tous les cadres ajoutés : les droits en filets, les penchés en un tracé par encre.
    pub(super) fn poser(self, (pixmap, prises): (&mut PixmapMut, Option<&Prises>), theme: &Theme) {
        let encres = [theme.selection_frame, theme.alert];
        for (rect, epaisseur, verrouille) in self.droits {
            let toile = Toile::du_choix(&mut *pixmap, prises);
            poser_un_cadre_droit(toile, (rect, epaisseur), encres[usize::from(verrouille)]);
        }
        for (chemin, epaisseur, verrouille) in self.penches {
            let stroke = Stroke {
                width: epaisseur,
                ..Default::default()
            };
            let mut paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            paint.set_color(encres[usize::from(verrouille)]);
            pixmap.tracer(&chemin, &paint, &stroke, Transform::identity());
        }
    }
}

/// **Un cadre droit en quatre filets sur la grille**, centrés sur le bord du rectangle comme
/// l'était le contour : le liseré déborde d'une demi-épaisseur au-dehors et mord d'autant
/// au-dedans. Les filets ne se chevauchent pas — une encre à 0,80 posée deux fois aux coins
/// y serait plus claire.
///
/// **Plus fin qu'un pixel, il s'estompe au lieu de disparaître** (POIGNEE-1) : un trait de
/// 0,2 px couvre le cinquième d'un pixel, il en reçoit donc le cinquième de l'encre — ce que
/// l'anti-crénelage aurait donné, sans en payer le prix. La sélection reste lisible de loin,
/// sans faire de grille.
fn poser_un_cadre_droit(
    mut toile: Toile,
    (rect, epaisseur): (Rect, f32),
    mut encre: tiny_skia::Color,
) {
    if epaisseur < 1.0 {
        encre.apply_opacity(epaisseur);
    }
    let e = epaisseur.round().max(1.0);
    let (x, y) = ((rect.x() - e / 2.0).round(), (rect.y() - e / 2.0).round());
    let (l, h) = ((rect.width() + e).round(), (rect.height() + e).round());
    if l <= 2.0 * e || h <= 2.0 * e {
        return;
    }
    for (fx, fy, fl, fh) in [
        (x, y, l, e),
        (x, y + h - e, l, e),
        (x, y + e, e, h - 2.0 * e),
        (x + l - e, y + e, e, h - 2.0 * e),
    ] {
        if let Some(filet) = Rect::from_xywh(fx, fy, fl, fh) {
            toile.rectangle(filet, encre);
        }
    }
}

/// **Une image visible, et sa boite a l'ecran** : `(x, y, largeur, hauteur)` en pixels.
pub(in crate::renderer) type Posee<'a> =
    (&'a glucose_core::types::BoardImage, (f32, f32, f32, f32));

/// Ce que les images portent en plus de leurs pixels, et qui n'appartient pas au document :
/// les cadres de selection, les poignees, les jauges de domaines -- pour toutes les images
/// visibles d'un coup, chacune avec sa boite a l'ecran.
///
/// Appelable a part de la pose, parce que les tuiles ne les contiennent pas (voir
/// [`PasseImages::en_tuile`]) : quand l'ecran se compose depuis la grille, ils se dessinent
/// ensuite, en direct, par-dessus.
///
/// # Toutes ensemble, et dans cet ordre
///
/// Les cadres d'abord, en un trace ; les poignees ensuite, qui se posent SUR le cadre de leur
/// image ; les jauges enfin. Image par image, les dix-sept appels d'une photo selectionnee
/// coutaient 21,6 ms pour 243 photos (`bench_ornements`) -- le poste qui faisait tomber le
/// tempo a 48 images par seconde sur la longue session du 23/09.
pub(in crate::renderer) fn draw_image_ornaments(
    kit: PaintKit<'_>,
    pixmap: &mut PixmapMut,
    store: &Store,
    scale: WorldScale,
    images: &[Posee<'_>],
) {
    // La selection se lit une fois : la chercher dans une liste pour chaque image faisait
    // autant de comparaisons que le produit des deux.
    let choisies: std::collections::HashSet<&str> = store
        .selected_image_ids
        .iter()
        .map(String::as_str)
        .collect();
    let selectionnees = || {
        images
            .iter()
            .filter(|(img, _)| choisies.contains(img.id.as_str()))
    };
    let mut cadres = Cadres::a_l_echelle(scale);
    for (img, ecran) in selectionnees() {
        cadres.ajouter(img, *ecran);
    }
    cadres.poser((&mut *pixmap, kit.prises), kit.theme);
    // Une image verrouillee se signale par la couleur de son cadre et par l'absence de ses
    // poignees (fiche 06 § 4.3) : les deux disent le meme fait, l'un de loin, l'autre au
    // moment ou la main cherche une prise.
    // En groupe, les poignées sont celles du groupe (fiche 53 § 10).
    let seules = store
        .emprise_du_groupe(&store.project.active_board_id)
        .is_none();
    for (img, ecran) in selectionnees().filter(|(img, _)| !img.locked && seules) {
        let toile = Toile::du_choix(&mut *pixmap, kit.prises);
        draw_rotated_handles(toile, kit.theme, scale, *ecran, &Handle::ALL, img.rotation);
    }
    for (img, (sx, sy, _, _)) in images {
        draw_domain_gauge(
            kit.typography,
            kit.tints,
            pixmap,
            scale,
            ((*sx, *sy), store.presence(img.regard())),
            &img.domains,
        );
    }
}

#[cfg(test)]
mod tests_181 {
    use super::*;

    /// **🐞 181 — le cadre tireté d'une photo introuvable, vu de très près** (fiche 417) : un cadre
    /// de 10⁷ pixels (cinq millions de tirets) dont le bord du haut traverse l'écran y montre ses
    /// tirets rouges. tiny-skia refusait le tireté entier, et le bord disparaissait sans un mot.
    #[test]
    fn bug_181_le_cadre_d_une_photo_absente_garde_ses_tirets() {
        let (theme, typo) = (Theme::dark(), crate::typography::Typography::new());
        let mut image = tiny_skia::Pixmap::new(400, 300).expect("une image");
        let cadre = Cadre {
            texte: String::new(),
            introuvable: true,
        };
        let (at, cote) = ((-5.0e6, 100.0), (1.0e7, 1.0e7));
        draw_missing_image(&typo, &theme, &mut image.as_mut(), at, cote, &cadre, 0.0);
        let rouge = theme.danger.to_color_u8();
        let tirets = (0..400)
            .filter(|&x| {
                let p = image.pixel(x, 99).expect("dans l'image").demultiply();
                p.alpha() > 100 && p.red().abs_diff(rouge.red()) < 40
            })
            .count();
        // Quatre pixels sur sept : (4, 3). Le trait, à cheval sur les rangs 99 et 100, couvre la moitié
        // du rang 99, au-dessus du fond du cadre.
        assert!(
            (200..260).contains(&tirets),
            "le bord du haut, tireté : {tirets} pixels rouges sur 400"
        );
    }

    /// **🐞 181 — le même cadre, sur la voie vectorielle** : la
    /// carte graphique reçoit les tirets du bord du haut, un contour par tiret — pas un trait
    /// plein, pas rien. Chaque appelant passe par la coupe, et chacun a son épreuve.
    #[test]
    fn bug_181_le_cadre_absent_en_vecteurs_garde_ses_tirets() {
        use crate::present::formes_gpu::{Genre, Source};
        let renderer = crate::renderer::Renderer::new();
        let kit = renderer.kit();
        let cadre = Cadre {
            texte: String::new(),
            introuvable: true,
        };
        let mut releve = crate::renderer::vectoriel::Releve::nouveau((400.0, 300.0));
        let (at, cote) = ((-5.0e6, 100.0), (1.0e7, 1.0e7));
        cadre_manquant_en_vecteurs(kit, &mut releve, (at, cote), (&cadre, 0.0));
        let rouge = kit.theme.danger;
        let encre = [rouge.red(), rouge.green(), rouge.blue()].map(|c| c * rouge.alpha());
        let tirets: usize = (releve.primitives.iter())
            .filter(|p| p.couleur[..3] == encre)
            .map(|p| match &p.genre {
                Genre::Courbes {
                    source: Source::Contours(_, contours),
                    ..
                } => contours.len(),
                _ => 0,
            })
            .sum();
        // 400 px de bord à un tiret tous les 7 px : 57, à un près de chaque côté de l'écran.
        assert!(
            (50..=70).contains(&tirets),
            "le bord du haut, en tirets : {tirets} contours rouges"
        );
    }
}
