//! **Un composant plus grand que l'écran, en formes** (DE-PRES-1, fiche 73).
//!
//! Ce qu'il montre se relève à l'échelle **exacte** de la vue — ni palier ni phase : rien ne
//! se repeint, la carte dessine chaque image depuis les formes ([`crate::present::formes_gpu`]).
//! Une carte de texte par son dessin vectoriel, le même que l'export SVG
//! ([`crate::renderer::card::vecteurs`]) ; une photo en chemin par son cadre.

use super::contenu::Contenu;
use super::{Composant, Regime};
use crate::canvas::world_to_screen;
use crate::present::formes_gpu::Primitive;
use crate::renderer::card::vecteurs::{carte_en_gris, carte_en_vecteurs};
use crate::renderer::pass::Pass;
use crate::renderer::scale::WorldScale;
use crate::renderer::scene::image::ornement::cadre_manquant_en_vecteurs;
use crate::renderer::vectoriel::Releve;
use crate::renderer::PaintKit;

impl Composant {
    /// **Les formes de ce composant**, à l'échelle de la vue, sans ce qui ne touche pas l'écran.
    pub(super) fn en_formes(&self, kit: PaintKit<'_>, regime: &Regime) -> Vec<Primitive> {
        self.releve_en_formes(kit, regime, false)
    }

    /// **Son gris** : les barres de ses lignes, jamais ses lettres, quelle que soit l'échelle.
    pub(super) fn en_gris(&self, kit: PaintKit<'_>, regime: &Regime) -> Vec<Primitive> {
        self.releve_en_formes(kit, regime, true)
    }

    fn releve_en_formes(&self, kit: PaintKit<'_>, regime: &Regime, gris: bool) -> Vec<Primitive> {
        let ecran = (regime.ecran.0 as f32, regime.ecran.1 as f32);
        let mut releve = Releve::nouveau(ecran);
        match self.contenu.as_ref() {
            Contenu::Carte { .. } => {
                let ctx = Pass {
                    typography: kit.typography,
                    math: kit.math,
                    mises_en_page: kit.mises_en_page,
                    tints: kit.tints,
                    theme: kit.theme,
                    vp: regime.vue,
                    scale: WorldScale::new(regime.vue.scale, regime.densite),
                    clip: regime.clip,
                    poignees: true,
                };
                if let Some(carte) = self.contenu.carte() {
                    if gris {
                        carte_en_gris(&ctx, carte, &mut releve);
                    } else {
                        carte_en_vecteurs(&ctx, carte, &mut releve);
                    }
                }
            }
            Contenu::PhotoEnChemin {
                cadre,
                centre,
                taille,
                rotation,
            } => {
                let (cx, cy) = world_to_screen(centre.0, centre.1, &regime.vue);
                let taille = (
                    (taille.0 * regime.vue.scale) as f32,
                    (taille.1 * regime.vue.scale) as f32,
                );
                let at = (cx as f32 - taille.0 / 2.0, cy as f32 - taille.1 / 2.0);
                cadre_manquant_en_vecteurs(kit, &mut releve, (at, taille), (cadre, *rotation));
            }
            // Un titre qui dépasserait la fenêtre ne devient pas un composant : il reste au
            // processeur (TITRE-3). Il n'a donc jamais de formes.
            Contenu::Titre { .. } => {}
        }
        releve.primitives
    }
}

/// **Un nœud de texte sous le seuil de détail n'est que des barres grises** (SCALE-2, GRIS-1) : la
/// carte graphique les dessine en formes, sans texture ni passage par la file (🐞 71).
pub(super) fn est_un_gris(contenu: &Contenu, regime: &Regime) -> bool {
    contenu.carte().is_some() && !WorldScale::new(regime.vue.scale, regime.densite).draws_detail()
}

/// **Un nœud de texte dans le palier juste au-dessus du seuil de détail** : sa texture vient d'être
/// demandée, la carte ne la détient peut-être pas encore (🐞 71). Un palier, parce que les textures
/// en mouvement se rendent par paliers dyadiques : plus haut, elles ont eu le temps de se faire.
pub(super) fn est_au_franchissement(contenu: &Contenu, regime: &Regime) -> bool {
    contenu.carte().is_some()
        && !WorldScale::new(regime.vue.scale * 0.5, regime.densite).draws_detail()
}

/// **Au franchissement, les barres tiennent la place** de la texture que la carte n'a pas encore :
/// la passe les saute dès qu'elle la détient (🐞 71). Rien ailleurs.
pub(super) fn au_franchissement(
    entier: &Composant,
    contenu: &Contenu,
    (kit, regime): (PaintKit<'_>, &Regime),
) -> Vec<Primitive> {
    if est_au_franchissement(contenu, regime) {
        entier.en_gris(kit, regime)
    } else {
        Vec::new()
    }
}
