//! **Les photos du SVG, à 100 % ou aux originaux** (fiche 210 ; demande du 15/10, fiche 71 :
//! « d'accord avec le système qui permettrait à l'utilisateur de TOUJOURS CHOISIR »).
//!
//! Le SVG porte les octets d'origine de chaque photo (fiche 69) : il se suffit, et chaque photo
//! reste nette au zoom — mais une photo de quatre mille pixels posée à six cents unités y pèse
//! sept fois ce qu'on en voit (son document de 5 Mo donnait un SVG de 6,9 Mo, fiche 71 § 7).
//! **À 100 %**, chaque photo n'y garde que les pixels qu'on voit à 100 % — ceux de l'export en
//! image à 100 %, le même mot (fiche 207) : réduite à sa densité ([`BoardImage::pixels_par_unite`]),
//! jamais agrandie. Affinity fait de même à l'export SVG (« Downsample images », au-delà d'une
//! résolution, et « Allow JPEG compression ») ; Inkscape n'offre rien, et l'on y réduit ses
//! photos une à une (Extensions › Raster › Resample).
//!
//! **Le cadre ne change pas** : la photo réduite garde sa boîte, son recadrage et sa rotation —
//! seuls ses octets changent. Opaque, elle s'écrit en JPEG ; transparente, en PNG — le JPEG ne
//! porte pas de transparence. **Jamais plus lourde que l'originale** : si la réduire ne l'allège pas,
//! elle garde ses octets. Une image animée (GIF) les garde aussi : la réduire l'arrêterait.
//!
//! **La question ne se pose que si une photo est montrée plus petite que ses pixels** ; elle dit
//! combien de pixels de photos chaque réponse écrit
//! ([`glucose_core::store::Store::les_pixels_des_photos`]). **Entrée garde les originaux** : c'était le
//! SVG de toujours.

use super::super::Format;
use crate::app::GlucoseApp;
use crate::renderer::photo::orientation::decodee_debout;
use crate::ui::question::{Precision, Question, Reponse, Suite};
use glucose_core::types::BoardImage;
use std::path::PathBuf;

/// **Les octets de chaque photo** dans un SVG.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Photos {
    /// Les pixels qu'on voit à 100 % : réduite à sa densité, si elle en a plus d'un par unité.
    ACent,
    /// Ses octets d'origine — le SVG de toujours.
    Originaux,
}

/// Le rang de chaque réponse.
const CENT: usize = 0;
const ORIGINAUX: usize = 1;

/// **La qualité d'un JPEG réduit** : celle que GIMP propose par défaut à l'export (90) — un
/// nombre emprunté, pas mesuré ici.
const QUALITE_JPEG: u8 = 90;

/// **La photo réduite**, si elle a plus d'un pixel par unité, se lit, n'est pas animée, et que
/// la réduire l'allège ; sinon `None` : elle garde ses octets.
pub fn reduire(img: &BoardImage, octets: &[u8]) -> Option<Vec<u8>> {
    let densite = img.pixels_par_unite();
    if densite <= 1.0 || octets.starts_with(b"GIF8") {
        return None;
    }
    let lue = lire(octets)?;
    let cote = |c: u32| ((f64::from(c) / densite).round() as u32).max(1);
    let (largeur, hauteur) = (cote(lue.width()), cote(lue.height()));
    let petite = lue.resize_exact(largeur, hauteur, image::imageops::FilterType::Lanczos3);
    let mut sortie = Vec::new();
    let transparente = petite.color().has_alpha() && petite.to_rgba8().pixels().any(|p| p[3] < 255);
    if transparente {
        let curseur = &mut std::io::Cursor::new(&mut sortie);
        petite.write_to(curseur, image::ImageFormat::Png).ok()?;
    } else {
        let encodeur =
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut sortie, QUALITE_JPEG);
        petite.to_rgb8().write_with_encoder(encodeur).ok()?;
    }
    (sortie.len() < octets.len()).then_some(sortie)
}

/// L'image entière, si cet appareil a la mémoire de la réduire : elle, puis sa copie.
fn lire(octets: &[u8]) -> Option<image::DynamicImage> {
    use crate::renderer::atelier::admission;
    let lecteur = image::ImageReader::new(std::io::Cursor::new(octets)).with_guessed_format();
    let (l, h) = lecteur.ok()?.into_dimensions().ok()?;
    let pic = admission::pic(octets.len() as u64, (l, h)).saturating_mul(2);
    let porte = admission::de_la_machine();
    let lue = porte.au_premier_etage(&[pic], |_, _| decodee_debout(octets).ok());
    lue.ok()
}

/// « 12,4 millions de pixels », « 48 millions de pixels », « 840 000 pixels », « 400 pixels ».
fn en_pixels(n: f64) -> Precision {
    let texte = if n >= 1e6 {
        let millions = format!("{:.1}", n / 1e6);
        let millions = millions
            .strip_suffix(".0")
            .unwrap_or(&millions)
            .replace('.', ",");
        format!("{millions} millions de pixels")
    } else {
        let n = n.round() as u64;
        match n / 1000 {
            0 => format!("{n} pixels"),
            milliers => format!("{milliers} {:03} pixels", n % 1000),
        }
    };
    Precision {
        texte,
        introuvable: false,
        eclats: Vec::new(),
        rails: Vec::new(),
        groupe: None,
        dessous: false,
        tuile: None,
    }
}

/// **La question** : les deux réponses, chacune avec les pixels de photos qu'elle écrit, et
/// « Annuler ». Entrée garde les originaux.
pub fn question(format: Format, (cent, originaux): (f64, f64)) -> Question {
    Question {
        titre: match format {
            Format::Html => "Exporter en page web",
            _ => "Exporter en SVG",
        }
        .into(),
        texte: "Une photo y est montrée plus petite que ses pixels. À 100 %, chaque photo garde \
                ceux qu'on voit, et le fichier s'allège ; aux originaux, elle garde tous les siens, \
                nette au zoom."
            .into(),
        choix: vec![
            ("À 100 %".into(), Reponse::Choix(CENT)),
            ("Aux originaux".into(), Reponse::Choix(ORIGINAUX)),
            ("Annuler".into(), Reponse::Annuler),
        ],
        focus: ORIGINAUX,
        precisions: vec![
            (Reponse::Choix(CENT), en_pixels(cent)),
            (Reponse::Choix(ORIGINAUX), en_pixels(originaux)),
        ],
        ..Default::default()
    }
}

impl GlucoseApp {
    /// **Exporter en SVG ou en page** : la question si les deux réponses diffèrent — une photo
    /// est réduite —, sinon l'export tout de suite, aux originaux : il n'y a rien à choisir.
    /// Rien, et pourquoi, pendant un autre export ou pour un tableau vide.
    pub(crate) fn exporter_avec_des_photos(&mut self, chemin: PathBuf, format: Format) {
        let Some(scene) = self.scene_a_exporter() else {
            return;
        };
        let pixels = scene.store.les_pixels_des_photos();
        if pixels.0 < pixels.1 {
            let suite = Suite::ExporterLesPhotos(chemin, format);
            self.demander(question(format, pixels), suite);
        } else {
            self.lancer_le_vectoriel(scene, (chemin, format), Photos::Originaux);
        }
    }

    /// **La réponse** : l'export se lance, ses photos comme on l'a choisi. Le tableau se relit
    /// à ce moment-là — une IA a pu le changer pendant la question.
    pub(crate) fn exporter_les_photos(&mut self, chemin: PathBuf, format: Format, r: Reponse) {
        let photos = match r {
            Reponse::Choix(CENT) => Photos::ACent,
            Reponse::Choix(ORIGINAUX) => Photos::Originaux,
            _ => return,
        };
        if let Some(scene) = self.scene_a_exporter() {
            self.lancer_le_vectoriel(scene, (chemin, format), photos);
        }
    }
}

#[cfg(test)]
mod tests;
