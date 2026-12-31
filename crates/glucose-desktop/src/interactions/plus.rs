//! **Le « + » du nœud choisi, sous la main** (fiche 666). La loi — où il se montre — est au noyau ([`glucose_core::plus`]) ;
//! ici, quand on le montre, comment on le prend, et ce que fait le lâcher :
//!
//! * **sur un nœud**, une flèche, comme l'outil Flèche, et le nœud d'où elle part reste choisi ;
//! * **dans le vide**, un texte ouvert en écriture, relié : un seul `Ctrl+Z` défait les deux ;
//! * **sans bouger**, le même texte, juste à côté : « Répondre », de ce côté-là ([`Ou::DeCeCote`]).
//!
//! La liste se calcule une fois par image, avant le dessin ; le dessin, la sonde et le clic la lisent.

use crate::app::GlucoseApp;
use crate::interactions::repondre::{le_noeud_a_qui_repondre, Ou};
use crate::interactions::tools::{text_card, DrawSession, NEW_TEXT};
use crate::ui::ActiveTool;
use glucose_core::arrow::Noeuds;
use glucose_core::plus::{les_plus, zone, Plus, PRISE_AU_DOIGT, PRISE_A_LA_SOURIS};
use glucose_core::quadtree::{noeud_par_id, Noeud};
use glucose_core::types::Annotation;

impl GlucoseApp {
    /// La demi-prise de la main qui agit : celle du doigt tant qu'aucune souris n'est revenue.
    fn prise_du_plus(&self) -> f64 {
        if self.ui.au_doigt {
            PRISE_AU_DOIGT
        } else {
            PRISE_A_LA_SOURIS
        }
    }

    /// Avant chaque image : les « + » à montrer. Changés, l'image se redessine là où ils étaient et là où ils sont.
    pub(crate) fn suivre_les_plus(&mut self) {
        let neufs = self.plus_a_montrer().unwrap_or_default();
        if neufs != self.ui.plus {
            self.ui.plus = neufs;
            self.sonder();
        }
    }

    /// Ils ne se montrent qu'au repos : ni pendant un geste, ni pendant qu'on écrit, ni là où rien ne se change.
    fn plus_a_montrer(&mut self) -> Option<Vec<Plus>> {
        let en_geste = self.draw_session.is_some()
            || self.bend_session.is_some()
            || self.resize_session.is_some()
            || self.is_dragging_item
            || self.selection_box.is_some()
            || self.editing_session.is_some();
        let ferme = self.ui.sans_interface() || self.ui.au_passe || self.store.lecteur();
        if en_geste || ferme || self.ui.active_tool != ActiveTool::Select {
            return None;
        }
        if self.store.fenetre_des_liens().is_some() {
            return None;
        }
        let id = le_noeud_a_qui_repondre(&self.store)?;
        // Ce qu'une minimisée porte se dessine ailleurs qu'à sa place : rien ne s'y attrape.
        if self.renderer.reduites.de(&id).is_some() {
            return None;
        }
        let board = self.store.active_board()?;
        let boite = match noeud_par_id(board, &id)? {
            Noeud::Image(photo) => photo.bounds(),
            // La boîte que l'œil voit : un texte mis en page ici, une membrane et son titre.
            Noeud::Annotation(a) => (self.renderer.noeuds_du_rendu(board))
                .boite_montree(a)
                .unwrap_or_else(|| a.encre()),
            autre => autre.rect()?,
        };
        let main = (self.zoom_logique(), self.prise_du_plus());
        let rangs = (self.renderer).rangs_du_present(&self.store, zone(boite, main));
        let board = self.store.active_board()?;
        let noeuds = self.renderer.noeuds_du_rendu(board);
        // Il lit les tracés sans en chercher aucun : l'image à venir a sa tranche pour cela, et celle d'après le corrigera.
        // Une prise du nœud passe avant lui (coin d'une photo tournée) : là, il ne se prendrait pas, il ne se montre pas.
        let place = self.ce_qui_se_voit();
        let montrable = |p: &Plus| self.est_entier(p, place) && !self.une_prise_est_en(p.centre);
        let plus = (self.renderer.itineraires)
            .sans_chercher(|| les_plus(board, &rangs, (&id, boite), main, noeuds, montrable));
        Some(plus)
    }

    /// Tient-il tout entier dans ce qui se voit du canevas ? Coupé par le bord, il se vise mal ; sous la bande ou sous la barre d'un
    /// choix, c'est elle que le doigt toucherait.
    fn est_entier(&self, plus: &Plus, (droite, bas): (f32, f32)) -> bool {
        let (x, y) = self.store.viewport().vers_l_ecran(plus.centre);
        // Un pixel de plus autour : son bord est adouci.
        let demi = f64::from(crate::renderer::plus::COTE) / 2.0 * self.densite() + 1.0;
        let tient = |v: f64, debut: f32, fin: f32| {
            v - demi >= f64::from(debut) && v + demi <= f64::from(fin)
        };
        tient(x, 0.0, droite) && tient(y, self.ui.header_height(), bas)
    }

    /// La souris est-elle sur un « + » ?
    pub(crate) fn survole_un_plus(&self) -> bool {
        let demi = self.prise_du_plus() / self.zoom_logique();
        let ici = self.store.viewport().vers_le_monde(self.mouse_pos);
        self.ui.plus.iter().any(|p| p.est_vise(ici, demi))
    }

    /// **L'appui prend-il un « + » ?** Une flèche naît du côté qu'il montre, et suit la main.
    pub(crate) fn prendre_un_plus(&mut self, (wx, wy): (f64, f64)) -> bool {
        let demi = self.prise_du_plus() / self.zoom_logique();
        let vise = self.ui.plus.iter().find(|p| p.est_vise((wx, wy), demi));
        let Some(plus) = vise.copied() else {
            return false;
        };
        let Some(source) = le_noeud_a_qui_repondre(&self.store) else {
            return false;
        };
        let board = self.store.project.active_board_id.clone();
        let id = self.store.generate_id("arrow");
        let ((x, y), (x2, y2)) = (plus.bord, plus.centre);
        let mut fleche = Annotation::arrow(&id, x, y, x2, y2);
        if let Annotation::Arrow { source_id, .. } = &mut fleche {
            *source_id = Some(source.clone());
        }
        self.store.begin_live_edit();
        self.store.add_annotation(&board, fleche);
        self.draw_session = Some(DrawSession {
            id,
            start: (wx, wy),
            source: Some(source),
            plus: Some(plus.cote),
            depart: None,
        });
        self.sonder();
        true
    }

    /// **Lâché dans le vide** : la flèche du geste s'efface, et un texte naît au bout de la sienne, ouvert en écriture. Rend
    /// `false` si la flèche visait un nœud : elle se finit comme toute flèche.
    pub(crate) fn finir_un_plus(&mut self, session: &DrawSession) -> bool {
        let (Some(cote), Some(source)) = (session.plus, session.source.as_deref()) else {
            return false;
        };
        let board = self.store.project.active_board_id.clone();
        let Some(Annotation::Arrow {
            x,
            y,
            x2,
            y2,
            target_id,
            ..
        }) = self.store.project.annotation(&board, &session.id).cloned()
        else {
            return false;
        };
        // La main a-t-elle tiré ? Sinon, ce qu'un tremblement a pu viser ne compte pas.
        let la = self.store.viewport().vers_le_monde(self.mouse_pos);
        let parcouru = (la.0 - session.start.0).hypot(la.1 - session.start.1);
        let tire = parcouru * self.store.viewport().scale > self.tremblement();
        if tire && target_id.is_some() {
            return false;
        }
        self.store.cancel_live_edit();
        if !tire {
            self.naitre_a_cote(source, Ou::DeCeCote(cote));
            return true;
        }
        let (id, fleche) = (
            self.store.generate_id("text"),
            self.store.generate_id("arrow"),
        );
        let r = &self.renderer;
        let mut texte = text_card(&r.typography, &r.math, &id, 0.0, 0.0, NEW_TEXT);
        let Some(taille) = texte.rect().map(|r| (r.width, r.height)) else {
            return true;
        };
        let (tx, ty) = cote.poser((x2, y2), taille);
        texte.translate(tx, ty);
        let mut lien = Annotation::arrow(&fleche, x, y, x2, y2);
        if let Annotation::Arrow {
            source_id,
            target_id,
            ..
        } = &mut lien
        {
            *source_id = Some(source.to_string());
            *target_id = Some(id.clone());
        }
        self.store.begin_live_edit();
        // La flèche d'abord : le dernier posé est celui qui reste choisi.
        self.store.add_annotation(&board, lien);
        self.store.add_annotation(&board, texte);
        self.faire_entrer_par_la_fleche(&board, &fleche);
        self.store.end_live_edit();
        self.ecrire_dans_le_noeud_neuf(id, NEW_TEXT);
        true
    }

    /// **`Échap` pendant qu'une flèche se trace** : elle s'efface, et le nœud d'où elle partait redevient le choix.
    pub(crate) fn renoncer_au_trace_d_une_fleche(&mut self) -> bool {
        let Some(session) = self.draw_session.take() else {
            return false;
        };
        self.store.cancel_live_edit();
        self.store.clear_selection();
        self.rechoisir_sa_source(&session);
        self.sonder();
        true
    }

    /// **Le nœud d'où un « + » s'est tiré redevient le choix** : ses « + » se montrent de nouveau, et relier le même texte à un second
    /// ne demande pas de le retoucher. Une flèche de l'outil, elle, reste choisie.
    pub(super) fn rechoisir_sa_source(&mut self, session: &DrawSession) {
        let (Some(_), Some(source)) = (session.plus, session.source.clone()) else {
            return;
        };
        let tableau = &self.store.project.active_board_id;
        let photo = self.store.image(tableau, &source).is_some();
        self.store.clear_selection();
        if photo {
            self.store.set_selected_image_ids(vec![source]);
        } else {
            self.store.set_selected_annotation_ids(vec![source]);
        }
    }
}

#[cfg(test)]
mod tests;
