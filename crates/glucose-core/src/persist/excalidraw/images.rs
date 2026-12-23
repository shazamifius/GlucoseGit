//! **Les photos d'un dessin** : ses octets sont dans le fichier, en base64, une fois pour toutes les
//! copies.

use super::ranger::Plan;
use super::{nom, omettre, post_it, Dedans, Element, Lecture, Matiere, Sorte, IMAGE_ABSENTE};
use crate::encodage::base64;
use crate::persist::tauri::Valeur;
use crate::types::{Annotation, BoardImage, Recadrage, Retournement};
use std::collections::HashMap;
use std::sync::Arc;

/// L'habit de ce qui tient la place d'une image perdue : le neutre d'un fichier qu'on dépose.
const HABIT: (&str, &str) = ("#1a1a2e", "#cccccc");

impl Lecture<'_> {
    /// Les photos ; ce qui n'a plus ses octets laisse un post-it à sa place, où ses flèches tiennent.
    pub(super) fn les_images(
        &mut self,
        fichiers: Option<&Valeur>,
        plan: &Plan,
        perdues: &mut Vec<Annotation>,
    ) -> Vec<Dedans> {
        let mut lus: HashMap<&str, Option<Arc<Vec<u8>>>> = HashMap::new();
        let mut photos = Vec::new();
        for i in 0..self.els.len() {
            let e = &self.els[i];
            if e.sorte != Sorte::Image {
                continue;
            }
            let octets = e.v.texte("fileId").and_then(|f| {
                let lire = || Some(Arc::new(les_octets(fichiers?.champ(f)?)?));
                lus.entry(f).or_insert_with(lire).clone()
            });
            let (r, membrane) = (self.grandi(e.r), self.membrane(plan, i, e.r).map(nom));
            let Some(octets) = octets else {
                omettre(&mut self.omis, IMAGE_ABSENTE);
                let habit = (HABIT.0.to_string(), Some(HABIT.1.to_string()));
                let mut a = post_it(nom(i), "image absente".into(), r, habit);
                a.set_membrane_id(membrane);
                perdues.push(a);
                continue;
            };
            let c = r.center();
            let mut image = BoardImage::new(nom(i), c.x, c.y, r.width, r.height);
            image.membrane_id = membrane;
            image.source_url = e.lien().map(str::to_string);
            montrer(e, &mut image);
            photos.push(Dedans {
                image,
                matiere: Matiere::Octets(octets),
            });
        }
        photos
    }
}

fn les_octets(fichier: &Valeur) -> Option<Vec<u8>> {
    let (_, charge) = fichier.texte("dataURL")?.split_once(";base64,")?;
    base64(charge).filter(|o| !o.is_empty())
}

/// Son cadrage, son miroir, son angle et son opacité.
fn montrer(e: &Element, image: &mut BoardImage) {
    if let Some(c) = e.v.champ("crop") {
        let part = |de: &str, sur: &str| Some(c.nombre(de)? / c.nombre(sur).filter(|n| *n > 0.0)?);
        let marges = (|| {
            let (g, h) = (part("x", "naturalWidth")?, part("y", "naturalHeight")?);
            let (l, b) = (
                part("width", "naturalWidth")?,
                part("height", "naturalHeight")?,
            );
            Some((g, h, 1.0 - g - l, 1.0 - h - b))
        })();
        if let Some((g, h, d, b)) = marges {
            image.crop = Recadrage::depuis_les_marges(g, h, d, b);
        }
    }
    let sens = |rang: usize| super::reel(e.v.liste("scale").get(rang)).is_some_and(|s| s < 0.0);
    for (rang, retournement) in [(0, Retournement::Horizontal), (1, Retournement::Vertical)] {
        if sens(rang) {
            image.retourner(retournement);
        }
    }
    image.rotation = crate::rotate::normalize(image.rotation + e.angle);
    if let Some(o) = e.v.nombre("opacity") {
        image.opacite = BoardImage::opacite_permise(o / 100.0);
    }
}
