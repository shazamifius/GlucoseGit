//! **Ne repeindre que ce qu'une frappe change** (🐞 185, fiche 422).
//!
//! Une carte de 5 000 signes se repeignait entière à chaque frappe : 2,3 ms à l'échelle 1,
//! 4,8 ms à l'échelle 1,6 (`bench_frappe`), et la mise en page n'en prend que 0,45. Le temps
//! est la surface des glyphes peints. Or une frappe ne change presque toujours qu'une ligne :
//! les lignes d'avant restent à leur place, celles d'après aussi tant que le compte ne change
//! pas. On compare donc les deux mises en page, ligne à ligne, depuis le début et depuis la fin,
//! et seule la bande entre les deux se repeint, dans l'ancienne texture.
//!
//! Tout ce qui touche la bande s'y repeint, rogné à elle : il suffit qu'elle couvre chaque
//! rangée qui change. Aucune lettre ne déborde de sa ligne — mesuré le 18/12 sur des accents
//! empilés, une fraction de fractions, une somme en grand, un émoji : la bande commence donc au
//! haut de la première ligne changée, sans marge. Quand le compte des lignes change, tout ce qui
//! suit se décale d'une hauteur de ligne, une fraction de pixel à l'échelle exacte du repos : la
//! bande va alors jusqu'au bas de la carte, et remonte jusqu'à son ancien cadre du bas.
//!
//! Un texte qui défile suit la même loi, ses lignes comptées depuis la première qu'il montre
//! (🐞 363) ; il ne se repeint entier que lorsqu'il défile.

use super::{Composant, Contenu};
use crate::present::scene_gpu::Pixels;
use crate::renderer::card::{defile::Defile, CardLayout};
use crate::renderer::richtext::{Fragment, TextLayout, VisualLine};
use crate::renderer::scale::WorldScale;
use crate::renderer::PaintKit;
use glucose_core::types::Contour;
use std::sync::Arc;
use tiny_skia::{Pixmap, PixmapMut};

/// **Combien de lignes deux mises en page partagent**, au début et à la fin : la même source,
/// la même sorte, les mêmes fragments, au même rang depuis leur bord. Les deux comptes ne se
/// chevauchent jamais.
pub(super) fn lignes_partagees(
    ancien: (&TextLayout, &str),
    neuf: (&TextLayout, &str),
) -> (usize, usize) {
    let (na, nn) = (ancien.0.lines.len(), neuf.0.lines.len());
    let meme = |i: usize, j: usize| meme_ligne(ancien, &ancien.0.lines[i], neuf, &neuf.0.lines[j]);
    let debut = (0..na.min(nn)).take_while(|&k| meme(k, k)).count();
    let reste = na.min(nn) - debut;
    let fin = (1..=reste).take_while(|&k| meme(na - k, nn - k)).count();
    (debut, fin)
}

/// Deux lignes se peignent pareil si leur texte, leur sorte et leurs fragments sont les mêmes
/// — les fragments comptés depuis le début de leur ligne, puisque la source a pu grandir avant.
/// Le texte compté depuis le début de la ligne, pas du paragraphe : ce qui la précède dans son
/// paragraphe ne change sa peinture que par ses styles (un `**` ouvert plus haut), et ses
/// fragments les portent. Une lettre au milieu d'un paragraphe ne repeint ainsi que sa ligne,
/// et celles où un mot passe à la ligne suivante.
fn meme_ligne(
    a: (&TextLayout, &str),
    la: &VisualLine,
    b: (&TextLayout, &str),
    lb: &VisualLine,
) -> bool {
    let (fa, fb) = (a.0.fragments_of(la), b.0.fragments_of(lb));
    let depuis = |f: &Fragment, l: &VisualLine| Fragment {
        start: f.start - l.start,
        end: f.end - l.start,
        ..*f
    };
    a.1.get(la.start..la.end) == b.1.get(lb.start..lb.end)
        && la.kind == lb.kind
        && la.first == lb.first
        && la.numero == lb.numero
        // Un numéro de plus de chiffres rétrécit tous les autres (CODE-3).
        && (la.numero == 0 || a.0.numeros.ilog10() == b.0.numeros.ilog10())
        && fa.len() == fb.len()
        && fa
            .iter()
            .zip(fb)
            .all(|(x, y)| depuis(x, la) == depuis(y, lb))
}

/// **La texture de `ancien` (`pixels`) devient celle de `neuf`, en place** : seule la bande que
/// la frappe change se repeint. Rend `false`, sans rien toucher, quand la comparaison ne
/// s'applique pas (une autre carte, une autre largeur, une autre échelle, une sélection) : on
/// rend alors en entier, comme avant.
///
/// Quand la carte change de hauteur, son tampon s'allonge ou se raccourcit **par le bas** : ses
/// rangées ont la même largeur, celles du haut restent où elles sont, sans copie — la bande va
/// alors jusqu'au bas.
pub(super) fn repeindre(
    kit: PaintKit<'_>,
    ancien: &Composant,
    pixels: &mut Pixmap,
    neuf: &Composant,
) -> bool {
    let Some(rangees) = bande(kit, ancien, neuf) else {
        return false;
    };
    let (largeur, hauteur) = neuf.pixels;
    if (pixels.width(), pixels.height()) != (largeur, hauteur) {
        let Some(taille) = tiny_skia::IntSize::from_wh(largeur, hauteur) else {
            return false;
        };
        let place = Pixmap::new(1, 1).expect("un pixel");
        let mut octets = std::mem::replace(pixels, place).take();
        octets.resize(largeur as usize * hauteur as usize * 4, 0);
        *pixels = Pixmap::from_vec(octets, taille).expect("la taille du tampon");
    }
    let ligne = largeur as usize * 4;
    let region =
        &mut pixels.data_mut()[rangees.start as usize * ligne..rangees.end as usize * ligne];
    region.fill(0);
    if let Some(mut cible) = PixmapMut::from_bytes(region, largeur, rangees.len() as u32) {
        neuf.peindre_la_carte(kit, &mut cible, rangees.start);
    }
    true
}

/// **Les rangées de la texture de `neuf` qu'une frappe depuis `ancien` change** — ou `None` si
/// les deux cartes ne se comparent pas.
pub(super) fn bande(
    kit: PaintKit<'_>,
    ancien: &Composant,
    neuf: &Composant,
) -> Option<std::ops::Range<u32>> {
    let (texte_a, texte_n) = comparables(ancien, neuf)?;
    let largeur = neuf.contenu.carte().map_or(0.0, |c| c.size.0);
    let mise_en_page = |t: &str| {
        kit.mises_en_page.de(
            (kit.typography, kit.math),
            t,
            largeur,
            crate::renderer::richtext::TextMode::Source,
        )
    };
    let (la, ln) = (mise_en_page(texte_a), mise_en_page(texte_n));
    let (debut, fin) = lignes_partagees((&la, texte_a), (&ln, texte_n));
    let (na, nn) = (la.lines.len(), ln.lines.len());
    let echelle = WorldScale::new(neuf.echelle, neuf.densite);
    let contour = (neuf.contenu.carte()).map_or(Contour::Rond, |c| c.bord.tour.contour);
    let posee = |c: &Composant, n| {
        let (h, defile) =
            (c.contenu.carte()).map_or((0.0, Defile::default()), |c| (c.size.1, c.defile));
        CardLayout::text_card(largeur, h, n)
            .dans_sa_place(defile)
            .au_contour(contour)
            .scaled(echelle)
    };
    let (avant, apres) = (posee(ancien, na), posee(neuf, nn));
    // Un texte qui défile garde sa bande tant que sa première ligne montrée ne bouge pas (🐞 363) :
    // le rang d'une ligne se compte depuis elle. Défilé, plus aucune n'est à sa place ; et qui se met à défiler se peint
    // dans une couche, dont les bords des lettres s'arrondissent autrement au dernier bit.
    let f = apres.fenetre;
    if avant.fenetre.premiere != f.premiere || avant.fenetre.coupee() != f.coupee() {
        return None;
    }
    // Les lignes d'après, le cadre du bas et le nombre de lignes cachées ne restent en place que si
    // la fenêtre et la hauteur sont les mêmes.
    let decale = avant.fenetre != f || avant.height.to_bits() != apres.height.to_bits();
    let fin = if decale { 0 } else { fin };
    let (carte, h) = (neuf.gabarit().debut.1, neuf.pixels.1);
    let rangee = |y: f32| (y.max(0.0) as u32).min(h);
    let haut_de = |ligne: usize| {
        let rang = ligne.saturating_sub(f.premiere);
        carte + apres.pad_y + rang as f32 * apres.line_height
    };
    // Le haut de la première ligne changée. Quand la carte change de hauteur, ses deux cadres du bas se repeignent,
    // l'ancien et le neuf : leurs coins arrondis remontent au-dessus de la dernière ligne.
    let mut y0 = haut_de(debut);
    if decale {
        let bas = avant.height.min(apres.height);
        y0 = y0.min(carte + bas - avant.radius.max(avant.pad_y) - avant.border);
    }
    // Une carte trop basse pour ses coins les a plus petits : qu'elle grandisse, et ceux du haut changent aussi (🐞 475).
    let coins = |l: &CardLayout| l.forme((0.0, 0.0)).rayon.to_bits();
    // Et un pointillé se compte sur tout le tour : qu'il s'allonge, et chaque tiret bouge (CONTOUR-1).
    if coins(&avant) != coins(&apres) || (decale && contour == Contour::Pointille) {
        y0 = 0.0;
    }
    let y1 = match fin {
        0 => h,
        fin => rangee(haut_de(nn - fin).ceil()),
    };
    let y0 = rangee(y0.floor());
    Some(y0..y1.max(y0))
}

/// **Les deux textes, si seule leur frappe sépare les deux cartes** : la même carte, à la même
/// place, de la même largeur, au même rendu, sans sélection ni passage éclairé. Sa hauteur, et ce
/// qu'elle montre de ses lignes, peuvent avoir suivi son texte : [`bande`] les compare.
fn comparables<'a>(ancien: &'a Composant, neuf: &'a Composant) -> Option<(&'a str, &'a str)> {
    let (
        Contenu::Carte {
            origine: oa,
            taille: ta,
            corps: ca,
            teinte: tea,
            fond: fa,
            eclaires: ea,
            edition: da,
            defile: _,
        },
        Contenu::Carte {
            origine: on,
            taille: tn,
            corps: cn,
            teinte: ten,
            fond: fn_,
            eclaires: en,
            edition: dn,
            defile: _,
        },
    ) = (ancien.contenu.as_ref(), neuf.contenu.as_ref())
    else {
        return None;
    };
    let sans_selection = |d: &Option<crate::renderer::TextEditSession>| {
        d.as_ref().is_some_and(|d| d.selection.is_empty())
    };
    let meme_rendu = ancien.echelle.to_bits() == neuf.echelle.to_bits()
        && ancien.densite.to_bits() == neuf.densite.to_bits()
        && ancien.theme == neuf.theme
        && ancien.phase == neuf.phase
        && ancien.marge.to_bits() == neuf.marge.to_bits()
        && ancien.pixels.0 == neuf.pixels.0;
    let meme_carte = oa == on && ta.0.to_bits() == tn.0.to_bits() && tea == ten && fa == fn_;
    (meme_rendu
        && meme_carte
        && ea.is_none()
        && en.is_none()
        && sans_selection(da)
        && sans_selection(dn))
    .then_some((ca.as_str(), cn.as_str()))
}

/// **La dernière texture de la carte en saisie** (🐞 185, A1, fiche 422), avec le composant qui
/// l'a rendue : la frappe suivante la refait en ne repeignant que sa bande. Une seule carte,
/// celle qu'on écrit ; la texture se libère dès que la saisie la quitte
/// ([`Memoire::oublier_hors`]).
///
/// Le couple ne se sépare jamais : la texture gardée est toujours celle que son composant rend.
/// Ce qui change entre deux rendus — un Ctrl+Z, un collage, un texte récrit de loin — passe par
/// la comparaison des mises en page, qui ne suppose pas une frappe ; ce qui ne se compare pas
/// (un zoom, un thème, une largeur, une autre carte) se rend en entier.
///
/// La texture gardée est **partagée** avec la présentation qui l'envoie à la carte graphique :
/// quand celle-ci l'a lâchée, la frappe suivante la repeint en place, sans aucune copie.
#[derive(Debug, Default)]
pub struct Memoire(std::sync::Mutex<Option<Gardee>>);

/// Une texture gardée, et le composant qui l'a rendue.
type Gardee = (Composant, Arc<Pixmap>);

impl Memoire {
    fn garde(&self) -> std::sync::MutexGuard<'_, Option<Gardee>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// **Rend `c`** : depuis la texture gardée si c'est la même carte en saisie, en entier
    /// sinon ; et garde ce qu'il rend s'il est en saisie.
    pub fn rendre(&self, kit: PaintKit<'_>, c: &Composant) -> Option<Pixels<'static>> {
        if en_saisie(c).is_none() {
            return c.rendre(kit).map(Pixels::Rendues);
        }
        let mut garde = self.garde();
        // Aucune identité à vérifier : la comparaison refuse une autre carte (une autre place,
        // une autre largeur), et `repeindre` est juste pour deux cartes qu'elle accepte.
        if let Some((ancien, pixels)) = garde.as_mut() {
            if repeindre(kit, ancien, Arc::make_mut(pixels), c) {
                *ancien = c.clone();
                return Some(Pixels::Gardees(Arc::clone(pixels)));
            }
        }
        let pixels = Arc::new(c.rendre(kit)?);
        *garde = Some((c.clone(), Arc::clone(&pixels)));
        Some(Pixels::Gardees(pixels))
    }

    /// **Libère la texture gardée** si la saisie ne porte plus sur sa carte.
    pub fn oublier_hors(&self, saisie: Option<&str>) {
        let mut garde = self.garde();
        if garde.as_ref().is_some_and(|(a, _)| en_saisie(a) != saisie) {
            *garde = None;
        }
    }

    /// La carte dont la texture est gardée, s'il y en a une.
    #[cfg(test)]
    pub fn gardee(&self) -> Option<String> {
        self.garde().as_ref().map(|(a, _)| a.identite.clone())
    }

    /// La texture gardée, retirée (une épreuve la compare, puis la remet).
    #[cfg(test)]
    pub fn prendre(&self) -> Option<Gardee> {
        self.garde().take()
    }

    #[cfg(test)]
    pub fn remettre(&self, gardee: Option<Gardee>) {
        *self.garde() = gardee;
    }
}

/// La carte que `c` montre en saisie, s'il en montre une.
fn en_saisie(c: &Composant) -> Option<&str> {
    match c.contenu.as_ref() {
        Contenu::Carte {
            edition: Some(e), ..
        } => Some(e.ann_id.as_str()),
        _ => None,
    }
}

#[cfg(test)]
#[path = "frappe_tests.rs"]
mod tests;
