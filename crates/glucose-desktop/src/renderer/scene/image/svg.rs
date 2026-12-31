//! **Les images en SVG** (P5, fiche 69) : la sœur de [`super::draw_images`] — chaque image à sa
//! boîte, ses octets en `data:`, son recadrage et sa rotation dits comme le rendu les dit.
//!
//! Le recadrage (RECADRAGE-1) ne se recalcule pas : la source se pose sur sa boîte agrandie
//! ([`super::boite_source`], la loi même du rendu), à la part que ses octets en portent, découpée
//! par la boîte du nœud ; le tout tourne autour du centre du nœud. Une image dont les octets ne se lisent pas laisse un
//! cadre gris à sa place — elle n'est pas oubliée, elle manque.

use super::prevision::boite_ecran;
use crate::params::ViewPass;
use crate::persist::photo_cadree::{Part, Sortie};
use crate::renderer::svg::{base64, n, Svg};
use glucose_core::store::Store;
use glucose_core::types::BoardImage;

/// Le type d'image que ces octets portent, lu dans leurs premiers octets.
pub fn type_d_image(octets: &[u8]) -> Option<&'static str> {
    if octets.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("image/png")
    } else if octets.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if octets.starts_with(b"GIF8") {
        Some("image/gif")
    } else if octets.starts_with(b"RIFF") && octets.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else if octets.starts_with(b"BM") {
        Some("image/bmp")
    } else {
        None
    }
}

/// **La rotation et le miroir d'une image**, autour du centre `(cx, cy)` de sa boîte à l'écran —
/// l'attribut `transform`, ou rien. SVG applique la liste de droite à gauche : le miroir d'abord,
/// puis la rotation, l'ordre du modèle (MIROIR-1).
fn pose_en_svg(img: &BoardImage, (cx, cy): (f32, f32)) -> String {
    let mut pose = Vec::new();
    if img.rotation != 0.0 {
        let angle = n(img.rotation.to_degrees() as f32);
        pose.push(format!("rotate({angle} {} {})", n(cx), n(cy)));
    }
    if img.miroir {
        pose.push(format!(
            "translate({} {}) scale(-1 1) translate({} {})",
            n(cx),
            n(cy),
            n(-cx),
            n(-cy)
        ));
    }
    if pose.is_empty() {
        String::new()
    } else {
        format!(r#" transform="{}""#, pose.join(" "))
    }
}

/// **Écrit chaque image visible** ; `octets` rend ceux d'une image, s'ils se lisent, et la part d'elle qu'ils portent.
pub(in crate::renderer) fn images_en_svg(
    pass: ViewPass<'_>,
    svg: &mut Svg,
    octets: &mut dyn FnMut(&BoardImage) -> Option<Sortie>,
) {
    let Some(board) = pass.board else {
        return;
    };
    for img in pass.visibles_de(board).images() {
        let ecran = boite_ecran(img, &pass);
        let (x, y, l, h) = ecran;
        let tourne = pose_en_svg(img, (x + l / 2.0, y + h / 2.0));
        let lu = octets(img).and_then(|(o, part)| Some((type_d_image(&o)?, o, part)));
        let Some((genre, octets, part)) = lu else {
            svg.poser(&format!(
                r##"<rect x="{}" y="{}" width="{}" height="{}" fill="#262626" stroke="#555" stroke-width="1"{tourne}/>"##,
                n(x), n(y), n(l), n(h)
            ));
            continue;
        };
        let (vx, vy, vl, vh) = la_part(super::boite_source(img, ecran), part);
        let decoupe = svg.nom("cadre");
        svg.definir(&format!(
            r#"<clipPath id="{decoupe}"><rect x="{}" y="{}" width="{}" height="{}"/></clipPath>"#,
            n(x),
            n(y),
            n(l),
            n(h)
        ));
        // En pixels nets (fiche 214) : `pixelated` grossit au plus proche et réduit comme
        // d'habitude — notre loi, dite par CSS ; `optimizeSpeed` pour les lecteurs SVG 1.1.
        let nets = if img.pixels_nets {
            r#" image-rendering="optimizeSpeed" style="image-rendering:pixelated""#
        } else {
            ""
        };
        let gris = if img.gris {
            filtre_gris(svg)
        } else {
            String::new()
        };
        // Son opacité (fiche 216) : une matière de l'image, que l'export garde — à la différence
        // des lentilles, qu'il ne montre jamais.
        let opacite = if img.opacite < 255 {
            format!(r#" opacity="{}""#, n(img.opacite()))
        } else {
            String::new()
        };
        svg.poser(&format!(
            r#"<g clip-path="url(#{decoupe})"{tourne}{opacite}><image x="{}" y="{}" width="{}" height="{}" preserveAspectRatio="none"{nets}{gris} xlink:href="data:{genre};base64,{}"/></g>"#,
            n(vx), n(vy), n(vl), n(vh), base64(&octets)
        ));
    }
}

/// Où cette part de la source se pose, quand la source entière a cette boîte.
fn la_part((x, y, l, h): (f32, f32, f32, f32), part: Part) -> (f32, f32, f32, f32) {
    let (px, py, pl, ph) = part;
    let long = |cote: f32, part: f64| (f64::from(cote) * part) as f32;
    (x + long(l, px), y + long(h, py), long(l, pl), long(h, ph))
}

/// **Le filtre des niveaux de gris** (fiche 215), posé dans les définitions : `saturate` à 0
/// travaille en `linearRGB` — la luminance relative en lumière linéaire, la loi de
/// [`glucose_core::couleur::gris`]. Rend l'attribut qui l'applique.
fn filtre_gris(svg: &mut Svg) -> String {
    let nom = svg.nom("gris");
    svg.definir(&format!(
        r#"<filter id="{nom}" color-interpolation-filters="linearRGB"><feColorMatrix type="saturate" values="0"/></filter>"#
    ));
    format!(r#" filter="url(#{nom})""#)
}

/// **Les réglettes des images visibles** — au-dessus de tout, comme les ornements des photos
/// au canevas (ORNEMENTS-1) : le même dessin ([`crate::renderer::domain::reglette`]).
pub(in crate::renderer) fn reglettes_des_images_en_svg(
    (typographie, tints): (
        &crate::typography::Typography,
        &crate::renderer::domain::DomainTints,
    ),
    (_, pass): (&Store, ViewPass<'_>),
    svg: &mut Svg,
) {
    let Some(board) = pass.board else {
        return;
    };
    let mut vecteurs = crate::renderer::surface::Vecteurs { svg, typographie };
    for img in pass.visibles_de(board).images() {
        let (x, y, _, _) = boite_ecran(img, &pass);
        let coin = (x, y);
        crate::renderer::domain::reglette(&mut vecteurs, tints, pass.echelle(), coin, &img.domains);
    }
}
