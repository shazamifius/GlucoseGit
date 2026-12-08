//! **Ce qui a changé à l'écran, trouvé en comparant deux images** (🐞 50, fiche 281).
//!
//! Longtemps, chaque geste déclarait ce qu'il salissait : un glisser, sa sélection avant et
//! après ; un guide, son trait ; et l'appui ou le relâchement de la souris, faute de savoir,
//! **tout l'écran** — 26 ms sur un tableau de 3 000 textes, à chaque clic. Les 🐞 51 et 52 sont
//! nés de déclarations trop courtes : un morceau de code qui devine sa zone l'oublie un jour.
//!
//! La sonde renverse la question : à chaque image, ce qui se montre se liste — chaque élément
//! par son **identité**, ce qu'il montre (son **contenu**) et sa **place** — et la liste se
//! compare à celle de l'image d'avant. Ce qui apparaît salit sa place ; ce qui disparaît, sa
//! place d'avant ; ce qui change de contenu ou bouge, les deux. C'est la *raster invalidation*
//! de Chromium (les `PaintChunk` d'une image comparés à ceux de la précédente, par identifiant :
//! l'ancien et le nouveau rectangle d'un élément changé) et le `DiffContext` de Flutter (la
//! région peinte de chaque couche, retenue par identifiant d'une image à l'autre).
//!
//! Une seule mécanique pour toute l'image : la scène s'y liste nœud par nœud ([`scene`]), la
//! chrome morceau par morceau (`app::peinture::regions`).
//!
//! # Ce qu'elle coûte
//!
//! Rien ne se copie de ce qui n'a pas changé : un élément se compare à sa copie d'avant, et ne
//! se recopie que différent. Par image : une recherche et une comparaison par élément visible.

pub mod scene;

use std::borrow::Borrow;
use std::collections::HashMap;
use std::hash::Hash;

/// **Ce que la dernière image a montré** : chaque élément, par son identité, avec son contenu et
/// sa place.
#[derive(Debug, Clone)]
pub struct Liste<K, C, P> {
    elements: HashMap<K, Element<C, P>>,
    /// Le numéro de l'image en cours : un élément qu'elle n'a pas noté a disparu.
    tour: u64,
}

#[derive(Debug, Clone)]
struct Element<C, P> {
    contenu: C,
    place: P,
    tour: u64,
}

impl<K, C, P> Default for Liste<K, C, P> {
    fn default() -> Self {
        Self {
            elements: HashMap::new(),
            tour: 0,
        }
    }
}

impl<K: Eq + Hash, C, P: Copy + PartialEq> Liste<K, C, P> {
    /// La liste n'a encore rien vu : aucune image d'avant à qui se comparer.
    pub fn est_vide(&self) -> bool {
        self.elements.is_empty()
    }

    /// **Oublie l'image d'avant** : la prochaine comparaison n'aura rien à qui se comparer. Pour
    /// une image peinte sans la sonde — ce qu'elle a montré, la sonde ne l'a pas vu.
    pub fn oublier(&mut self) {
        self.elements.clear();
    }

    /// **La place de chaque élément de la dernière image** — ce que le décalage de la vue
    /// emporte avec ses pixels (🐞 53).
    pub fn places(&self) -> impl Iterator<Item = P> + '_ {
        self.elements.values().map(|e| e.place)
    }

    /// Une image commence : chaque élément qu'elle montre va se noter.
    pub fn commencer(&mut self) {
        self.tour += 1;
    }

    /// **Un élément de l'image en cours** : `meme` dit si son contenu d'avant est le sien, `neuf`
    /// le copie quand il ne l'est pas. Chaque place changée passe par `sale` — l'ancienne et la
    /// nouvelle. Noté deux fois dans la même image, il ne compte qu'une.
    pub fn noter<Q>(
        &mut self,
        cle: &Q,
        place: P,
        (meme, neuf): (impl FnOnce(&C) -> bool, impl FnOnce() -> (K, C)),
        sale: &mut impl FnMut(P),
    ) where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let tour = self.tour;
        match self.elements.get_mut(cle) {
            Some(e) if e.tour == tour => {}
            Some(e) => {
                e.tour = tour;
                if e.place != place || !meme(&e.contenu) {
                    sale(e.place);
                    sale(place);
                    e.contenu = neuf().1;
                    e.place = place;
                }
            }
            None => {
                sale(place);
                let (k, contenu) = neuf();
                let element = Element {
                    contenu,
                    place,
                    tour,
                };
                self.elements.insert(k, element);
            }
        }
    }

    /// L'image est finie : ce qu'elle n'a pas noté a disparu, et salit sa place d'avant.
    pub fn finir(&mut self, sale: &mut impl FnMut(P)) {
        let tour = self.tour;
        self.elements.retain(|_, e| {
            let vu = e.tour == tour;
            if !vu {
                sale(e.place);
            }
            vu
        });
    }
}

#[cfg(test)]
mod tests;
