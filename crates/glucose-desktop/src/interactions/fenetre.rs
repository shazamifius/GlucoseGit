//! **LIEN-3 — la fenêtre des liens, à la main** (fiche 102) : l'ouvrir, la regarder, en partir.
//!
//! La fenêtre elle-même — les copies, leur provenance, la disposition de Bring & Go — est au noyau
//! ([`glucose_core::store::fenetre`]). Ici, ce que la main y fait.
//!
//! * **L'ouvrir** : « Montrer ses liens » — `B` (comme *Bring*, le Bring & Go de Moscovich et al.,
//!   CHI 2009), le menu d'un nœud choisi qui a des liens, la palette. Sur une flèche choisie, elle
//!   s'ouvre sur son bout le plus proche du centre de l'écran : celui qu'on regarde.
//! * **La regarder** : zoomer, déplacer la vue — à la molette, au doigt, et en glissant n'importe
//!   où, puisqu'on n'y déplace rien.
//! * **En partir** : un clic sur un nœud — un appui relâché sans bouger, comme un bouton — ferme la
//!   fenêtre et vole vers sa vraie place (le « Go »), `Alt+Z` ramène ; le clic du milieu la refait
//!   autour de lui (le Bring & Go qui s'enchaîne : comme le navigateur ouvre un lien sans quitter
//!   la page ; `Maj`+clic le faisait, `Maj` ne fait plus que choisir, 🐞 121) ; au doigt et au clic droit, le menu offre les deux ;
//!   `Échap` la ferme.
//! * **Elle est passagère** : tout autre geste — une commande, un clic dans l'interface — la ferme
//!   d'abord. Rien de ce qui change le document ne s'exécute pendant qu'on la regarde.

use crate::app::GlucoseApp;
use crate::commandes::Commande;
use glucose_core::store::Store;

/// **Un appui dans la fenêtre, pas encore relâché** : où il est tombé, ce qu'il visait, et s'il
/// vient du bouton du milieu.
#[derive(Debug, Clone, PartialEq)]
pub struct Appui {
    pub ou: (f64, f64),
    pub vise: Option<String>,
    pub milieu: bool,
}

/// **Les nœuds dont « Montrer ses liens » partirait** (APPLIQUE-1) : le seul choisi ; une flèche
/// seule choisie, ses bouts qui ont une place. Lus du document seul : la loi qui dit si la commande
/// s'applique et le geste qui l'exécute posent la même question.
pub(crate) fn candidats_a_montrer(store: &Store) -> Vec<String> {
    let mut choisis = store
        .selected_annotation_ids
        .iter()
        .chain(&store.selected_image_ids);
    let (Some(seul), None) = (choisis.next(), choisis.next()) else {
        return Vec::new();
    };
    let Some(board) = store.active_board() else {
        return Vec::new();
    };
    let Some(glucose_core::types::Annotation::Arrow {
        source_id,
        target_id,
        ..
    }) = store.project.annotation(&board.id, seul)
    else {
        return vec![seul.clone()];
    };
    [source_id, target_id]
        .into_iter()
        .flatten()
        .filter(|id| glucose_core::arrow::emprise(board, id).is_some())
        .cloned()
        .collect()
}

/// **Le nœud du document que désigne la copie choisie seule dans la fenêtre des liens**
/// (APPLIQUE-1) : là où « Aller à ce nœud » volerait.
pub(crate) fn noeud_montre_choisi(store: &Store) -> Option<String> {
    let mut choisis = store
        .selected_annotation_ids
        .iter()
        .chain(&store.selected_image_ids);
    let (Some(choisi), None) = (choisis.next(), choisis.next()) else {
        return None;
    };
    store
        .fenetre_des_liens()?
        .original(choisi)
        .map(str::to_string)
}

impl Commande {
    /// **Cette commande regarde-t-elle la fenêtre des liens**, ou la ferme-t-elle d'abord ?
    pub(crate) fn regarde_la_fenetre(self) -> bool {
        matches!(
            self,
            Commande::Echap
                | Commande::MontrerLesLiens
                | Commande::AllerAuNoeud
                | Commande::Naviguer
                | Commande::Palette
        )
    }
}

impl GlucoseApp {
    /// **« Montrer ses liens »** : la fenêtre du nœud choisi — ou, fenêtre ouverte, refaite autour
    /// de celui qu'on y a choisi. Rend faux si rien de choisi n'a de lien.
    pub(crate) fn montrer_les_liens(&mut self) -> bool {
        // Une flèche qu'on trace, ou dont on tient un bout ou un coude, est tenue dans le tableau
        // actif : la fenêtre le changerait sous la main, et la pointe se poserait sur une copie
        // (graines 7180 et 19618).
        if self.draw_session.is_some() || self.bend_session.is_some() {
            return false;
        }
        let Some(id) = self.noeud_a_montrer() else {
            return false;
        };
        if !self.store.montrer_les_liens(&id) {
            return false;
        }
        self.sonder();
        true
    }

    /// Le nœud dont on montrerait les liens : parmi ceux qui en ont ([`candidats_a_montrer`]), le
    /// plus proche du centre de l'écran — sur une flèche, le bout qu'on regarde.
    fn noeud_a_montrer(&self) -> Option<String> {
        let board = self.store.active_board()?;
        let (l, h) = self.taille_de_la_fenetre();
        let vp = self.store.viewport();
        let ici = crate::canvas::screen_to_world(f64::from(l) / 2.0, f64::from(h) / 2.0, &vp);
        let pres = |id: &String| {
            glucose_core::arrow::emprise(board, id).map_or(0.0, |b| {
                (b.left + b.width / 2.0 - ici.0).hypot(b.top + b.height / 2.0 - ici.1)
            })
        };
        candidats_a_montrer(&self.store)
            .into_iter()
            .filter(|id| self.store.peut_montrer_les_liens(id))
            .min_by(|a, b| pres(a).total_cmp(&pres(b)))
    }

    /// **« Aller à ce nœud »** : la copie choisie dans la fenêtre, à sa vraie place.
    pub(crate) fn aller_au_noeud_montre(&mut self) -> bool {
        let choisi = self
            .store
            .selected_annotation_ids
            .iter()
            .chain(&self.store.selected_image_ids)
            .next()
            .cloned();
        choisi.is_some_and(|id| self.aller_depuis_la_fenetre(&id))
    }

    /// Ferme la fenêtre et vole vers le nœud du document que désigne cette identité de la fenêtre.
    fn aller_depuis_la_fenetre(&mut self, id: &str) -> bool {
        let Some(original) = self
            .store
            .fenetre_des_liens()
            .and_then(|f| f.original(id))
            .map(str::to_string)
        else {
            return false;
        };
        self.store.fermer_la_fenetre_des_liens();
        self.voler_vers_le_noeud(&original);
        self.sonder();
        true
    }

    /// **Ferme la fenêtre, s'il y en a une** : `Échap`, et tout geste qui n'est pas de la regarder.
    pub(crate) fn fermer_la_fenetre_des_liens(&mut self) -> bool {
        self.ui.appui_dans_la_fenetre = None;
        if !self.store.fermer_la_fenetre_des_liens() {
            return false;
        }
        self.sonder();
        true
    }

    /// **Un appui sur le canevas, fenêtre ouverte** : il retient ce qu'il vise, et la main déplace
    /// la vue jusqu'au relâchement. Rend faux sans fenêtre.
    pub(crate) fn appuyer_dans_la_fenetre(&mut self, (wx, wy): (f64, f64), milieu: bool) -> bool {
        if self.store.fenetre_des_liens().is_none() {
            return false;
        }
        // L'index des nœuds doit être celui de la fenêtre avant qu'on le questionne.
        self.renderer.sync_spatial_index(&self.store);
        let vise = self.pick_candidate_at(wx, wy).map(|c| c.id);
        self.ui.appui_dans_la_fenetre = Some(Appui {
            ou: self.mouse_pos,
            vise,
            milieu,
        });
        self.is_panning = true;
        true
    }

    /// **Le relâchement d'un appui dans la fenêtre** : sans avoir bougé, sur un nœud, il y mène —
    /// ou, du bouton du milieu, refait la fenêtre autour de lui. Rend vrai s'il a été pris.
    pub(crate) fn relacher_dans_la_fenetre(&mut self, milieu: bool) -> bool {
        let Some(appui) = self.ui.appui_dans_la_fenetre.take() else {
            return false;
        };
        if appui.milieu != milieu {
            return false;
        }
        let bouge = (appui.ou.0 - self.mouse_pos.0).hypot(appui.ou.1 - self.mouse_pos.1);
        let Some(vise) = appui.vise.filter(|_| bouge <= self.tremblement()) else {
            return false;
        };
        if milieu {
            self.store.montrer_les_liens(&vise);
            self.sonder();
            return true;
        }
        self.aller_depuis_la_fenetre(&vise)
    }

    /// **Le clic droit et l'appui long, fenêtre ouverte, choisissent ce qu'ils visent** — une copie
    /// (sans danger : le document ne la connaît pas) —, pour que le menu offre d'y aller ou d'en
    /// montrer les liens.
    pub(crate) fn choisir_dans_la_fenetre(&mut self) {
        if self.store.fenetre_des_liens().is_none() {
            return;
        }
        self.ui.appui_dans_la_fenetre = None;
        let vp = self.store.viewport();
        let (wx, wy) = crate::canvas::screen_to_world(self.mouse_pos.0, self.mouse_pos.1, &vp);
        self.store.clear_selection();
        self.renderer.sync_spatial_index(&self.store);
        if let Some(c) = self.pick_candidate_at(wx, wy) {
            self.select_node(&c);
        }
    }
}

#[cfg(test)]
#[path = "fenetre/tests.rs"]
mod tests;
