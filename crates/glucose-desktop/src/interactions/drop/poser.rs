//! **Un lot trouve sa place** : ce qu'un dépôt, un collage ou un partage apporte se range en un bloc, au point du geste, sans
//! rien recouvrir ([`glucose_core::store::Store::installer`]).

use super::Lot;
use crate::app::GlucoseApp;
use glucose_core::store::arriver::Jusque;
use glucose_core::types::Id;

/// Ce qui sépare deux nœuds d'un lot à leur naissance, avant qu'ils prennent leur place : l'ordre du lot se lit dans celui
/// des places, et c'est lui que gardent un ensemble rangé et les cases d'un storyboard.
const CASCADE: f64 = 28.0;

impl GlucoseApp {
    /// **Pose un lot dans le geste déjà ouvert**, à `(ox, oy)` ou à la place libre la plus proche, et rend combien
    /// de nœuds sont posés. C'est à l'appelant d'ouvrir et de fermer le geste : le remplacement
    /// d'un lien par son image y retire aussi le lien (DEPOT-WEB-6). **Ce qui tient en mémoire d'abord, les fichiers
    /// ensuite** : c'est l'ordre des photos d'un partage ([`crate::plateforme::partage::Partage`]).
    pub(crate) fn poser_le_lot(&mut self, board: &str, lot: Lot, (ox, oy): (f64, f64)) -> usize {
        let mut placed = 0usize;
        let deja = self.depot.posees.len();
        let mut arrives: Vec<Id> = Vec::new();
        let apercu = lot.apercu.is_some();
        let ou = |placed: usize| {
            let offset = placed as f64 * CASCADE;
            (ox + offset, oy + offset)
        };
        for (rang, recu) in lot.recus.into_iter().enumerate() {
            placed += usize::from(self.en_notant(board, &mut arrives, |app| {
                app.place_recu(board, recu, (rang, apercu), ou(placed))
            }));
        }
        for path in &lot.fichiers {
            placed += usize::from(self.en_notant(board, &mut arrives, |app| {
                app.place_dropped(board, path, ou(placed))
            }));
        }
        for lien in &lot.liens {
            self.en_notant(board, &mut arrives, |app| {
                app.place_link(board, lien, ou(placed))
            });
            placed += 1;
        }
        // Sous ce qui l'accompagne : par-dessus, on ne lirait ni l'un ni l'autre.
        let texte = lot
            .texte
            .map(|texte| self.poser_une_carte(board, texte, (ox, oy)));
        placed += usize::from(texte.is_some());
        let Some(nom) = &lot.ensemble else {
            self.installer_ce_qui_arrive(board, &arrives, texte.as_ref(), (ox, oy));
            // Un seul garde le choix que sa pose a fait : la phrase qui l'accompagne, s'il y en a une.
            if arrives.len() > 1 {
                self.store.choisir_ce_qui_arrive(board, &arrives);
            }
            return placed;
        };
        self.installer_ce_qui_arrive(board, &[], texte.as_ref(), (ox, oy));
        let (posees, proportion) = (&self.depot.posees[deja..], self.proportion_de_l_ecran());
        if let Some(m) = self.store.rassembler(board, posees, nom, proportion) {
            self.montrer_l_ensemble(board, m);
        }
        placed
    }

    /// Pose, et retient ce qui est né.
    fn en_notant<R>(
        &mut self,
        board: &str,
        arrives: &mut Vec<Id>,
        poser: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let avant: Jusque = self.store.jusque_la(board);
        let fait = poser(self);
        arrives.extend(self.store.arrives_depuis(board, avant));
        fait
    }

    /// **Pose ceci, puis lui trouve sa place** : un collage, qui n'est pas un lot.
    pub(crate) fn poser_au_large<R>(
        &mut self,
        board: &str,
        ou: (f64, f64),
        poser: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let mut arrives = Vec::new();
        let fait = self.en_notant(board, &mut arrives, poser);
        self.installer_ce_qui_arrive(board, &arrives, None, ou);
        fait
    }

    /// Le même, d'un seul geste : ce qu'il a poussé revient avec lui.
    pub(crate) fn poser_au_large_d_un_geste<R>(
        &mut self,
        board: &str,
        ou: (f64, f64),
        poser: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.store.begin_live_edit();
        let fait = self.poser_au_large(board, ou, poser);
        self.store.end_live_edit();
        fait
    }

    /// **Donne sa place à ce qui vient d'arriver**, dans le geste ouvert : ce qu'il pousse glisse, et la vue va le montrer
    /// s'il a dû se poser hors de l'écran. `dessous` va sous les autres.
    ///
    /// Une photo lâchée dans une case de storyboard n'en a pas besoin : la case la prend.
    pub(crate) fn installer_ce_qui_arrive(
        &mut self,
        board: &str,
        ids: &[Id],
        dessous: Option<&Id>,
        point: (f64, f64),
    ) {
        let en_case = |id: &Id| {
            let centre = self.store.image(board, id).map(|i| i.rect().center());
            centre.is_some_and(|c| self.store.case_sous(board, (c.x, c.y)).is_some())
        };
        let ids: Vec<Id> = (ids.iter()).filter(|id| !en_case(id)).cloned().collect();
        if ids.is_empty() && dessous.is_none() {
            return;
        }
        let ou = (point, self.proportion_de_l_ecran());
        let ailleurs = self.en_glissant(board, |app| app.store.installer(board, &ids, dessous, ou));
        if ailleurs && board == self.store.active_board_id() {
            let tous: Vec<Id> = ids.iter().chain(dessous).cloned().collect();
            self.montrer_s_il_le_faut(&tous);
        }
    }
}

#[cfg(test)]
#[path = "poser_tests.rs"]
mod tests;
