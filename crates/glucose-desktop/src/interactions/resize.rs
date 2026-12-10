//! Le redimensionnement interactif : une poignée tirée, un nœud qui suit (RESIZE-1).
//!
//! C'est le branchement de trois briques du noyau qui existaient sans appelant :
//! `hit_priority` (la poignée sous le curseur), `resize` (l'ancrage, le minimum, le rapport)
//! et `smart_align::snap_resize` (le magnétisme). Le motif est celui du déplacement
//! (`interactions/drag.rs`) : `begin_live_edit` à l'appui, des écritures dans le document
//! à chaque mouvement, `end_live_edit` au relâchement — **une** entrée d'undo par geste
//! (§ 3.6). `Échap` pendant le geste rend la taille de départ et n'en laisse aucune.
//!
//! Deux nœuds ont une règle à eux, documentée dans le renderer : la hauteur d'une carte de
//! texte suit son texte (TEXT-FIT-1, `renderer/card.rs`) — le geste ne tire que sa
//! largeur et écrit la hauteur reflué ; une image conserve son rapport sur les coins,
//! `Shift` le libère (RESIZE-3, `glucose_core::resize`).
//!
//! # `Alt` change le geste, et la poignée dit lequel (RECADRAGE-1)
//!
//! Sur une image, `Alt` tenu à l'appui fait faire autre chose aux poignées : un **coin**
//! tourne, un **côté** recadre. La symétrie n'est pas décorative — un côté « n'a pas d'azimut
//! propre », donc il ne pouvait pas tourner, et `Alt` sur un côté était sans effet ; un coin
//! n'a pas de bord à lui, donc il ne peut pas recadrer. Chaque poignée porte le seul geste
//! qu'elle sait faire, et le même modificateur dit « pas la taille, autre chose ».

use crate::app::GlucoseApp;
use crate::canvas::screen_to_world;
use crate::renderer::card::text_card_fit_height;
use glucose_core::hit_priority::{handle_cursor, PickCandidate, PickKind, PickOwner};
use glucose_core::resize::{depuis_le_centre, resize_rect, snap_resized_rect, Handle, ResizeRule};
use glucose_core::smart_align::{AlignRect, SnapGuides};
use glucose_core::types::Annotation;
use std::collections::HashSet;
use winit::window::CursorIcon;

pub(crate) use ajuster::ajuster_les_cartes;

mod ajuster;
#[cfg(test)]
mod centre_tests;
#[cfg(test)]
mod etirer_tests;
#[cfg(test)]
mod groupe_tests;
#[cfg(test)]
mod libre_tests;
#[cfg(test)]
mod proof;
#[cfg(test)]
pub(crate) mod tests;

/// Le nœud que le geste redimensionne.
#[derive(Debug, Clone, PartialEq)]
pub enum ResizeTarget {
    Image {
        id: String,
        rotation: f64,
        /// Retournée (MIROIR-1) : son bord gauche à l'écran est le bord droit de la photo.
        miroir: bool,
    },
    TextCard {
        id: String,
    },
    Annotation {
        id: String,
        rule: ResizeRule,
    },
    Folder {
        id: String,
    },
    /// **La sélection entière** (fiche 53 § 10) : la pose de départ de chacun de ses nœuds.
    Groupe {
        departs: Vec<glucose_core::store::Depart>,
    },
}

impl ResizeTarget {
    pub fn id(&self) -> &str {
        match self {
            Self::Image { id, .. }
            | Self::TextCard { id }
            | Self::Annotation { id, .. }
            | Self::Folder { id } => id,
            Self::Groupe { .. } => "groupe",
        }
    }
}

/// Un geste en cours : ce qu'il faut retenir de l'appui pour interpréter chaque mouvement.
///
/// Ce n'est pas une copie du document mais l'état **de départ** du geste, sans lequel un
/// déplacement du pointeur ne se traduit pas en rectangle (même rôle que
/// `glisser.base` pour le déplacement).
#[derive(Debug, Clone)]
pub struct ResizeSession {
    pub target: ResizeTarget,
    pub handle: Handle,
    /// Boîte de départ, monde, origine haut-gauche. Pour une image tournée : sa boîte non
    /// tournée autour du même centre.
    pub start: AlignRect,
    pub pointer_start: (f64, f64),
    /// Le pointeur a-t-il bougé ? Un simple clic sur une poignée n'est pas un geste et ne
    /// laisse pas d'entrée d'undo.
    pub moved: bool,
    /// Ce que le geste fait de la poignée : redimensionner, ou — `Alt` tenu sur une image —
    /// tourner par un coin, recadrer par un côté.
    ///
    /// Décidé à l'appui et non relu à chaque mouvement : relâcher `Alt` en cours de route
    /// changerait de geste au milieu, et l'utilisateur verrait sa rotation devenir un
    /// redimensionnement sans avoir rien lâché.
    pub geste: Geste,
    /// Le recadrage de l'image au départ du geste, quand le geste recadre.
    pub crop_start: glucose_core::types::Recadrage,
    /// La minimisée qui porte le nœud (fiche 278) : la main s'y lit en points vrais, sa poignée
    /// la suit. Un groupe n'en a pas : son cadre est à la place vraie.
    pub reduction: Option<glucose_core::membrane_reduite::Reduction>,
    /// Ce qu'une étirée tirée a poussé, depuis sa place d'origine (fiche 278).
    pub pousses: Vec<(String, AlignRect)>,
}

/// Ce qu'une poignée tirée fait au nœud.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Geste {
    /// La boîte change de taille.
    Redimensionner,
    /// L'image tourne autour de son centre (`Alt` + coin).
    Tourner,
    /// L'image se recadre par ce bord (`Alt` + côté) — RECADRAGE-1.
    Recadrer,
}

/// Le curseur winit d'une poignée, via le nom CSS que le noyau connaît.
pub fn cursor_for(handle: Handle) -> CursorIcon {
    handle_cursor(handle.as_str())
        .parse()
        .unwrap_or(CursorIcon::Default)
}

impl GlucoseApp {
    /// S'il y a une poignée sous `(wx, wy)`, ouvre le geste et rend `true`.
    pub fn begin_resize_at(&mut self, wx: f64, wy: f64) -> bool {
        let Some(candidate) = self
            .pick_candidate_at(wx, wy)
            .filter(|c| c.kind == PickKind::Handle)
        else {
            return false;
        };
        let Some(handle) = candidate.corner.as_deref().and_then(Handle::parse) else {
            return false;
        };
        let Some((target, start)) = self.resize_target_of(&candidate) else {
            return false;
        };
        if self.double_clic_sur_le_cote(&target, handle) {
            return true;
        }
        if self
            .editing_session
            .as_ref()
            .is_some_and(|s| s.ann_id != target.id())
        {
            self.commit_editing();
        }

        self.store.begin_live_edit();
        // `Alt` sur une image change le geste, et la poignée dit lequel : un coin tourne —
        // un côté n'a pas d'azimut propre, il en partagerait un avec son opposé —, un côté
        // recadre — un coin n'a pas de bord à lui. Une image, parce qu'elle est le seul nœud
        // dont le modèle porte un angle et un cadrage.
        let geste = match (&target, self.modifiers.alt_key(), handle.is_corner()) {
            (ResizeTarget::Image { .. } | ResizeTarget::Groupe { .. }, true, true) => {
                Geste::Tourner
            }
            (ResizeTarget::Image { .. }, true, false) => Geste::Recadrer,
            _ => Geste::Redimensionner,
        };
        let crop_start = self
            .store
            .image(&self.store.project.active_board_id, target.id())
            .map(|img| img.crop)
            .unwrap_or_default();

        let reduction = self.renderer.reduites.de(target.id()).cloned();
        self.resize_session = Some(ResizeSession {
            pointer_start: vers_le_contenu(reduction.as_ref(), (wx, wy)),
            target,
            handle,
            start,
            moved: false,
            geste,
            crop_start,
            reduction,
            pousses: Vec::new(),
        });
        true
    }

    /// Le nœud désigné par une poignée, et sa boîte de départ.
    fn resize_target_of(&self, candidate: &PickCandidate) -> Option<(ResizeTarget, AlignRect)> {
        let board = self.store.active_board()?;
        let id = candidate.id.clone();
        match candidate.owner {
            PickOwner::Image => {
                let img = board.images.iter().find(|i| i.id == id)?;
                Some((
                    ResizeTarget::Image {
                        id,
                        rotation: img.rotation,
                        miroir: img.miroir,
                    },
                    img.rect(),
                ))
            }
            PickOwner::Annotation | PickOwner::Membrane => {
                let ann = board.annotations.iter().find(|a| a.id() == id)?;
                let rect = ann.rect()?;
                let target = match ann {
                    Annotation::Text { .. } => ResizeTarget::TextCard { id },
                    Annotation::Sticky { .. } => ResizeTarget::Annotation {
                        id,
                        rule: ResizeRule::sticky(),
                    },
                    Annotation::Membrane { .. } => ResizeTarget::Annotation {
                        id,
                        rule: ResizeRule::membrane(),
                    },
                    Annotation::Arrow { .. } => return None,
                };
                Some((target, rect))
            }
            PickOwner::Folder => {
                let folder = board.folders.iter().find(|f| f.id == id)?;
                Some((ResizeTarget::Folder { id }, folder.rect()))
            }
            PickOwner::Arrow => None,
            PickOwner::Groupe => {
                let departs = self.store.depart_de_la_selection(&board.id);
                Some((ResizeTarget::Groupe { departs }, self.emprise_du_groupe()?))
            }
        }
    }

    /// Le pointeur a bougé pendant le geste : recalcule la boîte et l'écrit dans le document.
    pub fn handle_resize_move(&mut self, screen_x: f64, screen_y: f64) {
        let Some(session) = self.resize_session.as_mut() else {
            return;
        };
        let vp = self.store.viewport();
        let (wx, wy) = vers_le_contenu(
            session.reduction.as_ref(),
            screen_to_world(screen_x, screen_y, &vp),
        );
        let delta = (wx - session.pointer_start.0, wy - session.pointer_start.1);
        // Un mouvement nul n'écrit rien — sauf au retour exact au point d'appui, qui doit rendre la
        // boîte de départ (sinon elle reste au pas d'avant).
        if delta.0 == 0.0 && delta.1 == 0.0 && !session.moved {
            return;
        }
        session.moved = true;
        let session = session.clone();
        if let ResizeTarget::Groupe { departs } = &session.target {
            self.transformer_le_groupe(&session, departs, (wx, wy), delta);
            self.sonder();
            return;
        }
        match session.geste {
            Geste::Tourner => self.write_rotation(&session, (wx, wy)),
            Geste::Recadrer => self.write_crop(&session, delta),
            Geste::Redimensionner => {
                let rule = self.rule_of(&session.target);
                let (rect, guides) = self.resized_box(&session, rule, delta);
                let rect = self.borner_au_mur(&session.target, rect);
                self.write_resized_box(&session.target, rect);
                // TEXT-FIT-3 : un texte dont on tire la largeur la garde (fiche 197).
                if let ResizeTarget::TextCard { id } = &session.target {
                    if (rect.width - session.start.width).abs() > 1e-9 {
                        let board = self.store.project.active_board_id.clone();
                        self.store.poser_libre(&board, id, false);
                    }
                }
                self.active_guides = guides;
                self.etirer_pendant_le_tirage(&session.target, session.start);
            }
        }
        self.sonder();
    }

    /// **Ce que le pointeur demande au groupe** — sa mise à l'échelle par un coin, ou sa rotation
    /// (`Alt`) —, écrit sur tous ses nœuds depuis leur pose de départ, autour de l'origine
    /// choisie (fiche 53 § 10). Une carte de texte rétrécie remonte sa hauteur à son texte.
    fn transformer_le_groupe(
        &mut self,
        session: &ResizeSession,
        departs: &[glucose_core::store::Depart],
        pointeur: (f64, f64),
        delta: (f64, f64),
    ) {
        use glucose_core::groupe::{echelle_du_centre, echelle_du_coin, rotation_du_coin};
        let t = match session.geste {
            Geste::Tourner => rotation_du_coin(
                session.start,
                session.pointer_start,
                pointeur,
                self.modifiers.shift_key(),
            ),
            _ if self.modifiers.control_key() => {
                echelle_du_centre(session.start, session.handle, delta)
            }
            _ => echelle_du_coin(session.start, session.handle, delta),
        };
        let board = self.store.project.active_board_id.clone();
        self.store
            .transformer_la_selection(&board, departs, t, self.ui.origine_du_groupe);
        for depart in departs {
            if let glucose_core::store::Depart::Boite { id, .. } = depart {
                self.fit_text_card_height(id);
            }
        }
    }

    /// **Le recadrage que le pointeur demande**, écrit sur l'image avec la boîte qui va avec.
    ///
    /// Le geste repart toujours du cadrage **du début** : deux mouvements du même endroit au
    /// même endroit donnent le même résultat, quel que soit le nombre d'événements entre les
    /// deux — la règle de la rotation (ROT-1), pour la même raison. Le déplacement est ramené
    /// dans le repère de l'image, et la boîte recule de ce qu'on retire pour que le contenu
    /// ne bouge pas : c'est le noyau qui la calcule, comme pour les bordures.
    fn write_crop(&mut self, session: &ResizeSession, delta: (f64, f64)) {
        let ResizeTarget::Image {
            id,
            rotation,
            miroir,
        } = &session.target
        else {
            return;
        };
        let local = rotate(delta, -rotation);
        let depart = (
            session.start.left,
            session.start.top,
            session.start.width,
            session.start.height,
        );
        // Retournée, sa gauche à l'écran est la droite de la photo (MIROIR-1).
        let (nouveau, (x, y, w, h)) =
            session
                .crop_start
                .en_tirant_le_bord_vu(session.handle, local, depart, *miroir);
        let rect = recenter_rotated(
            session.start,
            AlignRect {
                left: x,
                top: y,
                width: w,
                height: h,
            },
            *rotation,
        );
        let board = self.store.project.active_board_id.clone();
        self.store.update_image(&board, id, |img| {
            img.crop = nouveau;
            img.x = rect.left + rect.width / 2.0;
            img.y = rect.top + rect.height / 2.0;
            img.width = rect.width;
            img.height = rect.height;
        });
    }

    /// L'angle que le pointeur demande, écrit sur le nœud.
    ///
    /// Le geste repart toujours de l'angle **du début** : deux mouvements du même endroit au
    /// même endroit donnent le même résultat, quel que soit le nombre d'événements reçus
    /// entre les deux (ROT-1). `Maj` verrouille sur les huit directions des poignées.
    fn write_rotation(&mut self, session: &ResizeSession, pointer: (f64, f64)) {
        let ResizeTarget::Image { id, rotation, .. } = &session.target else {
            return;
        };
        let centre = (
            session.start.left + session.start.width / 2.0,
            session.start.top + session.start.height / 2.0,
        );
        let angle = glucose_core::rotate::normalize(glucose_core::rotate::rotation_from_drag(
            centre,
            session.pointer_start,
            pointer,
            *rotation,
            self.modifiers.shift_key(),
        ));
        let board = self.store.project.active_board_id.clone();
        self.store
            .update_image(&board, id, |img| img.rotation = angle);
    }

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

    /// La boîte que le pointeur demande, ancrée, bornée, aimantée, puis adaptée au nœud.
    fn resized_box(
        &mut self,
        session: &ResizeSession,
        rule: ResizeRule,
        delta: (f64, f64),
    ) -> (AlignRect, SnapGuides) {
        let rotation = match session.target {
            ResizeTarget::Image { rotation, .. } => rotation,
            _ => 0.0,
        };
        // Une image tournée se redimensionne dans son propre repère : le pointeur y est ramené.
        let delta = rotate(delta, -rotation);
        // Une carte de texte se tire dans les deux sens — mais sa hauteur ne descend jamais
        // sous celle de son texte : **la liberté n'empêche pas la contrainte**. Le plancher
        // s'exprime comme la hauteur minimale de la règle, et non par une correction du
        // rectangle après coup : c'est [`resize_rect`] qui sait quel bord est tenu, et lui
        // seul peut faire céder l'autre sans déplacer la main.
        //
        // Le plancher dépend de la largeur atteinte, puisqu'un texte reflue : il se calcule
        // donc sur une première passe, celle qui dit où la largeur arrive.
        // RESIZE-4 : `Ctrl` tenu, le bord d'en face suit en miroir (sa note `text-n3rk-2536`) ;
        // lu à chaque mouvement, comme `Maj`, il se prend et se lâche en cours de geste.
        let au_centre = self.modifiers.control_key();
        let centre = |rect: AlignRect, rule: ResizeRule| match au_centre {
            true => depuis_le_centre(session.start, session.handle, rect, rule),
            false => rect,
        };
        let rule = match &session.target {
            ResizeTarget::TextCard { id } => {
                let essai = resize_rect(session.start, session.handle, delta, rule);
                let essai = centre(essai, rule);
                ResizeRule {
                    min_height: self.fitted_height_of(id, essai.width),
                    ..rule
                }
            }
            _ => rule,
        };

        let free = resize_rect(session.start, session.handle, delta, rule);
        let (mut rect, guides) = if self.ui.smart_align && rotation == 0.0 {
            // Les voisines de la boîte tirée, parmi ce que l'écran montre (SNAP-4).
            let exclus = HashSet::from([session.target.id().to_string()]);
            let lignes = self.lignes_d_aimant(free, &exclus);
            let opts = self.options_d_aimant();
            let snapped =
                snap_resized_rect(session.start, session.handle, free, &lignes, opts, rule);
            (snapped.rect, snapped.guides)
        } else {
            (free, SnapGuides::default())
        };

        // Une poignée latérale ne touche pas la hauteur — mais rétrécir la largeur fait
        // refluer le texte, donc monter le plancher. Le bord haut est celui qu'on tient,
        // c'est donc le bas qui cède. Les poignées verticales, elles, sont déjà servies par
        // `min_height` ci-dessus, qui sait laquelle des deux arêtes est ancrée.
        if let ResizeTarget::TextCard { id } = &session.target {
            if matches!(session.handle, Handle::Left | Handle::Right) {
                rect.height = rect.height.max(self.fitted_height_of(id, rect.width));
            }
        }
        // Depuis le centre, le reflet se pose en dernier : la règle porte déjà le plancher du
        // texte à la largeur reflétée, et il le recentre — la hauteur gagnée se partage.
        rect = centre(rect, rule);
        if rotation != 0.0 {
            rect = recenter_rotated(session.start, rect, rotation);
        }
        (rect, guides)
    }

    fn write_resized_box(&mut self, target: &ResizeTarget, rect: AlignRect) {
        let board = self.store.project.active_board_id.clone();
        match target {
            ResizeTarget::Image { id, .. } => self.store.set_image_rect(&board, id, rect),
            ResizeTarget::TextCard { id } | ResizeTarget::Annotation { id, .. } => {
                self.store.set_annotation_rect(&board, id, rect)
            }
            ResizeTarget::Folder { id } => self.store.set_folder_rect(&board, id, rect),
            // Le groupe ne passe pas par une boîte : `transformer_le_groupe` l'écrit en entier.
            ResizeTarget::Groupe { .. } => false,
        };
    }

    /// **TEXT-FIT-3 — le double-clic sur le côté d'un texte lui rend sa largeur libre** (fiche
    /// 197, comme dans Figma). Chaque appui sur une poignée se compte ; le second, sur le côté
    /// gauche ou droit d'un texte, ne tire pas : il libère.
    fn double_clic_sur_le_cote(&mut self, target: &ResizeTarget, handle: Handle) -> bool {
        let cle = format!("poignee:{}:{handle:?}", target.id());
        let rang = self.click_count_at(&cle);
        self.remember_click(cle, rang);
        let cote = matches!(handle, Handle::Left | Handle::Right);
        let ResizeTarget::TextCard { id } = target else {
            return false;
        };
        if rang != 2 || !cote {
            return false;
        }
        let id = id.clone();
        self.rendre_la_largeur_libre(&id);
        true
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

    /// Relâchement : le geste se referme sur une seule entrée d'undo, ou sur aucune s'il
    /// n'a pas bougé.
    pub fn finish_resize(&mut self) {
        let Some(session) = self.resize_session.take() else {
            return;
        };
        if session.moved {
            self.etirer_au_relachement(&session.target);
            self.store.end_live_edit();
        } else {
            self.store.cancel_live_edit();
        }
        self.active_guides = SnapGuides::default();
    }

    /// `Échap` : le nœud reprend sa taille de départ, la pile d'undo n'en garde rien.
    pub fn cancel_resize(&mut self) -> bool {
        if self.resize_session.take().is_none() {
            return false;
        }
        self.store.cancel_live_edit();
        self.active_guides = SnapGuides::default();
        self.sonder();
        true
    }

    /// La poignée sous le pointeur hors de tout geste — pour annoncer le geste par le curseur.
    pub fn hovered_handle(&self) -> Option<Handle> {
        if self.mouse_pos.1 < self.ui.header_height() as f64
            || self.selection_box.is_some()
            || self.is_dragging_item
        {
            return None;
        }
        let vp = self.store.viewport();
        let (wx, wy) = screen_to_world(self.mouse_pos.0, self.mouse_pos.1, &vp);
        let candidate = self
            .pick_candidate_at(wx, wy)
            .filter(|c| c.kind == PickKind::Handle)?;
        candidate.corner.as_deref().and_then(Handle::parse)
    }
}

/// Le point vrai sous `p` du monde dessiné, dans la minimisée qui porte le nœud tiré (fiche 278).
fn vers_le_contenu(
    r: Option<&glucose_core::membrane_reduite::Reduction>,
    p: (f64, f64),
) -> (f64, f64) {
    r.map_or(p, |r| r.depuis_le_monde(p))
}

fn rotate((x, y): (f64, f64), angle: f64) -> (f64, f64) {
    if angle == 0.0 {
        return (x, y);
    }
    let (c, s) = (angle.cos(), angle.sin());
    (x * c - y * s, x * s + y * c)
}

/// Une image tournée : la boîte calculée dans le repère de l'image est reposée dans le
/// monde en faisant tourner le déplacement de son centre.
fn recenter_rotated(start: AlignRect, local: AlignRect, rotation: f64) -> AlignRect {
    let (cx0, cy0) = (
        start.left + start.width / 2.0,
        start.top + start.height / 2.0,
    );
    let (cx, cy) = (
        local.left + local.width / 2.0,
        local.top + local.height / 2.0,
    );
    let (dx, dy) = rotate((cx - cx0, cy - cy0), rotation);
    AlignRect::new(
        cx0 + dx - local.width / 2.0,
        cy0 + dy - local.height / 2.0,
        local.width,
        local.height,
    )
}
