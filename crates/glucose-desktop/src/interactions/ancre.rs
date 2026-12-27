//! **La vue suit ce qu'on regardait** (fiche 602) : un rangement remue tout un tableau d'un seul appui, et ce qu'on avait sous
//! les yeux partait ailleurs. Un nœud reste au même endroit de l'écran, le reste glisse autour de lui.
//!
//! **Une main qui déplace la vue au même moment la déplace** : à chaque image, la vue prend seulement ce dont l'ancre a bougé.

use crate::app::GlucoseApp;
use glucose_core::geometry::Rect;
use glucose_core::membrane_reduite::carte_des_reductions;
use glucose_core::types::{Annotation, Viewport};

/// Un nœud que la vue tient en place.
#[derive(Debug, Clone, PartialEq)]
pub struct Ancre {
    id: String,
    /// Le coin où on le voit, dans le monde.
    vue: (f64, f64),
}

impl GlucoseApp {
    /// Joue `geste` sur ce tableau sans que ce qu'on regardait quitte sa place à l'écran : `voulu`, s'il se voit encore, sinon
    /// ce qui est sous les yeux. Rend ce nœud ; aucun si rien ne se voyait, ou si l'on regarde un autre tableau.
    pub(crate) fn sans_perdre_la_vue<R>(
        &mut self,
        (tableau, voulu): (&str, Option<&str>),
        geste: impl FnOnce(&mut Self) -> R,
    ) -> (R, Option<String>) {
        // Un vol en route : c'est ce qu'il montrera en arrivant qui compte.
        let vol = self.vol.cible();
        let vue = vol.unwrap_or_else(|| self.store.viewport());
        let ici = self.store.active_board_id() == tableau;
        let ancre = ici.then(|| self.choisir_l_ancre(vue, voulu)).flatten();
        let rendu = geste(self);
        let Some(ancre) = ancre else {
            return (rendu, None);
        };
        let id = ancre.id.clone();
        if vol.is_some() {
            if let Some((x, y)) = self.coin(&ancre.id) {
                let pas = (ancre.vue.0 - x, ancre.vue.1 - y);
                self.vol.decaler((pas.0 * vue.scale, pas.1 * vue.scale));
            }
        } else {
            self.attentes.ancre = Some(ancre);
            // Ce qui se pose d'un coup se suit d'un coup.
            self.suivre_l_ancre(self.horloge_ms());
        }
        (rendu, Some(id))
    }

    /// **Avant que la caméra bouge**, à l'heure `ms` de l'image : la vue prend ce dont l'ancre a glissé. Elle la lâche une fois
    /// arrivée, et dès qu'un vol, une saisie ou un glisser commence.
    pub(crate) fn suivre_l_ancre(&mut self, ms: f64) {
        let Some(mut ancre) = self.attentes.ancre.take() else {
            return;
        };
        let tableau = self.store.active_board_id().to_string();
        if self.vol.en_cours() || self.store.in_live_edit() {
            return;
        }
        // Un autre tableau ne porte pas ce nœud.
        let Some(ici) = self.coin_vu(&ancre.id, ms) else {
            return;
        };
        let v = self.store.viewport();
        let pas = (ancre.vue.0 - ici.0, ancre.vue.1 - ici.1);
        if pas != (0.0, 0.0) {
            let suivie = Viewport {
                x: v.x + pas.0 * v.scale,
                y: v.y + pas.1 * v.scale,
                scale: v.scale,
            };
            self.store.set_viewport(&tableau, suivie);
            self.sonder();
        }
        ancre.vue = ici;
        if self.renderer.glissements.ids().any(|i| i == ancre.id) {
            self.attentes.ancre = Some(ancre);
        }
    }

    /// **Le nœud qu'on regarde** : sous le centre de l'écran, le plus grand qu'on voit en entier, sinon le plus petit ; à défaut
    /// le plus proche. Une membrane qui déborde de l'écran vient en dernier : son coin ne dit rien de ce qu'elle montre.
    fn choisir_l_ancre(&self, vue: Viewport, voulu: Option<&str>) -> Option<Ancre> {
        let b = self.store.active_board()?;
        let (ecran, bandeau) = self.ecran_du_vol();
        let (x0, y0) = vue.vers_le_monde((0.0, bandeau));
        let (x1, y1) = vue.vers_le_monde((ecran.width, ecran.height));
        let montre = Rect::new(x0, y0, x1 - x0, y1 - y0);
        let focus = self.store.focus.as_deref();
        // Entré dans une membrane, on ne voit que ce qu'elle porte.
        let portes = focus.map(|m| self.store.portes_par(&b.id, &[m.into()]));
        let cache = |id: &str| portes.as_ref().is_some_and(|p| !p.contains(id));
        // Un nœud d'une minimisée se voit ailleurs qu'à sa place : c'est elle qu'on tient.
        let reduits = carte_des_reductions(b, focus);
        let reduit = |id: &str| reduits.as_ref().is_some_and(|c| c.de(id).is_some());
        let ms = self.horloge_ms();
        let notes = (b.annotations.iter()).filter_map(|a| {
            let membrane = matches!(a, Annotation::Membrane { .. });
            Some((a.id(), a.rect()?, membrane))
        });
        let photos = b.images.iter().map(|i| (i.id.as_str(), i.bounds(), false));
        let dossiers = (b.folders.iter()).map(|d| (d.id.as_str(), d.rect(), false));
        (notes.chain(photos).chain(dossiers))
            .map(|(id, r, membrane)| {
                let (dx, dy) = self.renderer.glissements.decalage(id, ms);
                let r = Rect::new(r.left + dx, r.top + dy, r.width, r.height);
                (id, r, membrane)
            })
            .filter(|(id, r, _)| r.overlaps(montre) && !cache(id) && !reduit(id))
            .min_by(|a, b| {
                let autre = |id: &str| voulu != Some(id);
                let (x, y) = (rang(montre, a.1, a.2), rang(montre, b.1, b.2));
                (autre(a.0).cmp(&autre(b.0)))
                    .then(x.0.cmp(&y.0))
                    .then(x.1.total_cmp(&y.1))
            })
            .map(|(id, _, _)| id.to_string())
            .and_then(|id| {
                Some(Ancre {
                    vue: self.coin_vu(&id, ms)?,
                    id,
                })
            })
    }

    /// Le coin où l'on voit ce nœud à `ms`, s'il glisse encore.
    fn coin_vu(&self, id: &str, ms: f64) -> Option<(f64, f64)> {
        let (x, y) = self.coin(id)?;
        let (dx, dy) = self.renderer.glissements.decalage(id, ms);
        Some((x + dx, y + dy))
    }

    /// Le coin de ce nœud, à sa place vraie.
    fn coin(&self, id: &str) -> Option<(f64, f64)> {
        let b = self.store.active_board()?;
        let note = (b.annotations.iter()).find(|a| a.id() == id);
        let r = (note.and_then(Annotation::rect))
            .or_else(|| (b.images.iter().find(|i| i.id == id)).map(|i| i.bounds()))
            .or_else(|| (b.folders.iter().find(|d| d.id == id)).map(|d| d.rect()))?;
        Some((r.left, r.top))
    }
}

/// Le plus petit rang l'emporte : la sorte de regard, puis la taille ou la distance au centre.
fn rang(montre: Rect, r: Rect, membrane: bool) -> (u8, f64) {
    let centre = montre.center();
    let (sous, entier) = (r.contains_point(centre), montre.contains_rect(r));
    let aire = r.width * r.height;
    if sous && entier {
        (0, -aire)
    } else if sous && !membrane {
        (1, aire)
    } else if !membrane || entier {
        let loin = |c: f64, a: f64, b: f64| (a - c).max(c - b).max(0.0);
        let dx = loin(centre.x, r.left, r.right());
        (2, dx.hypot(loin(centre.y, r.top, r.bottom())))
    } else {
        (3, aire)
    }
}

#[cfg(test)]
#[path = "ancre_tests.rs"]
mod tests;
