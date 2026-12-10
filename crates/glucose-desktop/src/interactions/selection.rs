//! Gestion de la sélection d'éléments et de la boîte élastique (Marquee).

use crate::app::GlucoseApp;
use crate::canvas::screen_to_world;
use glucose_core::geometry::Rect;
use glucose_core::hit_priority::{collect_candidates_indexed, PickCandidate, PickInput};

/// Déplacement, en pixels **logiques**, au-delà duquel un clic maintenu sur le vide devient
/// une sélection élastique (fiche 07 § 7.3) : en deçà, c'est un clic, qui ne sélectionne rien.
pub const RUBBERBAND_MIN_PX: f64 = 4.0;

impl GlucoseApp {
    /// Démarre le tracé d'un rectangle de sélection élastique.
    pub fn start_selection_box(&mut self, sx: f64, sy: f64) {
        self.selection_box = Some((sx, sy, sx, sy));
    }

    /// Met à jour la position courante du rectangle élastique.
    pub fn update_selection_box(&mut self, sx: f64, sy: f64) {
        if let Some((x1, y1, _, _)) = self.selection_box {
            self.selection_box = Some((x1, y1, sx, sy));
        }
    }

    /// Applique la sélection élastique : tout élément dont la boîte croise le rectangle est
    /// sélectionné — et pour une flèche, la boîte est l'enveloppe de son tracé. **Les dossiers
    /// aussi** (DOSSIER-2, fiche 130) : sa note du 22/11, *« lorsqu'on maintient l'outil
    /// sélectionner, certains nœuds ne sont pas compris dedans, comme les dossiers »*.
    pub fn finish_selection_box(&mut self) {
        let membrane = self.membrane_au_clic.take();
        let Some((x1, y1, x2, y2)) = self.selection_box.take() else {
            return;
        };
        // En deçà du seuil sur les deux axes, c'est un clic, pas un geste : dans le vide d'une
        // membrane, il la choisit (MEMB-SEL-1).
        let seuil = RUBBERBAND_MIN_PX * self.densite();
        if (x2 - x1).abs() <= seuil && (y2 - y1).abs() <= seuil {
            if let Some(top) = membrane {
                self.select_node(&top);
            }
            return;
        }
        let vp = self.store.viewport();
        let (left, top) = screen_to_world(x1.min(x2), y1.min(y2), &vp);
        let (right, bottom) = screen_to_world(x1.max(x2), y1.max(y2), &vp);
        let lasso = Rect::new(left, top, right - left, bottom - top);

        let Some(board) = self.store.active_board() else {
            return;
        };
        let focus = &self.renderer.focus;
        let reduites = self.renderer.reduites.carte();
        let pris = board.pris_par(lasso, |id| focus.laisse_voir(id), reduites);

        if !self.modifiers.shift_key() {
            self.store.clear_selection();
        }
        for id in pris.images {
            self.store.select_image(id, true);
        }
        for id in pris.annotations {
            self.store.select_annotation(id, true);
        }
        for id in pris.dossiers {
            self.store.select_folder(id, true);
        }
    }

    /// **MEMB-SEL-1 — dans le vide d'une membrane qu'on n'a pas choisie, le glisser trace le
    /// rectangle de sélection** (sa note du 24/11, `text-g420-2316` : *« au sein d'une membrane,
    /// si on veut faire un maintien du clic pour effectuer une sélection, c'est impossible car ça
    /// sélectionne la membrane »*). Un clic sans bouger la choisit, au relâchement ; choisie, elle
    /// se glisse par son vide ; son titre et son bord la prennent toujours d'un geste. Aucune durée
    /// à attendre : c'est la sélection qui départage, comme les sections de Figma (choisie, elle se
    /// déplace ; sinon, le rectangle). `Maj` (l'ajouter) et `Alt` (la pile) gardent leur sens ; le
    /// doigt, lui, déplace le canevas dans le vide et garde son geste.
    pub(crate) fn appuyer_dans_une_membrane(&mut self, top: &PickCandidate) -> bool {
        if top.kind != glucose_core::hit_priority::PickKind::MembraneBody
            || self.au_doigt()
            || self.modifiers.shift_key()
            || self.modifiers.alt_key()
            || self.est_deja_selectionne(top)
        {
            return false;
        }
        self.commit_editing();
        self.store.clear_selection();
        self.membrane_au_clic = Some(top.clone());
        self.start_selection_box(self.mouse_pos.0, self.mouse_pos.1);
        true
    }

    /// **Ce que l'arbitre de clic lit** de ce tableau et de la sélection, en ce point du monde.
    fn entree_du_clic<'a>(
        &'a self,
        board: &'a glucose_core::types::Board,
        (wx, wy): (f64, f64),
        noeuds: Option<&'a dyn glucose_core::arrow::Noeuds>,
    ) -> PickInput<'a> {
        PickInput {
            wx,
            wy,
            scale: board.viewport.scale / self.densite(),
            images: &board.images,
            annotations: &board.annotations,
            folders: &board.folders,
            selected_image_ids: &self.store.selected_image_ids,
            selected_annotation_ids: &self.store.selected_annotation_ids,
            selected_folder_ids: &self.store.selected_folder_ids,
            noeuds,
        }
    }

    /// **Le cadre du groupe** quand la sélection compte deux nœuds ou plus — la même boîte que
    /// l'arbitre de clic lit pour ses poignées (fiche 53 § 10).
    ///
    /// **Rien quand un nœud réduit en fait partie** : son cadre se dessine à la boîte que l'œil
    /// voit ([`crate::renderer::reduites::emprise_du_groupe_dessinee`]), mais ses poignées vivent à
    /// la place vraie — un coin qu'aucune souris n'atteindrait. Le clic et le dessin lisent donc
    /// la même réponse (loi L4).
    pub(crate) fn emprise_du_groupe(&self) -> Option<glucose_core::smart_align::AlignRect> {
        let (cadre, s_attrape) = crate::renderer::reduites::emprise_du_groupe_dessinee(
            &self.store,
            self.renderer.reduites.carte(),
        )?;
        s_attrape.then_some(cadre)
    }

    /// Résout l'élément sous le clic à l'aide de hit_priority.
    pub fn pick_candidate_at(&self, wx: f64, wy: f64) -> Option<PickCandidate> {
        self.pick_candidates_at(wx, wy).into_iter().next()
    }

    /// **Toute** la pile sous `(wx, wy)`, dans l'ordre de l'arbitre.
    ///
    /// [`Self::pick_candidate_at`] n'en garde que le sommet, ce qui suffit à la plupart des
    /// gestes ; le cycle de profondeur, lui, a besoin de ce qu'il y a dessous (PICK-1).
    pub fn pick_candidates_at(&self, wx: f64, wy: f64) -> Vec<PickCandidate> {
        let Some(board) = self.store.active_board() else {
            return Vec::new();
        };
        // Une flèche ancrée à un passage se vise là où le dessin la pose (FLECHE-4).
        let noeuds = crate::renderer::arrow::NoeudsDuRendu {
            vues: &[],
            board,
            index: Some(&self.renderer.spatial_hash),
            typographie: &self.renderer.typography,
            math: &self.renderer.math,
            contournement: Some(self.renderer.contournement()),
        };
        let input = self.entree_du_clic(board, (wx, wy), Some(&noeuds));
        let mut candidats = collect_candidates_indexed(&input, &self.renderer.spatial_hash);
        // Ce qu'une minimisée porte ne s'attrape pas à sa place vraie, mais là où elle le dessine.
        let reduites = &self.renderer.reduites;
        candidats.retain(|c| reduites.de(&c.id).is_none());
        let mut dedans = Vec::new();
        for (i, r) in reduites
            .carte()
            .map_or(&[][..], |c| &c.reductions)
            .iter()
            .enumerate()
        {
            let noeuds = crate::renderer::arrow::NoeudsDuRendu {
                contournement: noeuds.contournement.map(|c| c.dans_le_cadre(i as u32)),
                ..noeuds
            };
            let mut input = self.entree_du_clic(board, r.depuis_le_monde((wx, wy)), Some(&noeuds));
            input.scale *= r.echelle;
            let mut ici = collect_candidates_indexed(&input, &self.renderer.spatial_hash);
            ici.retain(|c| {
                reduites
                    .carte()
                    .is_some_and(|k| k.par_id.get(&c.id) == Some(&(i as u32)))
            });
            // La plus profonde d'abord : elle est dessinée par-dessus celles qui la portent.
            dedans.splice(0..0, ici);
        }
        dedans.extend(candidats);
        // **Dans la bande de son bord, une minimisée passe avant son propre contenu** (L4, règle du
        // chef du 09/12), où que soit ce contenu : ce qui est dessiné au bord est ce qu'on attrape.
        for (i, r) in reduites
            .carte()
            .map_or(&[][..], |c| &c.reductions)
            .iter()
            .enumerate()
        {
            let son_bord = dedans.iter().position(|c| {
                c.id == r.membrane && c.kind == glucose_core::hit_priority::PickKind::MembraneEdge
            });
            let son_contenu = dedans.iter().position(|c| {
                reduites
                    .carte()
                    .is_some_and(|k| k.par_id.get(&c.id) == Some(&(i as u32)))
            });
            if let (Some(bord), Some(contenu)) = (son_bord, son_contenu) {
                if bord > contenu {
                    let bord = dedans.remove(bord);
                    dedans.insert(contenu, bord);
                }
            }
        }
        // Une poignée prime sur tout (PICK-1) : celle d'une minimisée aussi, même quand un nœud de
        // son contenu se dessine sur le même coin (vu à l'essai : le clic tombait sur le bord de ce
        // nœud, la minimisée ne s'étirait pas). Tri stable : l'ordre du reste ne change pas.
        dedans.sort_by_key(|c| c.kind != glucose_core::hit_priority::PickKind::Handle);
        // Les coins d'un groupe qui porte un nœud réduit : dessinés sans prise, donc sans clic.
        if self.emprise_du_groupe().is_none() {
            dedans.retain(|c| c.owner != glucose_core::hit_priority::PickOwner::Groupe);
        }
        // En focus, ce qu'on ne voit pas ne s'attrape pas (MEMB-2) ; la minimisée du focus non plus :
        // elle se montre à son cadre vu de l'intérieur, son bord et ses poignées vivent à sa boîte (L4).
        let du_focus = (reduites.carte()).and_then(|c| c.cadre_du_focus.as_ref().map(|f| &f.0));
        dedans.retain(|c| self.renderer.focus.laisse_voir(&c.id) && du_focus != Some(&c.id));
        dedans
    }
}

#[cfg(test)]
mod tests;
