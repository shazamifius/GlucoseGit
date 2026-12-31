//! Gestion des curseurs contextuels (Roadmap 1.18, R-18, 2.10).
//!
//! Le curseur annonce le geste avant le clic : au-dessus d'une poignée, il prend la forme
//! du redimensionnement (`↔`, `↕`, `⤡`, `⤢`) que `hit_priority::handle_cursor` nomme.

use crate::app::GlucoseApp;
use crate::interactions::resize::cursor_for;
use crate::ui::ActiveTool;
use winit::window::CursorIcon;

/// **Le curseur de la fenêtre**, ce que Glucose en sait.
#[derive(Default)]
pub struct Curseur {
    /// A-t-il été posé au moins une fois dans cette fenêtre ?
    ///
    /// `(0, 0)` est une position parfaitement valide, donc indiscernable de « on ne sait pas
    /// encore » -- et c'est la valeur de départ. Sans ce drapeau, une fenêtre qu'on vient
    /// d'ouvrir zoome autour de son coin supérieur gauche.
    pub vu: bool,
    /// **Le doigt qui le menait s'est levé** (🐞 446) : rien n'est survolé, jusqu'à ce qu'un doigt ou une souris revienne. La
    /// place, elle, reste sue : « Coller » pose où l'on a touché.
    pub leve: bool,
    /// **La flèche courbe de la rotation**, dessinée par Glucose (🐞 128) : les curseurs du
    /// système n'en ont pas. Elle naît avec la fenêtre.
    pub tourner: Option<winit::window::CustomCursor>,
}

impl GlucoseApp {
    /// Le curseur qui convient à l'outil actif et à l'état d'interaction.
    pub fn current_cursor(&self) -> CursorIcon {
        if let Some(bord) = self.bord_sous(self.mouse_pos) {
            // En mode référence, la fenêtre se prend par ses bords (fiche 51 § 5).
            CursorIcon::from(bord)
        } else if let Some(champ) = self.curseur_du_champ() {
            // Un champ de nombre du dock se glisse, ou se tape (CHAMP-1).
            champ
        } else if self.ui.roue.as_ref().is_some_and(|r| r.vise.is_some()) {
            // La pipette armée vise hors de la roue : la croix dit le point qu'elle prend
            // (PIPETTE-2) ; sur la roue, elle ne vise rien, la flèche revient.
            CursorIcon::Crosshair
        } else if self.is_panning {
            CursorIcon::Grabbing
        } else if self.ui.active_tool == ActiveTool::Pan {
            CursorIcon::Grab
        } else if let Some(session) = &self.resize_session {
            cursor_for(session.handle)
        } else if self.glisser.opacite.is_some() {
            // Une réglette qui se tire de gauche à droite (fiche 216).
            CursorIcon::EwResize
        } else if self.is_dragging_item {
            CursorIcon::Move
        } else if self.la_neuve_est_sous(self.mouse_pos) {
            // L'outil en main ne vise rien sur ses mots (fiche 708).
            CursorIcon::Default
        } else if (self.l_allumage_sous((self.mouse_pos.0 as f32, self.mouse_pos.1 as f32)))
            .is_some()
        {
            // Ni sur les ronds d'un mot allumé (fiche 714) : un clic y mène.
            CursorIcon::Pointer
        } else if let Some(handle) = self.hovered_handle() {
            cursor_for(handle)
        } else if self.survole_un_plus() {
            // Il promet une flèche : la même croix que son outil.
            CursorIcon::Crosshair
        } else if self.echanges.un_collage_tarde() {
            // L'application d'où vient le collage tarde (🐞 305) ; on continue, là aussi.
            CursorIcon::Progress
        } else if self.editing_session.is_some() || self.ui.active_tool == ActiveTool::Text {
            CursorIcon::Text
        } else if self.ui.active_tool == ActiveTool::Arrow {
            CursorIcon::Crosshair
        } else if self.attentes.detourage.is_some() {
            // Un détourage se fait sur son fil (DETOURER-1) : le signe du système d'un travail
            // de fond, pendant lequel on continue — aucun message.
            CursorIcon::Progress
        } else {
            CursorIcon::Default
        }
    }

    /// Met à jour le curseur de la fenêtre winit. Là où il dirait la poignée d'un coin qui tourne
    /// — survolée dans sa bande, ou tirée en tournant —, c'est la flèche courbe (🐞 128).
    pub fn update_cursor(&mut self) {
        let icone = self.current_cursor();
        let cursor: winit::window::Cursor = match (&self.curseur.tourner, self.coin_qui_tourne()) {
            (Some(courbe), Some(coin)) if icone == cursor_for(coin) => courbe.clone().into(),
            _ => icone.into(),
        };
        if let Some(window) = &self.window {
            window.set_cursor(cursor);
        }
    }
}
