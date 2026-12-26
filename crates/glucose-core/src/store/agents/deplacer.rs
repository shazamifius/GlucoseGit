//! **DEPLACER-1 — une IA déplace un nœud comme la main le déplace.**
//!
//! Sous la main, une membrane emporte ce qu'elle porte (MEMB-1). Un Glucose se lit et se manie par
//! un humain et par une IA de la même façon : le geste de l'agent passe donc par la translation
//! même du glisser, et rien d'autre. Une première version ne bougeait que le nœud nommé : une IA qui
//! rangeait des membranes laissait leur contenu derrière elles.

use super::place::{Maison, Place};
use super::rester::{Avant, Deja};
use super::Refus;
use crate::geometry::Rect;
use crate::membrane_space::MembershipChange;
use crate::store::Store;
use crate::types::Annotation;
use std::collections::HashSet;

impl Store {
    /// **Déplace un nœud comme la main le déplace** (DEPLACER-1) : le coin haut gauche
    /// de sa boîte va en `(x, y)` — ou à la place libre la plus proche (PLACE-1) —, une membrane emporte ce qu'elle porte, les flèches accrochées
    /// suivent, et il appartient ensuite à la membrane où il tombe (MEMB-1). Un dossier se
    /// déplace aussi ; une photo verrouillée, non.
    ///
    /// Le nœud devient la sélection le temps du geste — `geste_d_agent` rend ensuite celle de
    /// l'utilisateur (AGENT-2) —, et c'est la translation même du glisser qui bouge
    /// (`move_selected`) : une seule loi pour les deux mains.
    pub fn deplacer_pour_un_agent(
        &mut self,
        board_id: &str,
        id: &str,
        (x, y): (f64, f64),
    ) -> Result<Place, Refus> {
        if self.image(board_id, id).is_some_and(|i| i.locked) {
            return Err(Refus::Verrouillee(id.to_string()));
        }
        self.boite_a_deplacer(board_id, id)?;
        // Tenue par ses deux nœuds, une flèche n'a ni place ni maison à elle : elle se voit pourtant dans leur minimisée, et
        // l'en croire sortie ne finissait pas.
        if (self.project.annotation(board_id, id)).is_some_and(fleche_tenue) {
            return Err(Refus::FlecheTenue(id.to_string()));
        }
        // Ce qu'il recouvrait déjà ne le chasse pas, ni de chez lui ni pour un pas (DEPLACER-4 et 5, `rester.rs`).
        let tableau = self.avant_l_appel(board_id)?;
        if self.image(board_id, id).is_some() {
            self.select_image(id.to_string(), false);
        } else if self.boite_d_un_dossier(board_id, id).is_some() {
            self.select_folder(id.to_string(), false);
        } else {
            self.select_annotation(id.to_string(), false);
        }
        let mut avant = self.minimisee_autour(board_id, id)?;
        let mut place = self.tomber_a(board_id, (id, &tableau), (x, y))?;
        // **Sorti d'une minimisée, il va où l'IA l'a dit, et non où sa boîte réduite le montrait** (🐞 358) : la place se
        // lisait au dedans, à une autre échelle. Elle se relit donc chez qui portait la membrane, et ainsi de suite.
        while let Some(m) = avant.take_if(|m| !self.habite_sous(board_id, id, m)) {
            let dehors = MembershipChange {
                id: id.to_string(),
                membrane_id: self.maison_de(board_id, &m),
            };
            self.poser_les_appartenances(board_id, &[dehors]);
            avant = self.minimisee_autour(board_id, id)?;
            place = self.tomber_a(board_id, (id, &tableau), (x, y))?;
        }
        // Tombé dans une minimisée, il garde la place où on le voit, et la sienne se dit dans un autre
        // cadre (🐞 231). Libre dans l'un ne dit rien de l'autre : il y cherche sa place à son tour, parmi ceux qui y vivent.
        // **La chute a dit sa maison, il n'en change plus** (🐞 343) : libre d'en ressortir, il y retombait, sans fin.
        if self.minimisee_autour(board_id, id)? != avant {
            let la = self.boite_a_deplacer(board_id, id)?;
            let chez = self.maison_de(board_id, id);
            let maison = chez.as_deref().map_or(Maison::Aucune, Maison::Dite);
            place = self.glisser_a_sa_place(board_id, (id, None), (la.left, la.top), maison)?;
            if let Some(m) = &chez {
                let vue = self.boite_et_titre(board_id, id)?;
                self.agrandir_la_membrane_pour(board_id, m, vue)?;
            }
        }
        let la = self.boite_a_deplacer(board_id, id)?;
        Ok(Place {
            x: la.left,
            y: la.top,
            ..place
        })
    }

    /// Va en `(x, y)`, dit dans le cadre où il est, puis habite la membrane où il tombe. Le nœud est la sélection.
    fn tomber_a(
        &mut self,
        board_id: &str,
        (id, tableau): (&str, &Avant),
        xy: (f64, f64),
    ) -> Result<Place, Refus> {
        let depuis = (id, Some(tableau));
        let place = self.glisser_a_sa_place(board_id, depuis, xy, Maison::OuIlTombe)?;
        self.rattacher_la_selection(board_id);
        Ok(place)
    }

    /// Ce nœud est-il encore dans cette membrane, ou dans une autre qu'elle porte ?
    fn habite_sous(&self, board_id: &str, id: &str, membrane: &str) -> bool {
        let (mut vues, mut ici) = (HashSet::new(), self.maison_de(board_id, id));
        while let Some(m) = ici.filter(|m| vues.insert(m.clone())) {
            if m == membrane {
                return true;
            }
            ici = self.maison_de(board_id, &m);
        }
        false
    }

    /// **Là où il demande, si c'est libre ; sinon la place libre la plus proche** (PLACE-1) : ni sur un voisin, ni à cheval
    /// sur une membrane. Ce qu'une membrane emporte ne gêne pas. Sur ce que l'œil en voit (🐞 94) : le titre d'une membrane
    /// compte, au-dessus de sa boîte. Le nœud est la sélection.
    fn glisser_a_sa_place(
        &mut self,
        board_id: &str,
        (id, tableau): (&str, Option<&Avant>),
        (x, y): (f64, f64),
        maison: Maison<'_>,
    ) -> Result<Place, Refus> {
        let boite = self.boite_a_deplacer(board_id, id)?;
        let vue = self.boite_et_titre(board_id, id)?;
        let titre = boite.top - vue.top;
        // Redite à l'arrondi près, c'est sa place.
        let (x, y) = match boite.est_en((x, y)) {
            true => (boite.left, boite.top),
            false => (x, y),
        };
        let voulue = Rect::new(x, y - titre, boite.width, boite.height + titre);
        let monde = self.minimisee_autour(board_id, id)?;
        let deja = tableau.map_or_else(Deja::default, |t| t.deja(id, vue, monde.as_deref()));
        let place = self.place_libre_depuis(board_id, voulue, maison, (&[id], &deja))?;
        self.move_selected(board_id, place.x - boite.left, place.y + titre - boite.top);
        Ok(place)
    }

    /// La boîte de ce nœud, et le titre au-dessus d'elle si c'est une membrane.
    fn boite_et_titre(&self, board_id: &str, id: &str) -> Result<Rect, Refus> {
        let boite = self.boite_a_deplacer(board_id, id)?;
        let encre = (self.project.annotation(board_id, id))
            .filter(|a| matches!(a, Annotation::Membrane { .. }))
            .map(Annotation::encre);
        let titre = encre.map_or(0.0, |e| boite.top - e.top);
        Ok(Rect::new(
            boite.left,
            boite.top - titre,
            boite.width,
            boite.height + titre,
        ))
    }

    /// La boîte d'une photo, d'un dossier ou d'un autre nœud.
    pub(in crate::store) fn boite_a_deplacer(
        &self,
        board_id: &str,
        id: &str,
    ) -> Result<Rect, Refus> {
        (self.image(board_id, id).map(|i| i.rect()))
            .or_else(|| self.boite_d_un_dossier(board_id, id))
            .map_or_else(|| self.boite_d_un_noeud(board_id, id), Ok)
    }

    /// La membrane où ce nœud habite.
    pub(in crate::store) fn maison_de(&self, board_id: &str, id: &str) -> Option<String> {
        match self.image(board_id, id) {
            Some(i) => i.membrane_id.clone(),
            None => (self.project.annotation(board_id, id)?.membrane_id()).map(str::to_string),
        }
    }

    /// La minimisée dont le dedans porte ce nœud ; aucune, il est dans le monde.
    pub(in crate::store) fn minimisee_autour(
        &self,
        board_id: &str,
        id: &str,
    ) -> Result<Option<String>, Refus> {
        let cadres = self.cadres(board_id)?;
        Ok(cadres.membrane(cadres.du_noeud(id)).map(str::to_string))
    }

    /// La boîte d'un dossier de ce tableau, s'il en est un.
    fn boite_d_un_dossier(&self, board_id: &str, id: &str) -> Option<Rect> {
        let b = self.project.boards.iter().find(|b| b.id == board_id)?;
        b.folders.iter().find(|f| f.id == id).map(|f| f.rect())
    }
}

fn fleche_tenue(a: &Annotation) -> bool {
    matches!(
        a,
        Annotation::Arrow {
            source_id: Some(_),
            target_id: Some(_),
            ..
        }
    )
}

#[cfg(test)]
#[path = "deplacer_tests.rs"]
mod tests;
