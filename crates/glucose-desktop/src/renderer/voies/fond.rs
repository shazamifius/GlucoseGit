//! **Le fond de l'image, pour les deux voies** : sa couleur et sa grille telles que la carte graphique les reçoit, et les points de
//! la grille que les textes nus effacent (fiche 676).

use crate::params::ViewPass;
use crate::renderer::card;
use crate::renderer::reduites::{passe_de, SousVue};
use crate::renderer::scene::points_effaces::PointsEffaces;
use crate::renderer::{PaintKit, TextEditSession};
use glucose_core::store::Store;
use glucose_core::types::{Annotation, Viewport};

/// **Le fond de cette image**, tel que la carte a besoin de le connaître.
///
/// Rien n'est décidé ici : le pas de la grille, le rayon d'un point, son opacité et son
/// extinction viennent du socle ([`crate::renderer::scene::grid`]), qui les tient de la fiche 06.
pub(crate) fn fond_a_peindre(
    theme: &crate::theme::Theme,
    vp: &Viewport,
    header_h: f32,
) -> crate::present::fond_gpu::Fond {
    let canvas = theme.bg_canvas;
    let (pas, rayon, opacite) =
        crate::renderer::scene::grid::grid_params(vp).unwrap_or((0.0, 0.0, 0.0));
    crate::present::fond_gpu::Fond {
        rouge: canvas.red(),
        vert: canvas.green(),
        bleu: canvas.blue(),
        echelle: vp.scale as f32,
        vue_x: crate::renderer::scene::grid::phase(vp.x, pas, vp.scale),
        vue_y: crate::renderer::scene::grid::phase(vp.y, pas, vp.scale),
        pas: pas as f32,
        rayon,
        opacite,
        gris: f32::from(crate::renderer::scene::grid::grid_grey()) / 255.0,
        header: haut_de_la_grille(theme, header_h),
    }
}

/// Où la grille commence : sous la bande, ou en haut de l'écran quand la bande est la feuille (fiche 708).
pub(crate) fn haut_de_la_grille(theme: &crate::theme::Theme, header_h: f32) -> f32 {
    match theme.feuille_entiere {
        true => 0.0,
        false => header_h,
    }
}

/// **Les points que les textes nus effacent** (fiche 676) : ceux qui tomberaient entre leurs mots, où l'œil les lit comme une
/// ponctuation (« que.on », sa capture du 26/09). Un texte qui a son papier les couvre déjà. Un seul bloc peut l'être (CONTOUR-1) : chaque texte visible
/// se demande, sans rien mesurer s'il ne l'est pas.
pub(super) fn points_effaces(
    (store, kit): (&Store, PaintKit<'_>),
    (pass, sous_vues): (ViewPass<'_>, &[SousVue]),
    (edition, taille): (Option<&TextEditSession>, (u32, u32)),
) -> PointsEffaces {
    let mut effaces = PointsEffaces::aucun(&pass.vp, taille);
    if !effaces.a_une_grille() {
        return effaces;
    }
    let papier = card::papier_du(kit);
    let mesure = (kit.typography, kit.math, kit.mises_en_page);
    // Le contenu d'une minimisée se voit dans sa vue, mais les points sont ceux de l'écran.
    let passes = std::iter::once(pass).chain(sous_vues.iter().map(|sv| passe_de(pass, sv)));
    for passe in passes {
        let Some(board) = passe.board else {
            continue;
        };
        for ann in passe.visibles_de(board).annotations() {
            let nu = matches!(ann, Annotation::Text { .. })
                && papier.de(ann, edition).is_none()
                && store.presence(ann.regard()) > 0.0;
            if !nu {
                continue;
            }
            let murs = kit.defilement.murs();
            if let Some(b) = card::boite_montree(mesure, ann, None, murs) {
                let coin = passe.vp.vers_l_ecran((b.left, b.top));
                let fin = passe.vp.vers_l_ecran((b.right(), b.bottom()));
                effaces.effacer(coin, fin);
            }
        }
    }
    effaces
}

#[cfg(test)]
#[path = "fond_tests.rs"]
mod tests;
