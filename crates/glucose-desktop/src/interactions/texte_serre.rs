//! **Les gestes d'un texte serré qui défile** (🐞 192 A, fiche 438 ; le dessin :
//! `renderer/card/defile.rs`, le signe : `renderer/card/signe.rs`), post-it compris (fiche 706).
//!
//! * **La molette** le fait défiler s'il est sélectionné ou en saisie, et sous le pointeur ;
//!   ailleurs, le canevas la garde (le choix).
//! * **L'étiquette touchée** — au doigt comme à la souris : le téléphone n'a pas de molette —
//!   le fait défiler d'une page dans son sens (sa condition 1 du 21/12 à 19 h 13).
//! * **La frappe garde sa ligne dans la boîte** : chaque commande d'écriture amène la ligne du
//!   curseur dans la fenêtre, avant que la vue l'amène à l'écran (`garder_la_ligne_en_vue`).

use winit::event::MouseScrollDelta;

use crate::app::GlucoseApp;
use crate::renderer::card::defile::Fenetre;
use crate::renderer::card::CardLayout;

/// Les lignes qu'un cran de molette fait défiler — comme un navigateur.
const LIGNES_PAR_CRAN: isize = 3;

impl GlucoseApp {
    /// **La carte du texte `id` telle qu'elle se montre**, et son coin, en unités monde.
    fn texte_montre(&self, id: &str) -> Option<(CardLayout, (f64, f64))> {
        let projet = &self.store.project;
        let ann = projet.annotation(&projet.active_board_id, id)?;
        let layout = (self.renderer).mise_en_place(ann, self.editing_session.as_ref())?;
        let r = ann.rect()?;
        Some((layout, (r.left, r.top)))
    }

    /// **Montre `apres` au lieu de `avant`** sur la carte `id`, et redessine si elle a bougé.
    fn montrer_la_fenetre(&mut self, id: &str, avant: Fenetre, apres: Fenetre) {
        if self.renderer.defilement.montrer(id, avant, apres) {
            self.sonder();
        }
    }

    /// **La molette sur un texte serré** : sélectionné ou en saisie, sous le pointeur, il la prend
    /// — même au bout de ses lignes, pour que le canevas ne parte pas sous la main au milieu d'une
    /// lecture. Rend vrai s'il l'a prise.
    pub(crate) fn molette_sur_un_texte_serre(&mut self, delta: MouseScrollDelta) -> bool {
        let Some(id) = self.ui.noeud_survole.clone() else {
            return false;
        };
        let en_saisie = (self.editing_session.as_ref()).is_some_and(|e| e.ann_id == id);
        if !en_saisie && !self.store.selected_annotation_ids.contains(&id) {
            return false;
        }
        let Some((layout, _)) = self.texte_montre(&id).filter(|(l, _)| l.fenetre.coupee()) else {
            return false;
        };
        let echelle = self.store.viewport().scale;
        let pas = (f64::from(layout.line_height) * echelle) as f32;
        let mut lignes = self.renderer.defilement.molette.rangees(delta, pas);
        if matches!(delta, MouseScrollDelta::LineDelta(..)) {
            lignes *= LIGNES_PAR_CRAN;
        }
        let avant = layout.fenetre;
        self.montrer_la_fenetre(&id, avant, avant.defilee(lignes));
        true
    }

    /// **L'étiquette d'un texte serré, touchée** en `(wx, wy)` (unités monde) sur le nœud `id`, le
    /// premier sous la main : une page dans son sens. Rend vrai si le point est sur une étiquette.
    pub(crate) fn toucher_l_etiquette(&mut self, id: &str, (wx, wy): (f64, f64)) -> bool {
        let Some((layout, (x, y))) = self.texte_montre(id) else {
            return false;
        };
        let (px, py) = ((wx - x) as f32, (wy - y) as f32);
        let touchee = crate::renderer::card::signe::etiquettes(&layout)
            .into_iter()
            .find(|(_, _, (bx, by, bl, bh))| {
                (*bx..bx + bl).contains(&px) && (*by..by + bh).contains(&py)
            });
        let Some((cote, _, _)) = touchee else {
            return false;
        };
        let avant = layout.fenetre;
        let page = avant.visibles as isize * cote.sens();
        self.montrer_la_fenetre(id, avant, avant.defilee(page));
        true
    }

    /// **La ligne du curseur, dans la boîte** : la fenêtre du texte en saisie bouge du moins
    /// possible — rien si la ligne s'y voit déjà.
    pub(crate) fn garder_la_ligne_dans_sa_boite(&mut self) {
        let Some(session) = self.editing_session.as_ref() else {
            return;
        };
        let (id, curseur) = (session.ann_id.clone(), session.selection.head);
        let Some((layout, _)) = self.texte_montre(&id).filter(|(l, _)| l.fenetre.coupee()) else {
            return;
        };
        let Some((mise_en_page, _)) = self.editing_layout() else {
            return;
        };
        let rang = crate::renderer::richtext::hit::line_of_offset(&mise_en_page, curseur);
        let avant = layout.fenetre;
        let de = if rang < avant.premiere {
            rang as isize - avant.premiere as isize
        } else if rang >= avant.premiere + avant.visibles {
            (rang + 1 - avant.premiere - avant.visibles) as isize
        } else {
            0
        };
        self.montrer_la_fenetre(&id, avant, avant.defilee(de));
    }
}

#[cfg(test)]
#[path = "texte_serre_tests.rs"]
mod tests;
