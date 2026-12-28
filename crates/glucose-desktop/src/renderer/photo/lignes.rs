//! **Une photo lue au fil de ses lignes** (LIGNES-1, 🐞 405).
//!
//! # Ce que l'image entière coûtait
//!
//! Une photo est une pyramide : sa taille native, la moitié, le quart… Le décodeur rendait l'image
//! entière, dans la page du niveau natif, et la pyramide se bâtissait ensuite. Une photo de deux
//! cents millions de points demandait ainsi plus d'un gigaoctet, plus ce que le décodeur tient,
//! même sur un téléphone à qui il en reste moins.
//!
//! # Une rangée à la fois
//!
//! Le JPEG ordinaire et le PNG rendent leurs lignes une à une. Chacune descend la pyramide dès
//! qu'elle est lue : deux rangées d'un étage en font une de l'étage du dessous
//! ([`reduire_deux_rangees`], la seule réduction de Glucose). Rien n'oblige donc à **garder** les
//! étages du haut : si la machine ne les tiendrait pas, la pyramide commence au premier qui tient
//! ([`Photo::pic`]), et ses points sont exactement ceux de l'image lue en entier.
//!
//! # Une photo tournée
//!
//! Les blocs d'une pyramide se comptent depuis le coin haut gauche de la photo **debout** : le
//! dernier, au bord, est plus petit. Une photo couchée arrive par un autre coin. Un retournement
//! se fait donc avant la réduction — la rangée à l'envers, les rangées comptées depuis le bas —,
//! et l'échange des deux côtés, après : réduire puis échanger, ou l'inverse, donne les mêmes points.

use super::decodage::ramener;
use super::niveau::Niveau;
use super::pixels::{couverture, couvertures, premultiplier, reduire_deux_rangees};
use super::{dimensions_au_rang, Pyramide};
use image::metadata::Orientation;
use std::sync::atomic::AtomicU64;

mod jpeg;
mod png;

/// Un format qui rend ses lignes une à une, de haut en bas.
trait Lignes {
    /// Donne chaque ligne à `verser`, dans sa couleur d'origine et l'ordre des octets de la
    /// machine ; `None` dès qu'une ligne manque.
    fn lire(&mut self, verser: &mut dyn FnMut(&[u8])) -> Option<()>;
}

/// **Une photo ouverte, dont aucun point n'est encore lu.**
pub struct Photo<'a> {
    lignes: Box<dyn Lignes + 'a>,
    /// Telle qu'elle est rangée dans le fichier, avant d'être tournée.
    dimensions: (u32, u32),
    /// Ses canaux, et les octets de chacun ([`Pyramide::forme_du_pixel`]).
    forme: (usize, usize),
    orientation: Orientation,
}

/// **Ce que tourner demande** : retourner chaque rangée, compter les rangées depuis le bas, puis
/// échanger les deux côtés. Le sens de `Niveau::oriente`.
fn gestes(orientation: Orientation) -> (bool, bool, bool) {
    match orientation {
        Orientation::NoTransforms => (false, false, false),
        Orientation::FlipHorizontal => (true, false, false),
        Orientation::FlipVertical => (false, true, false),
        Orientation::Rotate180 => (true, true, false),
        Orientation::Rotate90FlipH => (false, false, true),
        Orientation::Rotate270 => (true, false, true),
        Orientation::Rotate90 => (false, true, true),
        Orientation::Rotate270FlipH => (true, true, true),
    }
}

impl<'a> Photo<'a> {
    /// Cette image se lit-elle au fil de ses lignes ? `None` pour un autre format, un PNG
    /// entrelacé, un JPEG progressif, ou un en-tête qui ne se lit pas.
    pub fn ouvrir(octets: &'a [u8], format: Option<image::ImageFormat>) -> Option<Self> {
        match format? {
            image::ImageFormat::Jpeg => jpeg::ouvrir(octets),
            image::ImageFormat::Png => png::ouvrir(octets),
            _ => None,
        }
    }

    /// Ce que ses lignes prendront au plus, sa pyramide commencée à cet étage : ses étages gardés,
    /// le plus grand une fois de plus s'il faut échanger ses côtés, et ce que lire demande par
    /// colonne — mesuré : 4 Mo pour un JPEG de 16 320 points de large (fiche 612).
    pub fn pic(&self, plancher: usize) -> u64 {
        const PAR_COLONNE: u64 = 256;
        let etage = |rang| {
            let (l, h) = dimensions_au_rang(self.dimensions, rang)?;
            Some(u64::from(l) * u64::from(h) * 4)
        };
        let gardes = (plancher..).map_while(etage).fold(0, u64::saturating_add);
        let echange = if gestes(self.orientation).2 {
            etage(plancher).unwrap_or(0)
        } else {
            0
        };
        gardes
            .saturating_add(echange)
            .saturating_add(u64::from(self.dimensions.0) * PAR_COLONNE)
    }

    pub fn dimensions(&self) -> (u32, u32) {
        self.dimensions
    }

    /// Le dernier étage, d'un seul point : une photo y tient toujours.
    pub fn sommet(&self) -> usize {
        (0..)
            .take_while(|&r| dimensions_au_rang(self.dimensions, r).is_some())
            .count()
            - 1
    }

    /// **La pyramide de cette photo, à partir de cet étage** ; les plus grands se disent perdus.
    pub fn pyramide(mut self, plancher: usize) -> Option<Pyramide> {
        let (retournee, du_bas, echangee) = gestes(self.orientation);
        let hauteur = self.dimensions.1;
        let mut cascade = Cascade::nouvelle(self.dimensions, plancher, du_bas)?;
        let forme = self.forme;
        let mut lues = 0;
        self.lignes.lire(&mut |ligne| {
            if lues < hauteur {
                let y = if du_bas { hauteur - 1 - lues } else { lues };
                cascade.verser(y, |rangee| poser(ligne, rangee, forme, retournee));
                lues += 1;
            }
        })?;
        if lues < hauteur {
            return None;
        }
        cascade.finir(echangee, self.orientation)
    }
}

/// Une ligne du fichier, posée en RGBA prémultiplié, de gauche à droite de la photo debout.
fn poser(ligne: &[u8], rangee: &mut [u8], (canaux, taille): (usize, usize), retournee: bool) {
    let sorties = rangee.as_chunks_mut::<4>().0;
    match (canaux, taille) {
        (_, 2) => ramener(ligne, rangee, canaux),
        // Opaques, ils sont déjà prémultipliés.
        (1, _) => sorties
            .iter_mut()
            .zip(ligne)
            .for_each(|(px, &g)| *px = [g, g, g, 255]),
        (3, _) => sorties
            .iter_mut()
            .zip(ligne.as_chunks::<3>().0)
            .for_each(|(px, &[r, v, b])| *px = [r, v, b, 255]),
        (2, _) => {
            for (px, &[g, a]) in sorties.iter_mut().zip(ligne.as_chunks::<2>().0) {
                premultiplier(&[g, g, g, a], px);
            }
        }
        _ => premultiplier(ligne, rangee),
    }
    if retournee {
        rangee.as_chunks_mut::<4>().0.reverse();
    }
}

/// Un étage traversé : ce que couvrent ses colonnes, sa hauteur, la rangée qui vient d'arriver et
/// celle qui attend sa voisine. **Rien n'y grandit avec la hauteur** : [`Photo::pic`] ne la compte
/// pas, et un en-tête forgé en annonce deux milliards.
struct Etage {
    cx: Vec<u64>,
    hauteur: u32,
    neuve: Vec<u8>,
    en_attente: Vec<u8>,
}

/// **La pyramide en train de se faire** : chaque rangée versée descend aussi loin qu'elle peut.
struct Cascade {
    etages: Vec<Etage>,
    /// Les niveaux gardés, à partir du plancher.
    gardes: Vec<Niveau>,
    plancher: usize,
    du_bas: bool,
    opaque: bool,
}

impl Cascade {
    fn nouvelle(natives: (u32, u32), plancher: usize, du_bas: bool) -> Option<Self> {
        let rangee = |l: u32| {
            let mut v = Vec::new();
            let octets = (l as usize).checked_mul(4)?;
            v.try_reserve_exact(octets).ok()?;
            v.resize(octets, 0);
            Some(v)
        };
        let dimensions: Vec<_> = (0..)
            .map_while(|r| dimensions_au_rang(natives, r))
            .collect();
        let etages = dimensions.iter().enumerate().map(|(rang, &(l, h))| {
            Some(Etage {
                cx: couvertures(natives.0, l, rang),
                hauteur: h,
                neuve: rangee(l)?,
                en_attente: rangee(l)?,
            })
        });
        let gardes = dimensions.iter().skip(plancher);
        Some(Self {
            etages: etages.collect::<Option<_>>()?,
            gardes: gardes
                .map(|&(l, h)| Niveau::vide(l, h))
                .collect::<Option<_>>()?,
            plancher,
            du_bas,
            opaque: true,
        })
    }

    /// Verse la rangée `y` de l'image native, que `ecrire` pose.
    fn verser(&mut self, mut y: u32, ecrire: impl FnOnce(&mut [u8])) {
        let Some(natif) = self.etages.first_mut() else {
            return;
        };
        let native = natif.hauteur;
        ecrire(&mut natif.neuve);
        self.opaque &= natif.neuve.as_chunks::<4>().0.iter().all(|p| p[3] == 255);
        for rang in 0..self.etages.len() {
            self.garder(rang, y);
            let (hauts, bas) = self.etages.split_at_mut(rang + 1);
            let (Some(etage), Some(suivant)) = (hauts.last_mut(), bas.first_mut()) else {
                return;
            };
            let seule = y ^ 1 >= etage.hauteur;
            // La seconde de sa paire : l'impaire en descendant, la paire en remontant.
            let seconde = (y % 2 == 1) != self.du_bas;
            if !seule && !seconde {
                std::mem::swap(&mut etage.neuve, &mut etage.en_attente);
                return;
            }
            let (haut, bas) = match (seule, y % 2) {
                (true, _) => (&etage.neuve, None),
                (_, 1) => (&etage.en_attente, Some(etage.neuve.as_slice())),
                _ => (&etage.neuve, Some(etage.en_attente.as_slice())),
            };
            let cy = (
                couverture(native, rang, y & !1),
                couverture(native, rang, y | 1),
            );
            reduire_deux_rangees((haut, bas), &mut suivant.neuve, &etage.cx, cy, rang);
            y /= 2;
        }
    }

    /// Copie la rangée qui vient d'arriver à cet étage dans son niveau, s'il est gardé.
    fn garder(&mut self, rang: usize, y: u32) {
        let neuve = &self.etages[rang].neuve;
        let niveau = rang
            .checked_sub(self.plancher)
            .and_then(|i| self.gardes.get_mut(i));
        let place = niveau
            .and_then(Niveau::octets_mut)
            .and_then(|o| o.chunks_exact_mut(neuve.len()).nth(y as usize));
        if let Some(place) = place {
            place.copy_from_slice(neuve);
        }
    }

    fn finir(self, echangee: bool, orientation: Orientation) -> Option<Pyramide> {
        let natif = self.etages.first()?;
        let (l, h) = (natif.cx.len() as u32, natif.hauteur);
        let natives = if echangee { (h, l) } else { (l, h) };
        let perdus = (0..self.plancher).map(|rang| {
            let (l, h) = dimensions_au_rang(natives, rang)?;
            Some(Niveau::perdu(l, h))
        });
        let gardes = self.gardes.into_iter().map(|n| match echangee {
            true => n.oriente(Orientation::Rotate90FlipH),
            false => Some(n),
        });
        Some(Pyramide {
            niveaux: perdus.chain(gardes).collect::<Option<_>>()?,
            opaque: self.opaque,
            orientation,
            voulus: AtomicU64::new(0),
            au_dessus: None,
        })
    }
}

impl Pyramide {
    /// La même, qui se souvient d'avoir été commencée à cet étage, faute de place pour celui
    /// d'au-dessus.
    pub(crate) fn commencee_a(mut self, rang: usize, au_dessus: Option<u64>) -> Self {
        self.au_dessus = au_dessus.map(|octets| (rang, octets));
        self
    }

    /// Relue sans gagner d'étage : la fois d'après en demandera le double. Quand la mémoire va et
    /// vient autour du seuil, une photo se relit ainsi quelques fois, jamais sans fin.
    pub(crate) fn relue_apres(&mut self, avant: &Self) {
        if let (Some((debut, octets)), Some((deja, demande))) =
            (&mut self.au_dessus, avant.au_dessus)
        {
            if *debut >= deja {
                *octets = demande.saturating_mul(2).max(*octets);
            }
        }
    }

    /// **Ce que la machine devrait laisser pour relire cet étage**, si elle n'avait pas la place
    /// la dernière fois ; `None` s'il peut se relire.
    pub fn demande_pour(&self, rang: usize) -> Option<u64> {
        self.au_dessus
            .and_then(|(debut, octets)| (rang < debut).then_some(octets))
    }
}

#[cfg(test)]
mod tests;
