//! **Une police, lue dans le programme, une lettre à la fois** (fiche 737, `decisions/31`).
//!
//! # FONTE-1 — une lettre se déplie la première fois qu'on la dessine
//!
//! `fontdue` transformait chaque signe de chaque police en segments dès l'ouverture, et les gardait tous : 47 Mo et 46 ms à chaque
//! lancement, sur une page vide aussi. Ouvrir une police, ici, c'est lire ses tables. **Une lettre dépliée se garde** : un zoom la
//! redemande à chaque image, à une taille neuve. Ce qui est tenu, ce sont donc les lettres qu'on a vues, et tous les fils les partagent.
//!
//! # FONTE-2 — au pixel près la même
//!
//! L'arithmétique est celle de `fontdue` 0.9.4, **récrite sans rien de dangereux et réduite à ce que nos polices demandent** : ses
//! segments (`contour.rs`), son remplissage (`couverture.rs`). L'ordre des additions y compte : il décide du dernier niveau de gris.
//! Les épreuves comparent les deux, image par image.
//!
//! *D'après `fontdue`, Copyright (c) 2019 Joe C (mooman219), sous licence Zlib (`assets/LICENSE-fontdue.txt`). Ce code est modifié :
//! ce n'est pas l'original.*
//!
//! # FONTE-3 — un fichier abîmé se refuse
//!
//! Une police viendra un jour de l'appareil. Illisible, [`Fonte::lire`] le dit ; lisible mais fausse, ses lettres sont vides ou
//! laides, et rien ne tombe.

mod contour;
mod couverture;

use contour::{Boite, Contour};
use std::sync::OnceLock;
use ttf_parser::{Face, FaceParsingError, GlyphId};

/// La boîte d'une lettre à ce corps, en pixels entiers depuis la plume et la ligne de base, l'ordonnée vers le haut ; et son avance.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Metrics {
    pub xmin: i32,
    pub ymin: i32,
    pub width: usize,
    pub height: usize,
    pub advance_width: f32,
}

/// Une ligne de cette police à ce corps : sa montante, sa descente (sous zéro), et de combien descend la suivante.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineMetrics {
    pub ascent: f32,
    pub descent: f32,
    pub new_line_size: f32,
}

/// **Une police** : sa lecture, les unités de son carré, et chaque lettre déjà vue.
pub struct Fonte {
    face: Face<'static>,
    par_em: f32,
    depliees: Box<[OnceLock<Box<Contour>>]>,
}

/// Une boîte dépliée, à ce corps : ses pixels entiers, et où la lettre commence dans le premier.
struct Cadre {
    metrics: Metrics,
    decalage: (f32, f32),
}

impl Fonte {
    pub fn lire(octets: &'static [u8]) -> Result<Self, FaceParsingError> {
        let face = Face::parse(octets, 0)?;
        let par_em = f32::from(face.units_per_em());
        let depliees = (0..face.number_of_glyphs())
            .map(|_| OnceLock::new())
            .collect();
        Ok(Self {
            face,
            par_em,
            depliees,
        })
    }

    /// Les unités du carré de la police : à ce corps, tout se lit tel qu'elle l'écrit.
    pub fn par_em(&self) -> f32 {
        self.par_em
    }

    /// Le glyphe de ce signe ; 0, celui du signe absent.
    pub fn indice(&self, signe: char) -> u16 {
        self.face.glyph_index(signe).map_or(0, |g| g.0)
    }

    /// De combien la plume avance après ce glyphe : rien ne se déplie pour le savoir.
    pub fn avance(&self, indice: u16, corps: f32) -> f32 {
        let unites = self.face.glyph_hor_advance(GlyphId(indice)).unwrap_or(0);
        corps / self.par_em * f32::from(unites)
    }

    /// La boîte de ce signe et son avance, sans son image.
    pub fn metrics(&self, signe: char, corps: f32) -> Metrics {
        self.metrics_de(self.indice(signe), corps)
    }

    pub fn metrics_de(&self, indice: u16, corps: f32) -> Metrics {
        self.cadre(self.deplier(indice).boite, indice, corps)
            .metrics
    }

    /// **L'image de ce glyphe** : sa boîte, et sa couverture de 0 à 255, rangée par rangée depuis le haut.
    pub fn image(&self, indice: u16, corps: f32) -> (Metrics, Vec<u8>) {
        let contour = self.deplier(indice);
        let Cadre { metrics, decalage } = self.cadre(contour.boite, indice, corps);
        let taille = (metrics.width, metrics.height);
        let image = couverture::remplir(contour, taille, corps / self.par_em, decalage);
        (metrics, image)
    }

    pub fn lignes(&self, corps: f32) -> LineMetrics {
        let [haut, bas, vide] = [
            self.face.ascender(),
            self.face.descender(),
            self.face.line_gap(),
        ]
        .map(i32::from);
        let echelle = corps / self.par_em;
        LineMetrics {
            ascent: haut as f32 * echelle,
            descent: bas as f32 * echelle,
            new_line_size: (haut - bas + vide) as f32 * echelle,
        }
    }

    /// Un indice que la police n'a pas ne dessine rien.
    fn deplier(&self, indice: u16) -> &Contour {
        let deplier = || contour::deplier(&self.face, GlyphId(indice), self.par_em);
        (self.depliees.get(usize::from(indice)))
            .map_or(&contour::VIDE, |d| d.get_or_init(|| Box::new(deplier())))
    }

    /// La lettre garde sa place exacte dans ses pixels : ses bords gauche et bas ne s'arrondissent pas, la boîte grandit.
    fn cadre(&self, b: Boite, indice: u16, corps: f32) -> Cadre {
        let echelle = corps / self.par_em;
        let [x, y, l, h] = [b.x, b.y, b.l, b.h].map(|v| v * echelle);
        let positif = |v: f32| if v.is_sign_negative() { v + 1.0 } else { v };
        let decalage = (
            positif(x.fract()),
            positif((1.0 - h.fract() - y.fract()).fract()),
        );
        let metrics = Metrics {
            xmin: x.floor() as i32,
            ymin: y.floor() as i32,
            width: (l + decalage.0).ceil() as usize,
            height: (h + decalage.1).ceil() as usize,
            advance_width: self.avance(indice, corps),
        };
        Cadre { metrics, decalage }
    }

    /// La boîte exacte de l'encre à ce corps, en fractions de pixel : gauche et largeur.
    #[cfg(test)]
    pub(super) fn encre(&self, indice: u16, corps: f32) -> (f32, f32) {
        let b = self.deplier(indice).boite;
        (b.x * (corps / self.par_em), b.l * (corps / self.par_em))
    }
}

#[cfg(test)]
mod tests;
