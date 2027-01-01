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
use crate::interactions::geste_de_photo::GesteDePhoto;
use glucose_core::hit_priority::{handle_cursor, PickCandidate, PickKind, PickOwner};
use glucose_core::resize::{Handle, ResizeRule};
use glucose_core::smart_align::proposition::Proposition;
use glucose_core::smart_align::{AlignRect, SnapGuides};
use glucose_core::types::Annotation;
use winit::window::CursorIcon;

pub(crate) use ajuster::ajuster_les_cartes;

mod ajuster;
mod boite;
#[cfg(test)]
mod centre_tests;
#[cfg(test)]
mod etirer_tests;
#[cfg(test)]
mod groupe_tests;
#[cfg(test)]
mod libre_tests;
#[cfg(test)]
mod monde_tests;
#[cfg(test)]
mod nommer_tests;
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
    /// Où la main en est, depuis l'appui.
    pub delta: (f64, f64),
    /// Ce que l'aimant propose, et ce que la main en a refusé.
    pub propose: Proposition,
    /// La boîte que le lâcher donnerait, si l'aimant propose une taille.
    pub fantome: Option<AlignRect>,
}

/// Ce qu'une poignée tirée fait au nœud.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Geste {
    /// La boîte change de taille.
    Redimensionner,
    /// L'image tourne autour de son centre (`Alt` + coin, ou la bande hors du coin : 🐞 128).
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
            .filter(|c| c.kind.est_une_prise())
        else {
            return false;
        };
        let Some(handle) = candidate.corner.as_deref().and_then(Handle::parse) else {
            return false;
        };
        let Some((target, start)) = self.resize_target_of(&candidate) else {
            return false;
        };
        if self.double_clic_sur_la_poignee(&target, handle) {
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
        // La bande hors d'un coin tourne sans touche (🐞 128), comme `Alt` sur le coin.
        let tourner = self.modifiers.alt_key() || candidate.kind == PickKind::Rotation;
        let geste = match (&target, tourner, handle.is_corner()) {
            (ResizeTarget::Image { .. } | ResizeTarget::Groupe { .. }, true, true) => {
                Geste::Tourner
            }
            (ResizeTarget::Image { .. }, true, false) => Geste::Recadrer,
            // Armé par le menu, un côté recadre sans touche (fiche 654).
            (ResizeTarget::Image { .. }, false, false)
                if self.geste_arme() == Some(GesteDePhoto::Recadrer) =>
            {
                Geste::Recadrer
            }
            _ => Geste::Redimensionner,
        };
        let crop_start = self
            .store
            .image(&self.store.project.active_board_id, target.id())
            .map(|img| img.crop)
            .unwrap_or_default();

        let reduction = self.renderer.reduites.de(target.id()).cloned();
        // Raccourcir rend leur place à ceux qu'il avait poussés : le tirage part d'où il les a pris.
        let pousses =
            (self.store).origines_de_la_poussee(&self.store.project.active_board_id, target.id());
        self.resize_session = Some(ResizeSession {
            pointer_start: vers_le_contenu(reduction.as_ref(), (wx, wy)),
            target,
            handle,
            start,
            moved: false,
            geste,
            crop_start,
            reduction,
            pousses,
            delta: (0.0, 0.0),
            propose: Proposition::default(),
            fantome: None,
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
            vp.vers_le_monde((screen_x, screen_y)),
        );
        let delta = (wx - session.pointer_start.0, wy - session.pointer_start.1);
        // Un mouvement nul n'écrit rien — sauf au retour exact au point d'appui, qui doit rendre la
        // boîte de départ (sinon elle reste au pas d'avant).
        if delta.0 == 0.0 && delta.1 == 0.0 && !session.moved {
            return;
        }
        session.moved = true;
        session.delta = delta;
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
                self.proposer_une_taille(&session);
                let rect = self.boite_tiree(&session, (None, None));
                self.poser_la_taille(&session, rect);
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

    /// **Le second appui sur une poignée ne tire pas.** Chacun se compte :
    /// - TEXT-FIT-3 (fiche 197, comme dans Figma) : sur le côté gauche ou droit d'un texte, il lui rend sa largeur libre ;
    /// - 🐞 501 : sur une membrane, il écrit son nom, comme partout sur son bord. Le milieu de chaque côté porte une poignée dès
    ///   qu'elle est choisie, et c'est là qu'on vise ; le premier appui a pu tomber sur le bord nu, et faire naître la poignée.
    fn double_clic_sur_la_poignee(&mut self, target: &ResizeTarget, handle: Handle) -> bool {
        let cle = format!("poignee:{}:{handle:?}", target.id());
        let sur_le_bord = self.click_count_at(target.id());
        let rang = self.click_count_at(&cle);
        self.remember_click(cle, rang);
        let cote = matches!(handle, Handle::Left | Handle::Right);
        match target {
            ResizeTarget::TextCard { id } if rang == 2 && cote => {
                self.rendre_la_largeur_libre(id);
                true
            }
            ResizeTarget::Annotation { id, .. } if rang.max(sur_le_bord) == 2 => {
                self.nommer_la_membrane(id)
            }
            _ => false,
        }
    }

    /// **Ouvre le nom de cette membrane à la saisie.** Faux si ce n'en est pas une, ou s'il s'écrit déjà.
    pub(crate) fn nommer_la_membrane(&mut self, id: &str) -> bool {
        let nom = match (self.store.active_board()).and_then(|b| b.annotation(id)) {
            Some(Annotation::Membrane { text, .. }) => text.clone().unwrap_or_default(),
            _ => return false,
        };
        if self
            .editing_session
            .as_ref()
            .is_some_and(|s| s.ann_id == id)
        {
            return false;
        }
        let selection = self.selection_opening_at(id, &nom, self.mouse_pos);
        self.start_text_edit_at(id.to_string(), nom, selection);
        true
    }

    /// Relâchement : le geste se referme sur une seule entrée d'undo, ou sur aucune s'il
    /// n'a pas bougé.
    pub fn finish_resize(&mut self) {
        self.prendre_la_taille_du_fantome();
        let Some(session) = self.resize_session.take() else {
            return;
        };
        if session.moved {
            self.etirer_au_relachement(&session.target);
            self.store.end_live_edit();
            self.apres_un_recadrage(&session);
        } else {
            self.store.cancel_live_edit();
        }
        self.active_guides = SnapGuides::default();
    }

    /// Un recadrage à la main vient de cacher une part de la photo : ce que les autres en gardent se dit.
    fn apres_un_recadrage(&mut self, session: &ResizeSession) {
        let board = self.store.project.active_board_id.clone();
        let cadre = self
            .store
            .image(&board, session.target.id())
            .map(|i| i.crop);
        if session.geste == Geste::Recadrer
            && cadre.is_some_and(|c| c != session.crop_start && !c.est_entier())
        {
            self.dire_que_la_photo_reste_entiere(&board);
        }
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
        self.prise_survolee().map(|(coin, _)| coin)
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
