//! **Écrire, et se voir écrire** (🐞 613, fiche 756). Il posait un texte, zoomait, cliquait dessus, cliquait encore pour écrire, puis
//! cherchait où il en était.
//!
//! * **Un texte trop petit pour se lire s'approche** dès qu'on y écrit : à sa taille naturelle, son curseur restant sous la main, et
//!   le bloc entier dans ce qui se voit, au-dessus du clavier du téléphone. Lisible, rien ne bouge.
//! * **Fini, la vue revient exactement où elle était** ; enchaîner deux textes ne fait qu'un aller et un retour.
//! * **La main a bougé la vue entre-temps : elle y reste.** C'est lui qui a choisi.
//!
//! Le mot posé sur une flèche suit la même règle.
//!
//! Rien ne s'accroche à l'ouverture ni à la fermeture d'une saisie, qui ont bien des portes : la boucle regarde, à chacun de ses
//! tours, s'il y en a une ([`GlucoseApp::attente_de_la_saisie`]). « La main l'a bougée » ne s'écoute pas non plus : la vue n'est plus
//! où nous l'avions laissée.

use super::montrer::rapprocher;
use crate::app::GlucoseApp;
use crate::renderer::arrow_label::LABEL_CORPS;
use crate::renderer::richtext::TextMode;
use glucose_core::arrow;
use glucose_core::geometry::Rect;
use glucose_core::types::Viewport;
use std::time::{Duration, Instant};

/// Le plus petit corps qu'on lit sans effort, en points d'écran. De ressenti ; l'œil perd la lettre vers 6 (fiche 669).
const LISIBLE: f64 = 10.0;
/// Le temps qu'un second clic peut prendre : la vue qui repartirait avant lui le ferait tomber à côté de ce qu'il visait.
const DOUBLE_CLIC: Duration = Duration::from_millis(400);

/// Ce qu'on a quitté pour écrire.
#[derive(Debug, Clone)]
struct Approche {
    tableau: String,
    avant: Viewport,
    /// Où nous avons mis la vue, glissements de la frappe compris.
    posee: Viewport,
    finie: Option<Instant>,
    revient: bool,
}

/// L'état de la règle : le texte déjà regardé, et l'aller qui attend son retour.
#[derive(Debug, Default)]
pub struct Approcher {
    vu: Option<String>,
    aller: Option<Approche>,
}

impl GlucoseApp {
    /// **À chaque tour de la boucle** : s'approcher du texte qu'on ouvre, revenir de celui qu'on a fini. Rend le temps à attendre.
    pub(crate) fn attente_de_la_saisie(&mut self) -> Option<u64> {
        // Le bouton ou le doigt encore posé, une vue qui bouge ferait choisir du texte.
        if self.text_drag.is_some() || self.au_doigt() || self.disque.voyage.is_some() {
            return None;
        }
        match self.editing_session.as_ref().map(|s| s.ann_id.clone()) {
            Some(id) => {
                if self.attentes.approcher.vu.as_ref() != Some(&id) {
                    self.s_approcher(&id);
                    self.attentes.approcher.vu = Some(id);
                }
                None
            }
            None => {
                self.attentes.approcher.vu = None;
                self.revenir_d_ecrire()
            }
        }
    }

    /// Où la vue va, ou est.
    fn ou_va_la_vue(&self) -> Viewport {
        self.vol.cible().unwrap_or_else(|| self.store.viewport())
    }

    /// L'aller en cours, si la vue est encore à nous.
    fn notre_aller(&mut self) -> Option<Approche> {
        // Quitté en plein vol, le tableau est arrivé avant qu'on regarde où il en est (🐞 673).
        self.arriver_ailleurs();
        let ici = self.ou_va_la_vue();
        let tableau = &self.store.project.active_board_id;
        let a = self.attentes.approcher.aller.take()?;
        if a.tableau != *tableau {
            // Parti voir un autre tableau : celui qu'on écrivait reprend la vue d'avant, si elle est encore à nous (🐞 673).
            let vue = self.store.board(&a.tableau).map(|b| b.viewport);
            if vue == Some(a.posee) {
                self.store.set_viewport(&a.tableau, a.avant);
            }
            return None;
        }
        (a.posee == ici).then_some(a)
    }

    fn s_approcher(&mut self, id: &str) {
        let ici = self.ou_va_la_vue();
        let aller = self.notre_aller();
        let cible = self.vue_pour_ecrire(id, ici);
        let avant = match (&aller, cible) {
            (Some(a), _) => a.avant,
            (None, Some(_)) => ici,
            (None, None) => return,
        };
        self.attentes.approcher.aller = Some(Approche {
            tableau: self.store.project.active_board_id.to_string(),
            avant,
            posee: cible.unwrap_or(ici),
            finie: None,
            revient: false,
        });
        if let Some(cible) = cible {
            self.y_aller(cible);
        }
    }

    fn y_aller(&mut self, cible: Viewport) {
        match self.renderer.magasin.mouvement_reduit() {
            true => self.voler_d_un_coup(cible),
            false => self.voler(cible),
        }
        self.sonder();
    }

    /// Fini d'écrire : la vue d'avant, une fois passé le temps d'un second clic.
    fn revenir_d_ecrire(&mut self) -> Option<u64> {
        let mut a = self.notre_aller()?;
        if self.un_geste_suit_le_curseur() {
            // Il travaille ici, maintenant.
            return None;
        }
        if a.revient {
            // Arrivée, c'est fini ; en route, un texte qu'on ouvre garderait le même départ.
            self.attentes.approcher.aller = self.vol.en_cours().then_some(a);
            return None;
        }
        let finie = *a.finie.get_or_insert_with(Instant::now);
        let reste = DOUBLE_CLIC.saturating_sub(finie.elapsed());
        if reste.is_zero() {
            (a.posee, a.revient) = (a.avant, true);
            self.y_aller(a.avant);
            // Revenir n'est pas un lieu de plus pour `Alt+Z`.
            self.vol.prendre_le_depart();
            self.attentes.approcher.aller = Some(a);
            return None;
        }
        self.attentes.approcher.aller = Some(a);
        Some(u64::try_from(reste.as_micros().div_ceil(1000)).unwrap_or(u64::MAX))
    }

    /// **La vue d'où ce texte se lit**, depuis celle-ci ; rien s'il se lit déjà.
    fn vue_pour_ecrire(&self, id: &str, ici: Viewport) -> Option<Viewport> {
        let (ligne, corps, reduit) = self.la_ligne_et_son_corps(id)?;
        let densite = self.densite();
        if corps * reduit * ici.scale / densite >= LISIBLE {
            return None;
        }
        let scale = densite / reduit;
        let (x, y) = ici.vers_l_ecran((ligne.left, ligne.top));
        let mut vue = Viewport {
            scale,
            x: x - ligne.left * scale,
            y: y - ligne.top * scale,
        };
        let air = ligne.height * scale;
        let (droite, bas) = self.ce_qui_se_voit();
        let place = [
            (0.0, f64::from(droite)),
            (f64::from(self.ui.header_height()), f64::from(bas)),
        ];
        // Le bloc entier s'il tient, puis la ligne où l'on écrit : c'est elle qui l'emporte.
        let est_une_fleche = self.card_box(id, "").is_none();
        let entier = (self.emprise_vue(id).filter(|_| !est_une_fleche)).unwrap_or(ligne);
        for r in [entier, ligne] {
            let (g, h) = vue.vers_l_ecran((r.left, r.top));
            let (d, b) = vue.vers_l_ecran((r.right(), r.bottom()));
            let tient = |(a, z): (f64, f64), (debut, fin): (f64, f64)| z - a <= fin - debut;
            let (en_x, en_y) = ((g - air, d + air), (h - air, b + air));
            if r == ligne || tient(en_x, place[0]) {
                vue.x += rapprocher(en_x, place[0]);
            }
            if r == ligne || tient(en_y, place[1]) {
                vue.y += rapprocher(en_y, place[1]);
            }
        }
        Some(vue)
    }

    /// Le curseur et sa ligne, le corps de ses lettres, et de combien une membrane minimisée le montre réduit (fiche 278). Sur une
    /// flèche, son mot se pose au milieu du tracé.
    fn la_ligne_et_son_corps(&self, id: &str) -> Option<(Rect, f64, f64)> {
        let session = self.editing_session.as_ref()?;
        if let Some((_, corps)) = self.card_layout_of(id, &session.buffer, TextMode::Source) {
            let ligne = self.ligne_du_curseur()?;
            let reduit = ligne.height / f64::from(corps.line_height);
            return Some((ligne, f64::from(corps.body), reduit));
        }
        let board = self.store.active_board()?;
        let morceaux = arrow::morceaux_with(board.annotation(id)?, self.noeuds_du_rendu(board))?;
        let (x, y) = arrow::milieu_du_trace(&morceaux)?;
        let haut = arrow::HAUTEUR_DE_PASTILLE;
        let mot = Rect::new(x, y - haut / 2.0, 0.0, haut);
        Some((mot, f64::from(LABEL_CORPS), 1.0))
    }

    /// **La frappe a fait glisser la vue** de `depuis` à `vers` : en route, c'est l'arrivée qui glisse ; et si elle était à nous, elle
    /// l'est encore.
    pub(super) fn la_frappe_glisse(&mut self, depuis: Viewport, vers: Viewport) {
        match self.vol.cible() {
            Some(cible) if cible == depuis => {
                self.vol.decaler((vers.x - depuis.x, vers.y - depuis.y));
            }
            _ => {
                let tableau = self.store.project.active_board_id.clone();
                self.store.set_viewport(&tableau, vers);
            }
        }
        let ici = self.ou_va_la_vue();
        if let Some(a) = self.attentes.approcher.aller.as_mut() {
            if a.posee == depuis {
                a.posee = ici;
            }
        }
    }

    /// **Le bloc qu'on écrit vient de passer dans un autre tableau**, et la vue avec lui, `y_est` : fini d'écrire, elle y reprendra
    /// l'échelle d'avant. Rend la vue qu'on avait quittée pour écrire, si elle était encore à nous.
    pub(super) fn l_aller_suit_le_bloc(
        &mut self,
        a_nous: bool,
        y_est: impl Fn(Viewport) -> Viewport,
    ) -> Option<Viewport> {
        let mut a = (self.attentes.approcher.aller.take()).filter(|_| a_nous)?;
        let quittee = a.avant;
        a.tableau = self.store.project.active_board_id.to_string();
        (a.avant, a.posee) = (y_est(quittee), self.store.viewport());
        self.attentes.approcher.aller = Some(a);
        Some(quittee)
    }

    /// La vue que la frappe doit garder : celle où l'on va écrire, si l'on s'en approche encore.
    pub(super) fn vue_de_la_frappe(&self) -> Viewport {
        match self.la_vue_est_a_nous() {
            true => self.ou_va_la_vue(),
            false => self.store.viewport(),
        }
    }

    /// La vue est, ou va, là où nous l'avons mise pour écrire.
    pub(super) fn la_vue_est_a_nous(&self) -> bool {
        let ici = self.ou_va_la_vue();
        (self.attentes.approcher.aller.as_ref()).is_some_and(|a| a.posee == ici)
    }
}

#[cfg(test)]
mod tests;
