//! **L'habit d'une carte** (LUEUR-1, LUEUR-3, PAPIER-1) : le papier qu'elle peint sous son texte, et
//! la forme qui le porte. Sa teinte est l'avis de l'IA, ou la couleur qu'on lui a choisie
//! ([`crate::renderer::sens`], PARENTE-2).
//!
//! Extrait de [`super`] quand les passages qui brillent (PASSAGE-2) y sont entrés : six cent
//! onze lignes là où la fiche 05 en admet six cents. La coupure tombe là où la question change —
//! ici *de quoi la carte est vêtue*, là-bas *comment son texte se pose*.

use super::contour::Bord;
use super::encre::{fonds_du, Couleurs, Fonds};
use super::poses::Poses;
use super::{CardLayout, TextCard};
use crate::renderer::pass::Pass;
use crate::renderer::sens::SensDesTextes;
use crate::renderer::{PaintKit, TextEditSession};
use crate::theme::Theme;
use glucose_core::couleur::Rgb;
use glucose_core::membrane_forme::{Arrondi, Membrane};
use glucose_core::types::{Annotation, Contour, Tour};
use tiny_skia::PixmapMut;

/// **PAPIER-1 — le papier d'un texte** (fiche 105) : le gris sombre et neutre des blocs, partout
/// ([`Theme::card_paper`]).
///
/// Il était le fond vu au travers des membranes qui contiennent la carte (LUEUR-3), puis teinté de
/// la couleur choisie (COULEUR-3, fiche 99). Demande du 11/11/2026 : *« il faudrait abandonner
/// l'idée du background d'un texte : je préfère qu'il soit TOUJOURS gris »* — le geste qui colore
/// un texte devait changer le halo autour du bloc, *« PAS son background ! »*. Une membrane se lit
/// maintenant autour de ses blocs, et le papier ne dépend plus de ce qu'il y a dessous : la
/// texture d'un texte ne se refait plus quand une membrane change de couleur.
pub(crate) fn papier(theme: &Theme) -> Papier<'static> {
    let c = theme.card_paper.to_color_u8();
    Papier {
        couleur: (c.red(), c.green(), c.blue()),
        nu: theme.texte_nu,
        fonds: fonds_du(theme),
        poses: None,
    }
}

/// **Le papier des textes du tableau** : le même, et ceux qui le gardent parce qu'ils ont quelque chose sous eux (fiche 676).
pub(crate) fn papier_du(kit: PaintKit<'_>) -> Papier<'_> {
    Papier {
        poses: Some(&kit.defilement.poses),
        ..papier(kit.theme)
    }
}

/// **Le papier que ce thème donne aux textes**, et s'ils le portent au repos (« Texte nu », fiche 670).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Papier<'a> {
    couleur: Rgb,
    nu: bool,
    fonds: Fonds,
    poses: Option<&'a Poses>,
}

impl Papier<'_> {
    /// Ce qu'un texte peint sous lui : rien, s'il est nu. **Celui qu'on écrit garde toujours son papier** : la frappe ne repeint
    /// que ses lignes, sur un fond opaque, et l'on écrit mieux sur une feuille.
    pub(crate) fn sous(self, ecrit: bool) -> Option<Rgb> {
        (ecrit || !self.nu).then_some(self.couleur)
    }

    /// Ce que ce nœud-ci peint sous lui, pendant cette saisie ([`Self::du`]).
    pub(crate) fn de(self, ann: &Annotation, edition: Option<&TextEditSession>) -> Option<Rgb> {
        self.du((ann.id(), ann.tour()), edition)
    }

    /// Le même, d'un nœud dont on tient le nom et le tour. **Un contour choisi l'emporte sur « Texte nu »** (CONTOUR-1) : rond, carré
    /// ou pointillé, il a son papier ; nu, il ne l'a que le temps de l'écrire. Pour les autres : **posé sur une photo, un post-it ou un
    /// autre texte, il garde son papier** : nu, il ne s'y lirait pas.
    pub(crate) fn du(
        self,
        (id, tour): (&str, Tour),
        edition: Option<&TextEditSession>,
    ) -> Option<Rgb> {
        let ecrit = edition.is_some_and(|e| e.ann_id == id);
        match tour.contour {
            Contour::Nu => ecrit.then_some(self.couleur),
            _ if !tour.choisi => self.sous(ecrit || self.poses.is_some_and(|p| p.contient(id))),
            Contour::Rond | Contour::Carre | Contour::Pointille => Some(self.couleur),
        }
    }

    /// **Les couleurs de ce nœud-ci**. « Texte nu » allumé, celle qu'on lui a choisie est son encre, même le temps de l'écrire ou
    /// posé sur une photo : on écrit au stylo qu'on a pris. Sans halo, celui qui a son papier la montre à son trait.
    pub(crate) fn couleurs(self, sens: &SensDesTextes, ann: &Annotation) -> Couleurs {
        let tour = ann.tour();
        let nu = match tour.choisi {
            false => self.nu,
            true => tour.contour == Contour::Nu,
        };
        let choisie = || sens.encre(ann, self.fonds);
        let encre = nu.then(choisie).flatten();
        let couleur = (!nu && !tour.halo).then(choisie).flatten();
        Couleurs {
            teinte: encre.unwrap_or_else(|| sens.teinte(ann)),
            encre,
            bord: Bord { tour, couleur },
        }
    }
}

/// **Le papier de la carte** (LUEUR-1, LUEUR-3, PAPIER-1).
///
/// Tauri posait sous le texte la teinte de la carte **à 3 %** (`color-mix(AURA 3%)`) et rien
/// d'autre : aucun cadre au repos, et la lueur, découpée à l'intérieur de la boîte, ne passe
/// jamais sous le texte ([`crate::renderer::halo`]). C'est ce qu'il appelle « le texte sur fond noir,
/// le contour en lueur ».
///
/// # Le papier est peint (LUEUR-3)
///
/// Chez Tauri, ce fond noir n'était que la toile, vue au travers. Posée sur une photo, la carte
/// montrait donc la photo sous son texte, qui devenait illisible (sa capture du 26/09) ; et sur la
/// toile, les points de la grille passaient entre les mots, où ils se lisent comme une ponctuation
/// — « que.on », sur une autre de ses captures. Le papier est donc **peint**, opaque.
///
/// # Neutre (PAPIER-1)
///
/// Les 3 % de la teinte de la carte s'y mêlaient encore — la teinte symbiotique, une couleur que le
/// voisinage décide. Demande du 11/11/2026 : le fond d'un texte est *« TOUJOURS gris »*, *« neutre »*.
/// Le papier est le jeton du thème, et rien d'autre ; la constante des 3 % disparaît.
///
/// L'anneau qui désigne une carte sélectionnée ou éditée n'est pas ici : c'est une
/// affordance, pas un habit, et il se pose avec les autres (`dessus.rs`, COMPOSANT-4).
///
/// **Le papier se peint par la loi des membranes** (COMPOSANT-4) : un plein d'une couche, une
/// composition par pixel là où il est constant, le calcul exact au seul bord. Le remplissage
/// anticrénelé de `tiny-skia` en coûtait les trois quarts du rendu d'une carte qu'on écrit —
/// 1,54 ms sur 2,05 pour sa carte de notes vue à ×2,3 (`bench_saisie`) —, pour un voile
/// uniforme. Et une loi évaluée pixel par pixel donne le même pixel quel que soit le morceau
/// de carte qu'on peint : c'est ce qui manquait pour ne refaire que les lignes qu'une frappe
/// change.
///
/// Puis le trait de son contour, s'il en a un ([`super::contour`]).
pub(super) fn draw_card_papier(
    ctx: &Pass,
    pixmap: &mut PixmapMut,
    at: (f32, f32),
    layout: &CardLayout,
    card: &TextCard,
) {
    let (largeur, hauteur) = (pixmap.width(), pixmap.height());
    let (pixels, _) = pixmap.data_mut().as_chunks_mut::<4>();
    for forme in habit_de_la_carte((ctx, ctx.scale.draws_detail()), at, layout, card) {
        glucose_core::membrane_forme::peindre(&forme, pixels, largeur, hauteur);
    }
}

/// **Tout ce qui habille la carte**, du dessous vers le dessus : son papier, puis son trait. De loin (`detail` faux), le pointillé
/// se fond en un trait plus pâle.
pub(super) fn habit_de_la_carte(
    (ctx, detail): (&Pass, bool),
    at: (f32, f32),
    layout: &CardLayout,
    card: &TextCard,
) -> impl Iterator<Item = Membrane> {
    let trait_ = super::contour::trait_de_la_carte((ctx, detail), at, layout, card);
    let papier = papier_de_la_carte(at, layout, card);
    papier.into_iter().chain(trait_.map(|t| t.membrane()))
}

/// **Le papier de la carte, prêt à se peindre** : sa forme à l'écran, pleine de sa couleur ; rien, si elle est nue.
fn papier_de_la_carte(at: (f32, f32), layout: &CardLayout, card: &TextCard) -> Option<Membrane> {
    Some(Membrane::plein(
        layout.forme(at),
        voile_de_la_carte(card)?,
        1.0,
    ))
}

/// **La couleur du papier**, de 0 à 1 par canal, opaque. Le canevas la peint, le dessin vectoriel
/// la pose.
pub(super) fn voile_de_la_carte(card: &TextCard) -> Option<[f32; 3]> {
    let (r, g, b) = card.fond?;
    Some([r, g, b].map(|c| f32::from(c) / 255.0))
}

impl CardLayout {
    /// **La seule forme de cette carte** (🐞 475) : son papier, son anneau et la bande qu'une frappe repeint la lisent
    /// tous ici ; sa lueur et son dessin en vecteurs, par les mêmes nombres. Son rayon est celui qui se **voit** : une carte trop basse
    /// pour ses coins les a plus petits, et ils grandissent avec elle.
    pub(in crate::renderer) fn forme(&self, at: (f32, f32)) -> Arrondi {
        forme_de_la_carte(at, (self.width, self.height), self.radius)
    }
}

/// **La forme d'une carte à l'écran** : son rectangle aux coins de `rayon`, posé sur la grille
/// de ses glyphes.
///
/// Opaque, le fond d'une carte montrait ce que sa transparence cachait : posée en place ou
/// dans sa texture, la même carte différait d'un niveau sur un pixel de coin, parce que
/// `gauche + largeur` ne s'arrondit pas pareil à deux abscisses différentes. Sur la grille, les
/// sommes sont exactes (`typography::glyph::sur_la_grille`), et les deux voies calculent les
/// mêmes nombres — par construction, et non par chance. La découpe de la lueur lit la même
/// forme ([`crate::renderer::halo`]).
pub(crate) fn forme_de_la_carte(
    at: (f32, f32),
    (largeur, hauteur): (f32, f32),
    rayon: f32,
) -> Arrondi {
    let (x, y, l, h) = boite_de_la_carte(at, (largeur, hauteur));
    Arrondi::nouveau(x, y, l, h, rayon)
}

/// **La boîte d'une carte à l'écran**, sur la grille de ses glyphes : celle que
/// [`forme_de_la_carte`] arrondit, et que le dessin vectoriel donne à la carte graphique — les
/// mêmes nombres, donc la même forme au bit près.
pub(crate) fn boite_de_la_carte(
    at: (f32, f32),
    (largeur, hauteur): (f32, f32),
) -> (f32, f32, f32, f32) {
    use crate::typography::glyph::sur_la_grille;
    (
        sur_la_grille(at.0),
        sur_la_grille(at.1),
        sur_la_grille(largeur),
        sur_la_grille(hauteur),
    )
}

#[cfg(test)]
mod tests;
