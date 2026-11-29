//! **Les niveaux gris des images montrées en niveaux de gris** (fiche 215), pour la voie
//! processeur.
//!
//! Griser la *destination* après coup serait faux : sous un pixel transparent, le dessous
//! passerait au gris avec. C'est donc la *source* qui se grise — le niveau de la pyramide qu'on
//! lit, copié une fois et gardé — et le report, le chemin exact et le rastériseur d'une image
//! penchée le lisent sans rien savoir. La carte graphique, elle, grise dans son nuanceur.
//!
//! Gardé par fichier et par niveau, comme une vignette par nœud : oublié dès qu'une image du rendu
//! ne l'a pas lu — le cache est borné par ce qui est à l'écran, sans nombre choisi. Refait quand la
//! pyramide change (une image redécodée en a une neuve).

use super::Numero;
use std::collections::HashMap;
use tiny_skia::{Pixmap, PixmapRef};

/// Un niveau gris : la génération de sa pyramide, la dernière image qui l'a lu, ses pixels.
struct Niveau {
    generation: u64,
    vu: u64,
    pixels: Pixmap,
}

#[derive(Default)]
pub struct Grises {
    niveaux: HashMap<(Numero, u32), Niveau>,
    image: u64,
}

impl Grises {
    /// Ouvre une image du rendu : ce que la précédente n'a pas lu s'oublie.
    pub fn ouvrir(&mut self) {
        let precedente = self.image;
        self.image += 1;
        self.niveaux.retain(|_, n| n.vu >= precedente);
    }

    /// **Le niveau `facteur` du fichier `numero`, gris** — copié de `niveau` la première fois, ou
    /// quand sa pyramide a changé.
    pub fn pour(
        &mut self,
        (numero, generation): (Numero, u64),
        (facteur, niveau): (u32, PixmapRef<'_>),
    ) -> PixmapRef<'_> {
        let image = self.image;
        let n = self
            .niveaux
            .entry((numero, facteur))
            .and_modify(|n| {
                if n.generation != generation || n.pixels.width() != niveau.width() {
                    *n = griser(generation, niveau);
                }
            })
            .or_insert_with(|| griser(generation, niveau));
        n.vu = image;
        n.pixels.as_ref()
    }

    /// Combien de niveaux gris sont gardés.
    pub fn gardes(&self) -> usize {
        self.niveaux.len()
    }
}

fn griser(generation: u64, niveau: PixmapRef<'_>) -> Niveau {
    let mut pixels = niveau.to_owned();
    for p in pixels.data_mut().as_chunks_mut::<4>().0 {
        *p = glucose_core::couleur::gris(*p);
    }
    Niveau {
        generation,
        vu: 0,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::Grises;
    use tiny_skia::Pixmap;

    fn uni([r, g, b]: [u8; 3]) -> Pixmap {
        let mut p = Pixmap::new(2, 2).expect("un pixmap");
        p.fill(tiny_skia::Color::from_rgba8(r, g, b, 255));
        p
    }

    /// **Un niveau gris suit sa pyramide, et s'oublie quand plus rien ne le lit** (fiche 215) :
    /// redécodée, la photo donne une pyramide neuve — sa génération change, le gris se refait ;
    /// une image du rendu qui ne l'a pas lu, et il n'est plus gardé.
    #[test]
    fn gris_215_un_niveau_gris_suit_sa_pyramide_et_s_oublie() {
        let numero = crate::renderer::magasin::Numero(0);
        let mut grises = Grises::default();
        grises.ouvrir();
        let (rouge, bleu) = (uni([255, 0, 0]), uni([0, 0, 255]));
        let lu = grises.pour((numero, 1), (1, rouge.as_ref())).data()[..4].to_vec();
        assert_eq!(lu, glucose_core::couleur::gris([255, 0, 0, 255]));
        let lu = grises.pour((numero, 2), (1, bleu.as_ref())).data()[..4].to_vec();
        assert_eq!(lu, glucose_core::couleur::gris([0, 0, 255, 255]), "refait");
        grises.ouvrir();
        assert_eq!(grises.gardes(), 1, "lu par l'image d'avant : gardé");
        grises.ouvrir();
        assert_eq!(grises.gardes(), 0, "plus lu : oublié");
    }
}
