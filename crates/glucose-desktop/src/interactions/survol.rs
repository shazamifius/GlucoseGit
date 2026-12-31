//! **La flèche sous la souris, et ce qu'elle désigne** (FLECHE-4).
//!
//! Tauri faisait briller, au survol d'une flèche, les passages qu'elle ancre dans ses deux
//! cartes (`glucose:hover-arrow`). Ici la souris suit la flèche qu'elle survole ; l'image
//! demande ensuite quels passages éclairer — calculés au dessin, jamais gardés : une édition
//! de la carte déplace le passage, et rien n'est à invalider.

use crate::animation::fil::DU_FIL;
use crate::app::GlucoseApp;
use crate::params::Eclairage;
use crate::ui::ActiveTool;
use glucose_core::hit_priority::PickKind;
use glucose_core::text_anchors::resolve_text_sel;
use glucose_core::types::Annotation;

impl GlucoseApp {
    /// **Suit ce que la souris survole** — la flèche (ce qu'elle ancre brille, FLECHE-4) et le
    /// nœud (ses liens se montrent pleins, LIEN-1) : l'arbitre de clic est seul juge de ce
    /// qu'elle vise, pour que ce qui s'allume soit ce qu'un clic sélectionnerait. Une seule
    /// visée pour les deux.
    pub(crate) fn suivre_le_survol(&mut self) {
        let vp = self.store.viewport();
        let (wx, wy) = vp.vers_le_monde((self.mouse_pos.0, self.mouse_pos.1));
        let candidat = self.pick_candidate_at(wx, wy);
        let fleche = candidat
            .as_ref()
            .filter(|c| c.kind == PickKind::Arrow)
            .map(|c| c.id.clone());
        if fleche != self.ui.fleche_survolee {
            self.ui.fleche_survolee = fleche;
            self.sonder();
        }
        self.ui.noeud_survole = candidat.map(|c| c.id);
        if self.la_main_change_un_lien() {
            self.sonder();
        }
    }

    /// **Le doigt s'est levé : plus rien n'est survolé** (🐞 446). Une souris, elle, reste où on la laisse.
    pub(crate) fn la_main_est_partie(&mut self) {
        self.curseur.leve = true;
        self.ui.fleche_survolee = None;
        self.ui.noeud_survole = None;
        self.ui.noeud_pressenti = None;
        self.ui.placement.fantome = None;
        self.ui.survol = crate::ui::bande::Survol::default();
        self.sonder();
    }

    /// **La souris dans le monde**, quand une souris la porte : rien au doigt, rien avant qu'elle
    /// ait bougé (LIEN-4).
    pub(crate) fn souris_dans_le_monde(&self) -> Option<(f64, f64)> {
        (self.curseur.vu && !self.curseur.leve && !self.au_doigt()).then(|| {
            let vp = self.store.viewport();
            vp.vers_le_monde((self.mouse_pos.0, self.mouse_pos.1))
        })
    }

    /// **La main change-t-elle un lien à l'écran ?** Un lien est plein quand on survole l'un de
    /// ses bouts (LIEN-1), et a sinon la présence que leur nombre et la souris lui laissent
    /// (LIEN-4). L'image ne se refait que si l'un des liens visibles changerait d'au moins un
    /// niveau d'écran depuis ce que la dernière image montre — le nœud survolé et la souris
    /// d'alors : en deçà, elle serait la même. Une seule question pour le survol et la souris
    /// (fiche 103 § 3 : « à la taille réelle, tout lien est déjà plein » n'était plus vrai depuis
    /// LIEN-4). Dans la fenêtre des liens, tous sont pleins : rien n'y change.
    fn la_main_change_un_lien(&mut self) -> bool {
        use crate::renderer::arrow::{presence, Main, NoeudsDuRendu};
        let ici = self.souris_dans_le_monde();
        let montree = (
            self.ui.survole_des_liens.as_deref(),
            self.ui.souris_des_liens,
        );
        if montree == (self.ui.noeud_survole.as_deref(), ici) {
            return false;
        }
        let Some(board) = self.store.active_board() else {
            return false;
        };
        let (l, h) = self.taille_de_la_fenetre();
        let vp = self.store.viewport();
        let (x0, y0) = vp.vers_le_monde((0.0, 0.0));
        let (x1, y1) = vp.vers_le_monde((f64::from(l), f64::from(h)));
        let rangs = self
            .renderer
            .rangs_du_present(&self.store, (x0, y0, x1, y1));
        let n = presence::liens_a_l_ecran(&rangs, board);
        let lecture =
            crate::renderer::scale::WorldScale::new(vp.scale, self.densite() as f32).lecture();
        let noeuds = NoeudsDuRendu {
            vues: &[],
            board,
            index: Some(&self.renderer.spatial_hash),
            typographie: &self.renderer.typography,
            math: &self.renderer.math,
            // Les tracés mêmes du dessin — une flèche écartée de ses parallèles comprise.
            contournement: Some(self.renderer.contournement()),
        };
        let mains = [
            Main {
                survole: montree.0,
                souris: montree.1,
            },
            Main {
                survole: self.ui.noeud_survole.as_deref(),
                souris: ici,
            },
        ];
        let liens = glucose_core::quadtree::Visibles::nouvelles(&rangs, board).annotations();
        let qui = (&self.store, &self.renderer.sens_des_textes);
        presence::la_main_change_un_lien(qui, liens, noeuds, mains, (n, lecture))
    }

    /// **Suit le nœud dont une flèche partirait**, sous l'outil Flèche armé : l'image ne se
    /// redessine que quand il change.
    pub(crate) fn suivre_le_noeud_pressenti(&mut self) {
        let pressenti = if self.ui.active_tool == ActiveTool::Arrow {
            let vp = self.store.viewport();
            let point = vp.vers_le_monde((self.mouse_pos.0, self.mouse_pos.1));
            self.snap_for_arrow(point, &[]).node
        } else {
            None
        };
        if pressenti != self.ui.noeud_pressenti {
            self.ui.noeud_pressenti = pressenti;
            self.sonder();
        }
    }

    /// **Suit les cartes désignées, et rend leur vivacité à cet instant** (LUEUR-2) : ce que
    /// l'image montre, et ce qui dit au réveil qu'une lueur glisse encore. Le fil du texte choisi s'avive aussi, à moitié
    /// (fiche 681) ; pas pendant qu'on trace une flèche, où la lueur ne dit que ce qu'elle vise.
    pub(crate) fn suivre_la_designation(&mut self) -> Vec<(String, f32)> {
        let maintenant = self.now_ms() as f64;
        let designees = self.cartes_designees();
        let trace = self.draw_session.is_some() || self.ui.active_tool == ActiveTool::Arrow;
        let fil = match trace {
            true => &[][..],
            false => self.vivacites.fil.suivre(&self.store),
        };
        let du_fil = fil.iter().map(|id| (id.as_str(), DU_FIL));
        let visees = designees.iter().map(|id| (id.as_str(), 1.0));
        let vers = du_fil.chain(visees).collect();
        self.vivacites.cartes.suivre_vers(&vers, maintenant);
        self.vivacites.cartes.vivacites(maintenant)
    }

    /// **Suit la pastille de relation sous la souris, et rend l'effacement de chacune**
    /// (BADGE-1) : la survolée s'efface en deux cents millisecondes, celle qu'on quitte
    /// revient de même.
    pub(crate) fn suivre_les_badges(&mut self) -> Vec<(String, f32)> {
        let maintenant = self.now_ms() as f64;
        let survolee: Vec<String> = self.badge_sous_la_souris().into_iter().collect();
        self.vivacites.badges.suivre(&survolee, maintenant);
        self.vivacites.badges.vivacites(maintenant)
    }

    /// **La flèche dont la pastille de relation est sous la souris** — par la géométrie même du
    /// dessin ([`crate::renderer::predicate::centre_du_badge`]), et parmi les seules flèches que
    /// l'index spatial trouve autour du point : aucun parcours du tableau. Celle qu'une minimisée
    /// porte se cherche là où elle la dessine (🐞 139, fiche 299) : le point ramené à sa place
    /// vraie par chaque réduction, jamais à sa place vraie, que l'œil ne voit pas.
    fn badge_sous_la_souris(&self) -> Option<String> {
        if self.curseur.leve {
            return None;
        }
        let board = self.store.active_board()?;
        let vp = self.store.viewport();
        let point = vp.vers_le_monde((self.mouse_pos.0, self.mouse_pos.1));
        if let Some(id) = self.badge_parmi(board, self.rangs_autour(point), point, None) {
            return Some(id);
        }
        let carte = self.renderer.reduites.carte()?;
        carte.reductions.iter().enumerate().find_map(|(i, r)| {
            let vrai = r.depuis_le_monde(point);
            let mut rangs = self.rangs_autour(vrai);
            rangs.retain(|&k| carte.cadre_du_rang(k) == Some(i as u32));
            self.badge_parmi(board, rangs, vrai, Some(i as u32))
        })
    }

    /// Les rangs que l'index trouve à une pastille de ce point.
    fn rangs_autour(&self, (x, y): (f64, f64)) -> Vec<u32> {
        let rayon = f64::from(crate::renderer::predicate::BADGE_RAYON);
        (self.renderer.spatial_hash).query_rect_ranks(x, y, x, y, rayon)
    }

    /// **Parmi ces rangs, la flèche dont la pastille couvre ce point** : sur le tableau, ou
    /// (`cadre`) à la place vraie du contenu d'une minimisée, les bouts lus comme sa sous-vue les
    /// lit pour la dessiner ([`crate::renderer::reduites::passe_de`]).
    fn badge_parmi(
        &self,
        board: &glucose_core::types::Board,
        rangs: Vec<u32>,
        (wx, wy): (f64, f64),
        cadre: Option<u32>,
    ) -> Option<String> {
        use crate::renderer::predicate::{centre_du_badge, BADGE_RAYON};
        let rayon = f64::from(BADGE_RAYON);
        let noeuds = crate::renderer::arrow::NoeudsDuRendu {
            vues: &[],
            board,
            index: Some(&self.renderer.spatial_hash),
            typographie: &self.renderer.typography,
            math: &self.renderer.math,
            contournement: Some(cadre.map_or(self.renderer.contournement(), |c| {
                self.renderer.contournement().dans_le_cadre(c)
            })),
        };
        rangs.into_iter().find_map(|rang| {
            let Some(glucose_core::quadtree::Noeud::Annotation(fleche)) =
                glucose_core::quadtree::noeud_au_rang(board, rang)
            else {
                return None;
            };
            // Tel qu'il est à l'écran : le chercher ici le paierait hors de la tranche de l'image (ITINERAIRE-2).
            let morceaux = (self.renderer.itineraires)
                .sans_chercher(|| glucose_core::arrow::morceaux_with(fleche, noeuds))?;
            let milieu = glucose_core::arrow::milieu_du_trace(&morceaux)?;
            let editing = self
                .editing_session
                .as_ref()
                .filter(|s| s.ann_id == fleche.id());
            let etiquette = crate::renderer::arrow_label::montre_une_etiquette(fleche, editing);
            let (cx, cy) = centre_du_badge(fleche, milieu, etiquette)?;
            ((cx - wx).hypot(cy - wy) <= rayon).then(|| fleche.id().to_string())
        })
    }

    /// **Les cartes dont la lueur s'avive dans cette image** (LUEUR-1) — ce à quoi une flèche
    /// va se lier, ou se lie :
    ///
    /// * la flèche qui naît sous la main : ce que sa pointe vise ;
    /// * l'outil Flèche armé : le nœud dont elle partirait, et le premier de deux déjà touché ;
    /// * une flèche survolée : ceux de ses bouts qui ne désignent pas de passage — un passage
    ///   ancré brille à sa place, lui seul.
    pub(crate) fn cartes_designees(&self) -> Vec<String> {
        let Some(board) = self.store.active_board() else {
            return Vec::new();
        };
        if let Some(session) = &self.draw_session {
            let visee = match self.store.project.annotation(&board.id, &session.id) {
                Some(Annotation::Arrow { target_id, .. }) => target_id.clone(),
                _ => None,
            };
            let touche = session.depart.as_ref().map(|d| d.noeud.clone());
            return visee.into_iter().chain(touche).collect();
        }
        // L'outil rendu, ce qu'il pressentait ne vaut plus — même avant que la souris bouge.
        if self.ui.active_tool == ActiveTool::Arrow {
            let touche = self.ui.depart.as_ref().map(|d| &d.noeud);
            return (self.ui.noeud_pressenti.iter().chain(touche).cloned()).collect();
        }
        let Some(Annotation::Arrow {
            source_id,
            target_id,
            source_text_sel,
            target_text_sel,
            ..
        }) = self
            .ui
            .fleche_survolee
            .as_ref()
            .and_then(|id| self.store.project.annotation(&board.id, id))
        else {
            return Vec::new();
        };
        [(source_id, source_text_sel), (target_id, target_text_sel)]
            .into_iter()
            .filter(|(_, passage)| {
                !glucose_core::text_anchors::has_text_selection(passage.as_ref())
            })
            .filter_map(|(bout, _)| bout.clone())
            .collect()
    }

    /// **Les passages à faire briller dans cette image** : ceux que la flèche survolée ancre,
    /// dans sa source et dans sa cible, chacun à la couleur de sa carte.
    pub(crate) fn eclairages(&self) -> Vec<Eclairage> {
        // L'éditeur d'ancres ouvert, c'est ce qu'on choisit qui brille.
        if let Some(choisi) = self.eclairages_de_l_ancrage() {
            return choisi;
        }
        let (Some(id), Some(board)) = (&self.ui.fleche_survolee, self.store.active_board()) else {
            return Vec::new();
        };
        let Some(Annotation::Arrow {
            source_id,
            target_id,
            source_text_sel,
            target_text_sel,
            ..
        }) = self.store.project.annotation(&board.id, id)
        else {
            return Vec::new();
        };
        [(source_id, source_text_sel), (target_id, target_text_sel)]
            .into_iter()
            .filter_map(|(carte, passage)| {
                let carte = carte.as_ref()?;
                let texte = self
                    .store
                    .project
                    .annotation(&board.id, carte)?
                    .own_text()?;
                let plages: Vec<(usize, usize)> = resolve_text_sel(&texte, passage.as_ref())
                    .into_iter()
                    .map(|p| (p.start, p.end))
                    .collect();
                (!plages.is_empty()).then(|| Eclairage {
                    carte: carte.clone(),
                    plages,
                    teinte: None,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
