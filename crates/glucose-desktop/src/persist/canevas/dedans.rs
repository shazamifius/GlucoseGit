//! **Les images qu'un dessin porte en lui** (`.excalidraw`, fiche 522) : ses photos, dont on lit la
//! taille, et ses tracés, qui se peignent. Sur le fil qui lit, jamais celui de l'écran.

use crate::persist::objets::{Objets, Source};
use crate::portee::Portee;
use crate::renderer::richtext::{TextBox, TextMode};
use crate::renderer::{card, note, Renderer};
use glucose_core::persist::excalidraw::dessin::Trait;
use glucose_core::persist::excalidraw::{Dedans, Matiere, Mesure, Mesures};
use glucose_core::persist::json_canvas::{Canevas, Ne};
use glucose_core::types::Annotation;
use std::collections::HashMap;
use std::sync::Arc;
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform,
};

const ILLISIBLE: &str = "image que Glucose ne sait pas lire";
/// Combien de pixels par unité : un tracé se regarde de près sans s'épaissir.
const FINESSE: f64 = 2.0;
/// Ce que tous les tracés d'un dessin peignent ensemble, au plus, et le côté d'un seul : au-delà, ils
/// sont moins fins. Un fichier forgé demanderait sinon toute la mémoire.
const PIXELS_MAX: u32 = 128 << 20;
const COTE_MAX: f64 = 4096.0;

/// Comment les textes s'écrivent ici, lu là où ils se dessinent.
pub(super) fn mesures() -> Mesures {
    let (note, texte) = (note::sticky_text_box(0.0), card::text_box(0.0));
    let (x, y) = note::STICKY_TEXT_ORIGIN;
    let mesure = |b: TextBox, (x, y): (f32, f32)| Mesure {
        corps: b.body.into(),
        ligne: b.line_height.into(),
        marge: (x.into(), y.into()),
    };
    let carte = card::CardLayout::text_card(0.0, 0.0, 1);
    Mesures {
        note: mesure(note, (x, y)),
        texte: mesure(texte, (carte.pad_x, carte.pad_y)),
    }
}

/// La hauteur du papier qui montre ce texte en entier.
fn hauteur_du_papier(r: &Renderer, texte: &str, largeur: f64) -> f64 {
    let largeur = largeur as f32;
    let lignes = note::sticky_text_layout(&r.typography, texte, largeur).line_count();
    let ligne = note::sticky_text_box(largeur).line_height;
    f64::from((lignes.max(1) as f32 * ligne + 2.0 * note::STICKY_TEXT_ORIGIN.1).ceil())
}

/// **Tout se peint et se mesure** ; ce qui ne se lit pas laisse un post-it, où ses flèches tiennent.
pub(super) fn preparer(c: &mut Canevas) -> Vec<Ne> {
    let peints = (c.dedans.iter()).filter(|d| matches!(d.matiere, Matiere::Trace(_)));
    let surface: f64 = peints.map(|d| d.image.width * d.image.height).sum();
    let finesse = FINESSE.min((f64::from(PIXELS_MAX) / surface.max(1.0)).sqrt());
    let mut perdues = Vec::new();
    for mut d in std::mem::take(&mut c.dedans) {
        let octets = match &d.matiere {
            Matiere::Octets(o) => Some(o.clone()),
            Matiere::Trace(t) => peindre(t, (d.image.width, d.image.height), finesse).map(Arc::new),
        };
        let lue = octets.and_then(|o| Some((crate::dimensions::dimensions_des_octets(&o)?, o)));
        let Some(((l, h), octets)) = lue else {
            *c.omis.entry(ILLISIBLE).or_insert(0) += 1;
            perdues.push(Ne::Carte(Box::new(perdue(&d))));
            continue;
        };
        (d.image.original_width, d.image.original_height) = (f64::from(l), f64::from(h));
        d.matiere = Matiere::Octets(octets);
        c.dedans.push(d);
    }
    perdues
}

fn perdue(d: &Dedans) -> Annotation {
    let r = d.image.rect();
    let mut a = Annotation::sticky(d.image.id.clone(), r.left, r.top, ILLISIBLE);
    if let Annotation::Sticky {
        width,
        height,
        color,
        bg_color,
        ..
    } = &mut a
    {
        (*width, *height) = (Some(r.width), Some(r.height));
        *bg_color = Some(super::HABIT.0.to_string());
        *color = Some(super::HABIT.1.to_string());
    }
    a.set_membrane_id(d.image.membrane_id.clone());
    a
}

/// **Elles entrent au registre des objets**, le temps que le scribe les scelle ; deux copies de la même
/// ont la même clé.
pub(super) fn poser(c: &mut Canevas, objets: &Objets) -> Vec<Ne> {
    let maintenant = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let nanos = maintenant.unwrap_or_default().as_nanos();
    let mut cles = HashMap::new();
    let mut photos = Vec::new();
    for (i, d) in std::mem::take(&mut c.dedans).into_iter().enumerate() {
        let (mut image, Matiere::Octets(octets)) = (d.image, d.matiere) else {
            continue;
        };
        let cle = cles.entry(Arc::as_ptr(&octets)).or_insert_with(|| {
            let cle = format!("collee:{nanos}-{i}");
            objets.poser(&cle, Source::Memoire(octets.clone()));
            cle
        });
        image.src = Some(cle.clone());
        photos.push(Ne::Photo(Box::new(image)));
    }
    photos
}

/// **Aucun texte ne se coupe** : la vraie mise en page l'emporte sur l'estimation. Un post-it grandit
/// vers le bas ; un texte seul prend la largeur de sa plus longue ligne, autour du même centre.
pub(super) fn tenir_les_textes(c: &mut Canevas, r: &Renderer) {
    for a in c.cartes_a_mesurer() {
        match a {
            Annotation::Sticky {
                width: Some(l),
                height: Some(h),
                text,
                ..
            } => *h = h.max(hauteur_du_papier(r, text, *l)),
            Annotation::Text {
                x,
                width: Some(l),
                text,
                libre: libre @ true,
                ..
            } => {
                let polices = (&r.typography, &r.math, &r.mises_en_page);
                // Sa ligne ne se replie pas : elle tomberait sur ce qui est dessous.
                let borne = card::libre::LARGEUR_LIBRE.max(2.0 * *l as f32);
                let voulue = card::libre::largeur_jusqu_a(polices, text, TextMode::Rendered, borne);
                *libre = voulue < f64::from(card::libre::LARGEUR_LIBRE);
                *x += (*l - voulue) / 2.0;
                *l = voulue;
            }
            _ => {}
        }
    }
}

/// **Un tracé, peint sur du transparent**, en PNG.
fn peindre(traits: &[Trait], (largeur, hauteur): (f64, f64), finesse: f64) -> Option<Vec<u8>> {
    let e = finesse.min(COTE_MAX / largeur.max(hauteur));
    let cote = |c: f64| ((c * e).ceil() as u32).clamp(1, COTE_MAX as u32);
    let mut toile = Pixmap::new(cote(largeur), cote(hauteur))?;
    let place = Transform::from_scale(e as f32, e as f32);
    for t in traits {
        let Some(chemin) = chemin(t) else {
            continue;
        };
        if let Some(fond) = t.fond {
            toile.remplir(&chemin, &encre(fond), FillRule::EvenOdd, place);
        }
        if let Some(c) = t.encre {
            let l = t.epaisseur as f32;
            let plume = Stroke {
                width: l,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            match t.tirets {
                true => toile.tracer_tirets(&chemin, &encre(c), &plume, (4.0 * l, 4.0 * l), place),
                false => toile.tracer(&chemin, &encre(c), &plume, place),
            }
        }
    }
    toile.encode_png().ok()
}

fn encre((r, v, b): (u8, u8, u8)) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(Color::from_rgba8(r, v, b, 255));
    p.anti_alias = true;
    p
}

/// Ses points, reliés ; courbe, il passe par le milieu de chaque segment.
fn chemin(t: &Trait) -> Option<Path> {
    let p: Vec<(f32, f32)> = (t.points.iter())
        .map(|(x, y)| (*x as f32, *y as f32))
        .collect();
    let milieu = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    let (premier, dernier) = (*p.first()?, *p.last()?);
    let mut c = PathBuilder::new();
    if t.courbe && p.len() > 2 {
        let apres = if t.ferme { premier } else { dernier };
        let depart = if t.ferme {
            milieu(dernier, premier)
        } else {
            premier
        };
        c.move_to(depart.0, depart.1);
        for (i, a) in p.iter().enumerate() {
            let m = milieu(*a, p.get(i + 1).copied().unwrap_or(apres));
            c.quad_to(a.0, a.1, m.0, m.1);
        }
    } else {
        c.move_to(premier.0, premier.1);
        for a in &p[1..] {
            c.line_to(a.0, a.1);
        }
        if p.len() == 1 {
            // Un point, seul : une goutte d'encre, que son bout rond dessine.
            c.line_to(premier.0 + 0.01, premier.1);
        }
    }
    if t.ferme {
        c.close();
    }
    c.finish()
}

#[cfg(test)]
mod tests;
