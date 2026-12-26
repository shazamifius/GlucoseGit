//! **La boîte qu'une poignée tirée demande**, et celle que l'aimant propose.
//!
//! Le nœud suit la main au pixel près ; l'aimant montre en fantôme la taille qui s'aligne sur une
//! voisine, et le lâcher la prend ([`glucose_core::smart_align::proposition`]).

use super::{recenter_rotated, rotate, Geste, ResizeSession, ResizeTarget};
use crate::app::GlucoseApp;
use crate::renderer::card::text_card_fit_height;
use glucose_core::resize::{depuis_le_centre, resize_rect, snap_resized_rect, Handle, ResizeRule};
use glucose_core::smart_align::proposition::Lieux;
use glucose_core::smart_align::{snap_resize_sur, AlignRect, Lignes, SnapGuides, SnapOptions};
use glucose_core::store::pousser::{hauteur_de_page, plafond_de_page};
use glucose_core::types::Annotation;
use std::collections::HashSet;

/// L'angle de ce qu'on tire : seule une photo en a un.
fn angle(target: &ResizeTarget) -> f64 {
    match target {
        ResizeTarget::Image { rotation, .. } => *rotation,
        _ => 0.0,
    }
}

impl GlucoseApp {
    /// La règle du geste à cet instant : `Shift` libère le rapport d'une image.
    fn rule_of(&self, target: &ResizeTarget) -> ResizeRule {
        match target {
            ResizeTarget::Image { .. } => ResizeRule::image(self.modifiers.shift_key()),
            ResizeTarget::TextCard { .. } => ResizeRule::text_card(),
            ResizeTarget::Annotation { rule, .. } => *rule,
            ResizeTarget::Folder { .. } => ResizeRule::folder(),
            // Un groupe garde toujours son rapport (`glucose_core::groupe::echelle_du_coin`).
            ResizeTarget::Groupe { .. } => ResizeRule::image(false),
        }
    }

    /// `Ctrl` tenu, le bord d'en face suit en miroir ; lu à chaque mouvement, comme `Maj`, il se
    /// prend et se lâche en cours de geste.
    fn depuis_le_centre(&self, s: &ResizeSession, rect: AlignRect, rule: ResizeRule) -> AlignRect {
        match self.modifiers.control_key() {
            true => depuis_le_centre(s.start, s.handle, rect, rule),
            false => rect,
        }
    }

    /// **La règle du geste, le plancher du texte compris.** Une carte de texte se tire dans les deux
    /// sens, mais sa hauteur ne descend jamais sous celle de son texte. Le plancher s'exprime comme
    /// la hauteur minimale de la règle, et non par une correction après coup : c'est [`resize_rect`]
    /// qui sait quel bord est tenu, et lui seul peut faire céder l'autre sans déplacer la main.
    ///
    /// Il dépend de la largeur atteinte, puisqu'un texte reflue : il se calcule donc sur une première
    /// passe, celle qui dit où la largeur arrive.
    fn regle_du_tirage(&self, s: &ResizeSession, delta: (f64, f64)) -> ResizeRule {
        let rule = self.rule_of(&s.target);
        let ResizeTarget::TextCard { id } = &s.target else {
            return rule;
        };
        let essai = resize_rect(s.start, s.handle, delta, rule);
        let essai = self.depuis_le_centre(s, essai, rule);
        ResizeRule {
            // Une page suffit : au-delà, le texte défile.
            min_height: (self.fitted_height_of(id, essai.width)).min(hauteur_de_page(essai.width)),
            ..rule
        }
    }

    /// **La boîte que la main demande**, ancrée, bornée et adaptée au nœud ; ses bords tirés posés
    /// sur ces `lignes`, là où il y en a.
    pub(super) fn boite_tiree(&self, s: &ResizeSession, lignes: Lieux) -> AlignRect {
        let rotation = angle(&s.target);
        // Une image tournée se redimensionne dans son propre repère : le pointeur y est ramené.
        let delta = rotate(s.delta, -rotation);
        let rule = self.regle_du_tirage(s, delta);
        let mut rect = resize_rect(s.start, s.handle, delta, rule);
        if lignes != (None, None) {
            // Retenues, elles valent d'où que soit la main.
            let partout = SnapOptions {
                threshold_px: f64::INFINITY,
                ..Default::default()
            };
            let lignes = Lignes::retenues(lignes);
            rect = snap_resized_rect(s.start, s.handle, rect, &lignes, partout, rule).rect;
        }
        // Une poignée latérale ne touche pas la hauteur — mais rétrécir la largeur fait
        // refluer le texte, donc monter le plancher. Le bord haut est celui qu'on tient,
        // c'est donc le bas qui cède. Les poignées verticales, elles, sont déjà servies par
        // le plancher de la règle, qui sait laquelle des deux arêtes est ancrée.
        if let ResizeTarget::TextCard { id } = &s.target {
            if matches!(s.handle, Handle::Left | Handle::Right) {
                // Il montrait tout, il montre tout ; il défilait, il défile encore.
                let defile = self.fitted_height_of(id, s.start.width) > plafond_de_page(s.start);
                let entier = self.fitted_height_of(id, rect.width);
                rect.height = rect.height.max(match defile {
                    true => entier.min(hauteur_de_page(rect.width)),
                    false => entier,
                });
            }
        }
        // Depuis le centre, le reflet se pose en dernier : la règle porte déjà le plancher du
        // texte à la largeur reflétée, et il le recentre — la hauteur gagnée se partage.
        rect = self.depuis_le_centre(s, rect, rule);
        if rotation != 0.0 {
            rect = recenter_rotated(s.start, rect, rotation);
        }
        rect
    }

    /// Écrit cette taille, et tout ce qu'elle entraîne : un mur l'arrête, ses voisines s'écartent.
    pub(super) fn poser_la_taille(&mut self, s: &ResizeSession, rect: AlignRect) {
        let rect = self.borner_au_mur(&s.target, rect);
        self.write_resized_box(&s.target, rect);
        // Un texte dont on tire la largeur la garde.
        if let ResizeTarget::TextCard { id } = &s.target {
            if (rect.width - s.start.width).abs() > 1e-9 {
                let board = self.store.project.active_board_id.clone();
                self.store.poser_libre(&board, id, false);
            }
        }
        self.etirer_pendant_le_tirage(&s.target, s.start);
    }

    /// **Ce que l'aimant propose à la poignée tirée** : un fantôme et ses guides, rien d'autre.
    pub(super) fn proposer_une_taille(&mut self, s: &ResizeSession) {
        self.active_guides = SnapGuides::default();
        let (montre, propose) = self.lignes_proposees(s);
        let fantome = (montre != (None, None))
            .then(|| self.borner_au_mur(&s.target, self.boite_tiree(s, montre)));
        self.active_guides = SnapGuides {
            x: montre.0.map(|l| vec![l]),
            y: montre.1.map(|l| vec![l]),
        };
        if let Some(session) = self.resize_session.as_mut() {
            (session.propose, session.fantome) = (propose, fantome);
        }
    }

    /// Les lignes que le fantôme montre à ce pas, et la mémoire du geste après lui.
    fn lignes_proposees(
        &mut self,
        s: &ResizeSession,
    ) -> (Lieux, glucose_core::smart_align::proposition::Proposition) {
        let mut propose = s.propose;
        // Dans une minimisée, l'aimant ne connaît pas les voisines qu'on y voit : il se tait, comme
        // pour un glisser.
        if !self.ui.smart_align || angle(&s.target) != 0.0 || s.reduction.is_some() {
            return ((None, None), propose);
        }
        let rule = self.regle_du_tirage(s, s.delta);
        let libre = resize_rect(s.start, s.handle, s.delta, rule);
        // Les voisines de la boîte tirée, parmi ce que l'écran montre.
        let exclus = HashSet::from([s.target.id().to_string()]);
        let lignes = self.lignes_d_aimant(libre, &exclus);
        let options = self.options_d_aimant();
        let poignee = s.handle.as_str();
        let minimum = (rule.min_width, rule.min_height);
        let pris = snap_resize_sur(libre, poignee, &lignes, options, minimum).guides;
        let ligne = |g: Option<Vec<f64>>| g.and_then(|l| l.first().copied());
        let bouge = s.delta != (0.0, 0.0);
        let bord = |avant: char, debut: f64, fin: f64| match poignee.contains(avant) {
            true => debut,
            false => fin,
        };
        let main = (
            bord('l', libre.left, libre.right()),
            bord('t', libre.top, libre.bottom()),
        );
        let montre = propose.suivre(
            main,
            (
                ligne(pris.x).filter(|_| bouge),
                ligne(pris.y).filter(|_| bouge),
            ),
            (options.seuil(), self.horloge_ms()),
            rule.keep_aspect && s.handle.is_corner(),
        );
        (montre, propose)
    }

    /// **Le lâcher prend la taille du fantôme**, dans le même geste.
    pub(super) fn prendre_la_taille_du_fantome(&mut self) {
        let Some(s) = (self.resize_session.clone()).filter(|s| {
            s.moved
                && s.geste == Geste::Redimensionner
                && !matches!(s.target, ResizeTarget::Groupe { .. })
        }) else {
            return;
        };
        let lignes = s.propose.au_lacher(self.doigt_qui_se_leve());
        if lignes != (None, None) {
            let rect = self.boite_tiree(&s, lignes);
            self.poser_la_taille(&s, rect);
        }
    }

    /// TEXT-FIT-1 — la hauteur qu'une carte doit avoir à `width` pour son texte (celui en
    /// cours de saisie si elle est en édition).
    fn fitted_height_of(&self, id: &str, width: f64) -> f64 {
        let text = match self.editing_session.as_ref().filter(|s| s.ann_id == id) {
            Some(session) => session.buffer.clone(),
            None => self
                .store
                .active_board()
                .and_then(|b| b.annotations.iter().find(|a| a.id() == id))
                .and_then(|a| match a {
                    Annotation::Text { text, .. } => Some(text.clone()),
                    _ => None,
                })
                .unwrap_or_default(),
        };
        text_card_fit_height(&self.renderer.typography, &self.renderer.math, &text, width)
    }
}
