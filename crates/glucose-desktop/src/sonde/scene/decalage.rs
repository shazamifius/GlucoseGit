//! **Défiler par décalage** (🐞 53, fiche 282) : quand seule la vue a glissé d'un nombre entier
//! de pixels, l'image d'avant est l'image neuve, décalée — ce que font les navigateurs sans
//! compositeur (Firefox, « blit then paint » : la copie décalée, puis la bande découverte). La
//! sonde le reconnaît dans son cadre ; ce qu'elle compare des nœuds vit dans le monde et ne bouge
//! pas ; elle salit la bande que le décalage découvre. Ce qui est fixe à l'écran — la chrome — se
//! repose là où elle est et là où le décalage a emporté ses pixels (`app/peinture/decalage.rs`).

use super::{rect_de, Cadre};
use crate::renderer::Regard;
use glucose_core::geometry::Rect;
use glucose_core::types::Viewport;

/// Un millionième de pixel ne change aucun niveau sur 255 : c'est l'erreur d'arrondi d'une vue
/// déplacée de pixels entiers (`x += 3` sur un `x` qui n'est pas entier).
const ARRONDI: f64 = 1e-6;

/// Ce nombre, s'il est entier à l'arrondi près.
fn entier(d: f64) -> Option<f64> {
    Some(d.round()).filter(|r| (d - r).abs() < ARRONDI)
}

/// **Les pixels de l'image d'avant valent-ils sous le regard neuf ?** Le regard change au premier
/// pas de chaque geste (au repos → en mouvement) : le comparer tel quel repeignait tout, la
/// première image comprise. Deux choses du regard changent des pixels :
///
/// * **la pose des composants** — en mouvement, sans vue du repos qui serve, la phase sous le
///   pixel tombe à zéro. Avec une vue du repos à la même échelle et à un décalage entier, chaque
///   composant se pose exactement comme au repos (fiche 100, REPOS-4) : ces deux regards-là se
///   valent ; deux regards égaux aussi ;
/// * **la dégradation des photos** — permise quand l'œil ne la voit pas. Des pixels dégradés ne
///   valent pas pour une image qui doit être fine (la fin d'un freinage) : alors tout se
///   repeint. L'inverse est sans défaut, l'image d'avant est plus fine que permis ; l'arrêt
///   repeint tout de toute façon (`attente_de_la_nettete`).
pub(super) fn meme_pose((avant, a): (Regard, Viewport), (neuf, b): (Regard, Viewport)) -> bool {
    let comme_au_repos = |r: Regard, v: Viewport| {
        let translation = |p: Viewport| {
            p.scale == v.scale && entier(v.x - p.x).is_some() && entier(v.y - p.y).is_some()
        };
        !r.en_mouvement || r.repos.is_some_and(translation)
    };
    let pose = avant == neuf || (comme_au_repos(avant, a) && comme_au_repos(neuf, b));
    pose && !(avant.degradation_permise && !neuf.degradation_permise)
}

impl Cadre {
    /// **De combien de pixels entiers la vue a glissé depuis `avant`**, si c'est tout ce qui a
    /// changé — et si l'image d'avant en montre encore quelque chose.
    pub(super) fn decalage_depuis(&self, avant: &Cadre) -> Option<(i32, i32)> {
        let (a, b) = (avant.vue, self.vue);
        if a.scale != b.scale {
            return None;
        }
        let (dx, dy) = (entier(b.x - a.x)?, entier(b.y - a.y)?);
        let (l, h) = self.autour.fenetre;
        let visible = dx.abs() < f64::from(l) && dy.abs() < f64::from(h);
        let seule_la_vue = self.autour == avant.autour;
        let bouge = (dx, dy) != (0.0, 0.0);
        (bouge && visible && seule_la_vue).then_some((dx as i32, dy as i32))
    }
}

/// **Ce que le décalage découvre** : une bande verticale au bord d'où vient la vue, une
/// horizontale de même, en unités du monde sous la vue neuve.
pub(super) fn bandes_decouvertes(
    (dx, dy): (i32, i32),
    (l, h): (u32, u32),
    vue: &Viewport,
) -> Vec<Rect> {
    let (l, h) = (f64::from(l), f64::from(h));
    let (dx, dy) = (f64::from(dx), f64::from(dy));
    let monde = |x: f64, y: f64| ((x - vue.x) / vue.scale, (y - vue.y) / vue.scale);
    let mut bandes = Vec::with_capacity(2);
    if dx != 0.0 {
        let (x0, x1) = if dx > 0.0 { (0.0, dx) } else { (l + dx, l) };
        let ((a, b), (c, d)) = (monde(x0, 0.0), monde(x1, h));
        bandes.push(rect_de(a, b, c, d));
    }
    if dy != 0.0 {
        let (y0, y1) = if dy > 0.0 { (0.0, dy) } else { (h + dy, h) };
        let ((a, b), (c, d)) = (monde(0.0, y0), monde(l, y1));
        bandes.push(rect_de(a, b, c, d));
    }
    bandes
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPOS: Viewport = Viewport {
        x: 0.37,
        y: 0.61,
        scale: 1.0,
    };

    fn vue(x: f64, y: f64) -> Viewport {
        Viewport { x, y, ..REPOS }
    }

    fn en_mouvement(repos: Option<Viewport>, degradation_permise: bool) -> Regard {
        Regard {
            degradation_permise,
            en_mouvement: true,
            repos,
        }
    }

    /// Le premier pas d'un geste : au repos, puis en mouvement avec la vue du repos — les
    /// composants se posent pareil, l'image d'avant vaut.
    #[test]
    fn bug_53_le_premier_pas_du_geste_garde_l_image() {
        let (a, b) = (REPOS, vue(7.37, 0.61));
        let neuf = en_mouvement(Some(REPOS), false);
        assert!(meme_pose((Regard::immobile(), a), (neuf, b)));
        assert!(meme_pose((neuf, b), (neuf, vue(-4.63, 9.61))));
    }

    /// Sans vue du repos qui tombe à un décalage entier, la phase tombe à zéro en mouvement : les
    /// pixels d'avant ne valent plus.
    #[test]
    fn bug_53_sans_vue_du_repos_la_pose_change() {
        let (a, b) = (REPOS, vue(7.37, 0.61));
        let sans = en_mouvement(None, false);
        assert!(!meme_pose((Regard::immobile(), a), (sans, b)));
        let fraction = en_mouvement(Some(vue(0.0, 0.0)), false);
        assert!(!meme_pose((Regard::immobile(), a), (fraction, b)));
    }

    /// Des pixels dégradés ne valent pas pour une image qui doit être fine ; l'inverse, si.
    #[test]
    fn bug_53_une_image_degradee_ne_sert_pas_une_image_fine() {
        let (a, b) = (REPOS, vue(7.37, 0.61));
        let (fine, degradee) = (
            en_mouvement(Some(REPOS), false),
            en_mouvement(Some(REPOS), true),
        );
        assert!(!meme_pose((degradee, a), (fine, b)));
        assert!(meme_pose((fine, a), (degradee, b)));
    }
}
