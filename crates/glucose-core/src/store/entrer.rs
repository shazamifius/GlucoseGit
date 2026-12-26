//! **Une flèche fait entrer le nœud posé sur le bord** (🐞 359). Un texte à cheval sur une membrane, son centre dehors, reste
//! dehors : c'est la loi du dépôt. Relié à la main à un nœud du dedans, il dit de quoi il fait partie : il entre.
//!
//! La membrane est celle du même étage que lui, autour de l'autre bout, à n'importe quelle profondeur : un nœud déjà rangé
//! dans une autre n'en change pas. L'étirée grandit et pousse, la minimisée garde son cadre ([`super::arriver`]).

use super::Store;
use crate::geometry::Rect;
use crate::membrane_space::{
    items_of_board, resolve_items, translations_au_depot, trop_petite, MembershipChange,
    ResolveOptions, SpaceItem,
};
use crate::types::Annotation;

impl Store {
    /// **Le nœud que cette flèche fait entrer, et sa membrane** ; rien si aucun bout ne touche le bord d'une membrane qui
    /// contient l'autre.
    fn au_bord_de_la_fleche(&self, board_id: &str, fleche: &str) -> Option<MembershipChange> {
        let Annotation::Arrow {
            source_id: Some(source),
            target_id: Some(cible),
            ..
        } = self.project.annotation(board_id, fleche)?
        else {
            return None;
        };
        let items = items_of_board(self.board(board_id)?);
        let vus = resolve_items(&items, ResolveOptions::default());
        let de = |id: &str| items.iter().find(|i| i.id == id);
        let verrouille = |id: &str| self.image(board_id, id).is_some_and(|i| i.locked);
        // La membrane autour du bout du dedans, au même étage que celui du dehors.
        let autour = |dedans: &str, etage: Option<&str>| {
            let mut ici: Option<&SpaceItem> = de(dedans);
            for _ in 0..items.len() {
                let mere = ici?.membrane_id.as_deref()?;
                ici = de(mere);
                if ici?.membrane_id.as_deref() == etage {
                    return ici;
                }
            }
            None
        };
        let entre = |dehors: &str, dedans: &str| {
            let lui = de(dehors).filter(|_| !verrouille(dehors))?;
            let m = autour(dedans, lui.membrane_id.as_deref()).filter(|m| m.id != dehors)?;
            let vu =
                |i: &SpaceItem| (vus.get(&i.id)).map(|r| Rect::new(r.x, r.y, r.width, r.height));
            let (la, cadre) = (vu(lui)?, vu(m)?);
            let aire = lui.mode.map(|_| la.width * la.height);
            let touche = la.overlaps(cadre) && !trop_petite(cadre.width * cadre.height, aire);
            touche.then(|| MembershipChange {
                id: dehors.to_string(),
                membrane_id: Some(m.id.clone()),
            })
        };
        entre(source, cible).or_else(|| entre(cible, source))
    }

    /// **La flèche qu'on vient de tirer à la main fait entrer** le nœud qui touche le bord, dans le geste ouvert : le même
    /// `Ctrl+Z` que la flèche. Il va à la place libre la plus proche dedans. Rend qui est entré.
    pub fn entrer_par_la_fleche(&mut self, board_id: &str, fleche: &str) -> Option<String> {
        let entre = self.au_bord_de_la_fleche(board_id, fleche)?;
        let (id, membrane) = (entre.id.clone(), entre.membrane_id.clone()?);
        let items = items_of_board(self.board(board_id)?);
        let vus = resolve_items(&items, ResolveOptions::default());
        let entre = [entre];
        let places = translations_au_depot(&items, &vus, &entre);
        self.poser_les_appartenances_et_places(board_id, &entre, &places);
        let la = self.boite_d_un_noeud(board_id, &id).ok()?;
        if let Ok(place) = self.place_dedans(board_id, &membrane, la, &[&id]) {
            let pas = (place.left - la.left, place.top - la.top);
            self.translater_ensemble(board_id, std::slice::from_ref(&id), pas);
        }
        self.etirer_autour(board_id, std::slice::from_ref(&id), &mut Vec::new());
        Some(id)
    }
}

#[cfg(test)]
#[path = "entrer_tests.rs"]
mod tests;
