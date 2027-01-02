//! Gestion de la sélection d'éléments et de la boîte élastique (Marquee).

use crate::app::GlucoseApp;
use glucose_core::geometry::Rect;
use glucose_core::hit_priority::{
    collect_candidates_du_cadre, PickCandidate, PickInput, PickKind, PickOwner,
};
use glucose_core::types::{Annotation, Board};

/// Déplacement, en pixels **logiques**, au-delà duquel un clic maintenu sur le vide devient
/// une sélection élastique (fiche 07 § 7.3) : en deçà, c'est un clic, qui ne sélectionne rien.
pub const RUBBERBAND_MIN_PX: f64 = 4.0;

/// **Ce qu'un rectangle fait de ce qu'il prend** — et un clic court, du nœud qu'il vise (🐞 121,
/// la règle, `racc-121`) : la touche tenue **à l'appui** le dit, comme Blender
/// (`Maj` ajoute, `Ctrl` retire) ; sans touche, il remplace la sélection.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Sens {
    #[default]
    Remplacer,
    Ajouter,
    Retirer,
    /// L'outil « Plusieurs » (🐞 594) : un nœud s'ajoute, ou se retire s'il y était ; un rectangle ajoute.
    Basculer,
}

/// **Le rectangle en cours, au-delà de ses coins** : le nœud sous l'appui, qu'un clic court
/// choisit — la membrane dont on a pressé le vide (MEMB-SEL-1), ou ce que `Maj` ajoute et `Ctrl`
/// retire —, et le sens que les touches lui ont donné à l'appui (🐞 121).
#[derive(Debug, Clone, Default)]
pub struct Cadre {
    pub vise: Option<PickCandidate>,
    pub sens: Sens,
    /// Où l'appui s'est posé, sous « Plusieurs » : plus loin, ce n'était pas un toucher.
    pub depart: (f64, f64),
}

impl Cadre {
    /// La main est partie, ou le geste est devenu un autre : ce n'était pas un toucher.
    pub(crate) fn oublier_le_toucher(&mut self) {
        self.vise = None;
        if self.sens == Sens::Basculer {
            self.sens = Sens::Remplacer;
        }
    }
}

impl GlucoseApp {
    /// Démarre le tracé d'un rectangle de sélection élastique, qui remplacera la sélection.
    pub fn start_selection_box(&mut self, sx: f64, sy: f64) {
        self.selection_box = Some((sx, sy, sx, sy));
        self.cadre.sens = Sens::Remplacer;
    }

    /// **🐞 121 — `Maj` ou `Ctrl` tenu à l'appui, c'est toujours une sélection, et rien ne bouge**
    /// (demande du 15/12) : sur un nœud, une membrane ou le vide, l'appui
    /// commence un rectangle ; relâché sans avoir bougé, c'est un clic, qui ajoute (`Maj`) ou
    /// retire (`Ctrl`) le seul nœud visé. Ce qui précède l'a déjà pris : les poignées (elles
    /// gardent leurs sens), un lien qu'on ouvre, une flèche qu'on suit — la cible dit le sens,
    /// jamais l'état. `Maj` pressé **pendant** un glisser reste l'axe : il ne passe pas ici.
    /// Rend vrai si l'appui est pris.
    pub(crate) fn appuyer_pour_choisir(&mut self, vise: Option<&PickCandidate>) -> bool {
        let sens = match (self.modifiers.control_key(), self.modifiers.shift_key()) {
            (true, _) => Sens::Retirer,
            (false, true) => Sens::Ajouter,
            (false, false) => return false,
        };
        if vise.is_some_and(|v| v.kind.est_une_prise() || v.owner == PickOwner::Groupe) {
            return false;
        }
        self.commit_editing();
        self.start_selection_box(self.mouse_pos.0, self.mouse_pos.1);
        self.cadre = Cadre {
            vise: vise.cloned(),
            sens,
            ..Default::default()
        };
        true
    }

    /// Le clic court d'un appui pour choisir : le nœud visé suit le sens des touches.
    pub(super) fn choisir_au_clic(&mut self, vise: &PickCandidate, sens: Sens) {
        match sens {
            Sens::Remplacer => self.select_node(vise),
            Sens::Ajouter => self.choisir_le_noeud(vise, true),
            Sens::Basculer if self.est_deja_selectionne(vise) => self.store.deselect(&vise.id),
            Sens::Basculer => self.choisir_le_noeud(vise, true),
            Sens::Retirer => self.store.deselect(&vise.id),
        }
    }

    /// Met à jour la position courante du rectangle élastique.
    pub fn update_selection_box(&mut self, sx: f64, sy: f64) {
        if let Some((x1, y1, _, _)) = self.selection_box {
            self.selection_box = Some((x1, y1, sx, sy));
        }
    }

    /// Applique la sélection élastique : tout élément dont la boîte croise le rectangle est
    /// sélectionné — et une flèche, si le rectangle touche son tracé dessiné (🐞 367). **Les dossiers
    /// aussi** (DOSSIER-2, fiche 130) : demande du 22/11, *« lorsqu'on maintient l'outil
    /// sélectionner, certains nœuds ne sont pas compris dedans, comme les dossiers »*.
    pub fn finish_selection_box(&mut self) {
        let cadre = std::mem::take(&mut self.cadre);
        let Some((x1, y1, x2, y2)) = self.selection_box.take() else {
            if cadre.sens == Sens::Basculer {
                return self.basculer_ce_qui_est_touche(&cadre);
            }
            let Cadre { vise, sens, .. } = cadre;
            // Au doigt, le vide d'une membrane n'ouvre aucun rectangle : le toucher la choisit, elle seule.
            if let Some(top) = vise {
                self.store.clear_selection();
                self.choisir_au_clic(&top, sens);
            }
            return;
        };
        // En deçà du seuil sur les deux axes, c'est un clic, pas un geste : dans le vide d'une
        // membrane, il la choisit (MEMB-SEL-1) ; avec `Maj` ou `Ctrl`, il ajoute ou retire ce
        // qu'il vise (🐞 121) ; dans le vide, il ne change rien.
        let sens = cadre.sens;
        let seuil = RUBBERBAND_MIN_PX * self.densite();
        if (x2 - x1).abs() <= seuil && (y2 - y1).abs() <= seuil {
            if sens == Sens::Basculer {
                self.basculer_ce_qui_est_touche(&cadre);
            } else if let Some(top) = cadre.vise {
                self.choisir_au_clic(&top, sens);
            }
            return;
        }
        let vp = self.store.viewport();
        let (left, top) = vp.vers_le_monde((x1.min(x2), y1.min(y2)));
        let (right, bottom) = vp.vers_le_monde((x1.max(x2), y1.max(y2)));
        let lasso = Rect::new(left, top, right - left, bottom - top);

        let Some(board) = self.store.active_board() else {
            return;
        };
        let focus = &self.renderer.focus;
        let reduites = self.renderer.reduites.carte();
        // Un texte se prend à la hauteur qu'il montre (🐞 201).
        let edition = self.editing_session.as_ref();
        let montrees = self.renderer.hauteurs_montrees(board, edition);
        let touche = |a: &Annotation, r: Rect| self.la_fleche_touche(board, a, r);
        // Une flèche se prend telle qu'elle est à l'écran : chercher ici les détours que le dessin n'a pas encore cherchés figeait
        // l'image d'un dixième de seconde sur deux mille flèches (fiche 592).
        let pris = self.renderer.itineraires.sans_chercher(|| {
            let voir = |id: &str| focus.laisse_voir(id);
            board.pris_par(lasso, voir, reduites, &montrees, touche)
        });

        if sens == Sens::Remplacer {
            self.store.clear_selection();
        }
        let retire = sens == Sens::Retirer;
        let store = &mut self.store;
        for id in pris.images {
            match retire {
                true => store.deselect(&id),
                false => store.select_image(id, true),
            }
        }
        for id in pris.annotations {
            match retire {
                true => store.deselect(&id),
                false => store.select_annotation(id, true),
            }
        }
        for id in pris.dossiers {
            match retire {
                true => store.deselect(&id),
                false => store.select_folder(id, true),
            }
        }
    }

    /// **Ce rectangle touche-t-il cette flèche là où elle se dessine ?** (🐞 367) Le même tracé que le clic : ses détours, sa
    /// pastille, et son échelle dans une minimisée.
    fn la_fleche_touche(&self, board: &Board, a: &Annotation, r: Rect) -> bool {
        let noeuds = self.noeuds_du_rendu(board);
        let mut regard = self.regard_du_trace(board);
        let carte = self.renderer.reduites.carte();
        let rang = carte.and_then(|c| c.par_id.get(a.id()).copied());
        let Some((rang, c)) = rang.zip(carte) else {
            return glucose_core::arrow::touche(a, noeuds, r, regard);
        };
        let reduite = &c.reductions[rang as usize];
        regard.echelle *= reduite.echelle;
        let noeuds = crate::renderer::arrow::NoeudsDuRendu {
            contournement: noeuds.contournement.map(|c| c.dans_le_cadre(rang)),
            ..noeuds
        };
        glucose_core::arrow::touche(a, noeuds, reduite.boite_depuis_le_monde(r), regard)
    }

    /// Ce que le dessin regarde : la fenêtre et la vue, en pixels physiques (🐞 179).
    fn regard_du_trace(&self, board: &Board) -> glucose_core::arrow::Regard {
        let (l, h) = self.taille_de_la_fenetre();
        glucose_core::arrow::Regard {
            pixels: f64::from(l.max(h)),
            echelle: board.viewport.scale,
        }
    }

    /// Ce qui mesure les nœuds pour les flèches, comme le dessin les mesure (FLECHE-4).
    pub(super) fn noeuds_du_rendu<'a>(
        &'a self,
        board: &'a Board,
    ) -> crate::renderer::arrow::NoeudsDuRendu<'a> {
        crate::renderer::arrow::NoeudsDuRendu {
            vues: &[],
            board,
            index: Some(&self.renderer.spatial_hash),
            typographie: &self.renderer.typography,
            math: &self.renderer.math,
            contournement: Some(self.renderer.contournement()),
        }
    }

    /// **MEMB-SEL-1 — dans le vide d'une membrane qu'on n'a pas choisie, le glisser trace le
    /// rectangle de sélection** (demande du 24/11 : *« au sein d'une membrane,
    /// si on veut faire un maintien du clic pour effectuer une sélection, c'est impossible car ça
    /// sélectionne la membrane »*). Un clic sans bouger la choisit, au relâchement ; choisie, elle
    /// se glisse par son vide ; son titre et son bord la prennent toujours d'un geste. Aucune durée
    /// à attendre : c'est la sélection qui départage, comme les sections de Figma (choisie, elle se
    /// déplace ; sinon, le rectangle). `Maj` (l'ajouter) et `Alt` (la pile) gardent leur sens.
    ///
    /// **Au doigt, son vide est du vide, choisie ou non** (fiche 654) : elle remplit l'écran d'un
    /// téléphone dès qu'on y a zoomé, et glisser l'emportait avec tout ce qu'elle porte. Le doigt y
    /// déplace la vue, un toucher la choisit ; elle se déplace par son titre et par son bord.
    pub(crate) fn appuyer_dans_une_membrane(&mut self, top: &PickCandidate) -> bool {
        if self.au_doigt() {
            return self.toucher_sans_prendre(top);
        }
        if top.kind != glucose_core::hit_priority::PickKind::MembraneBody
            || self.modifiers.shift_key()
            || self.modifiers.alt_key()
            || self.est_deja_selectionne(top)
        {
            return false;
        }
        self.commit_editing();
        self.store.clear_selection();
        self.cadre.vise = Some(top.clone());
        self.start_selection_box(self.mouse_pos.0, self.mouse_pos.1);
        true
    }

    /// **Un doigt qui glisse déplace la vue** (🐞 611) : un nœud ne bouge que s'il est déjà choisi, et un toucher le choisit. On ne
    /// pouvait pas se promener sans emporter ce qui était sous le doigt. Choisie, une membrane se tire encore par son titre ou son
    /// bord seulement : elle peut remplir l'écran, et l'on y resterait enfermé. Faux si le doigt prend le nœud.
    fn toucher_sans_prendre(&mut self, top: &PickCandidate) -> bool {
        if self.est_deja_selectionne(top) && !self.est_son_vide(top) {
            return false;
        }
        self.commit_editing();
        // Ce qui est choisi avec elle le reste tant qu'on ne touche pas : l'appui long ouvre son menu.
        if !self.est_deja_selectionne(top) {
            self.store.clear_selection();
        }
        self.cadre = Cadre {
            vise: Some(top.clone()),
            ..Default::default()
        };
        self.is_panning = true;
        true
    }

    /// Le dedans d'une membrane, loin de son bord.
    pub(super) fn est_son_vide(&self, top: &PickCandidate) -> bool {
        top.kind == PickKind::MembraneBody && !self.le_doigt_est_au_bord(&top.id)
    }

    /// **Le doigt est-il assez près du bord de cette membrane pour la prendre ?** La bande de la souris
    /// fait 14 points de chaque côté ; un doigt en demande le double (48 en tout, la cible qu'Android
    /// conseille).
    pub(super) fn le_doigt_est_au_bord(&self, id: &str) -> bool {
        const PRISE_AU_DOIGT: f64 = 24.0;
        let vp = self.store.viewport();
        let (x, y) = vp.vers_le_monde((self.mouse_pos.0, self.mouse_pos.1));
        let bande = PRISE_AU_DOIGT / self.zoom_logique();
        (self.store.active_board())
            .and_then(|b| b.annotation(id)?.rect())
            .is_some_and(|r| {
                (x - r.left)
                    .min(r.right() - x)
                    .min(y - r.top)
                    .min(r.bottom() - y)
                    < bande
            })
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
            ecran: Some(self.regard_du_trace(board)),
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

    /// Une prise de ce qui est choisi — poignée, bande de rotation — est-elle en ce point ?
    pub(crate) fn une_prise_est_en(&self, point: (f64, f64)) -> bool {
        self.store.active_board().is_some_and(|board| {
            let noeuds = self.noeuds_du_rendu(board);
            let entree = self.entree_du_clic(board, point, Some(&noeuds));
            glucose_core::hit_priority::est_sur_une_prise(&entree)
        })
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
        let noeuds = self.noeuds_du_rendu(board);
        let input = self.entree_du_clic(board, (wx, wy), Some(&noeuds));
        let reduites = &self.renderer.reduites;
        // **Chaque cadre ne mesure que ce qu'il porte** (🐞 138, fiche 373) : mesurer une flèche,
        // c'est chercher son tracé — cherché dans un cadre qui n'est pas le sien, puis jeté.
        let cadre_de = |r: u32| reduites.carte().and_then(|k| k.cadre_du_rang(r));
        let du_monde = |r: u32| cadre_de(r).is_none();
        let mut candidats =
            collect_candidates_du_cadre(&input, &self.renderer.spatial_hash, &du_monde);
        // Ce qu'une minimisée porte ne s'attrape pas à sa place vraie, mais là où elle le dessine.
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
            let porte = |r: u32| cadre_de(r) == Some(i as u32);
            let mut ici = collect_candidates_du_cadre(&input, &self.renderer.spatial_hash, &porte);
            ici.retain(|c| {
                reduites
                    .carte()
                    .is_some_and(|k| k.par_id.get(&c.id) == Some(&(i as u32)))
            });
            // La plus profonde d'abord : elle est dessinée par-dessus celles qui la portent.
            dedans.splice(0..0, ici);
        }
        dedans.extend(candidats);
        // **Dans la bande de son bord, une minimisée passe avant son propre contenu** (L4), où que soit ce contenu : ce qui est dessiné au bord est ce qu'on attrape.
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
        dedans.sort_by_key(|c| !c.kind.est_une_prise());
        self.garder_ce_qui_s_attrape(&mut dedans);
        dedans
    }

    /// Retire de la pile ce qui se voit sans s'attraper.
    fn garder_ce_qui_s_attrape(&self, dedans: &mut Vec<PickCandidate>) {
        // Les coins d'un groupe qui porte un nœud réduit : dessinés sans prise, donc sans clic.
        if self.emprise_du_groupe().is_none() {
            dedans.retain(|c| c.owner != PickOwner::Groupe);
        }
        // En focus, ce qu'on ne voit pas ne s'attrape pas (MEMB-2) ; la minimisée du focus non plus :
        // elle se montre à son cadre vu de l'intérieur, son bord et ses poignées vivent à sa boîte (L4).
        let carte = self.renderer.reduites.carte();
        let du_focus = carte.and_then(|c| c.cadre_du_focus.as_ref().map(|f| &f.0));
        // Au doigt, pas de bande de rotation (🐞 128) : sans survol, rien ne l'annonce, et le doigt
        // qui part juste hors d'un coin déplace le canevas, comme avant.
        let sans_bande = self.au_doigt();
        dedans.retain(|c| {
            self.renderer.focus.laisse_voir(&c.id)
                && du_focus != Some(&c.id)
                && !(sans_bande && c.kind == PickKind::Rotation)
        });
    }
}

#[cfg(test)]
mod tests;
