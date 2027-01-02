//! Les outils de création : ce qui naît sous le curseur quand on clique avec un outil.
//!
//! # Une seule fabrique par nœud
//!
//! Chaque nœud a **une** fonction qui le fait naître, et elle passe par le constructeur du
//! modèle. Le clic d'outil, la carte d'accueil, un test : tous appellent la même, donc tous
//! obtiennent la même chose. Avant, le clic recopiait quatorze champs par nœud et faisait naître
//! un pense-bête de 180 × 130 en corps 12 là où la fiche 06 § 5.2 en veut un de 160 × 120 en
//! corps 13 — et où le rendu, la sélection et le magnétisme en attendaient un de 160 × 120.
//!
//! Ce qu'une fabrique pose, c'est ce que le document doit **connaître** : une carte de texte
//! porte sa largeur de naissance et la hauteur de son texte (TEXT-FIT-1), parce que l'arbitre
//! de clic, l'index spatial et les poignées lisent cette boîte dans le document. Tout le reste
//! — couleur, corps, taille d'un pense-bête — reste `None` : c'est le rendu qui connaît les
//! valeurs de la référence, et un document n'a pas à les recopier.

use super::fleche_touchee::Depart;
use crate::app::GlucoseApp;
use crate::renderer::card::libre::largeur_libre;
use crate::renderer::card::{text_card_fit_height, MisesEnPage};
use crate::renderer::math::MathRenderer;
use crate::renderer::richtext::TextMode;
use crate::typography::Typography;
use crate::ui::ActiveTool;
use glucose_core::store::pousser::hauteur_de_page;
use glucose_core::types::{Annotation, CanvasFolder, DEFAULT_TEXT_CARD_WIDTH};

/// Ce qu'une carte de texte fraîche dit.
pub const NEW_TEXT: &str = "Nouveau texte";
/// Ce qu'un pense-bête frais dit.
pub const NEW_STICKY: &str = "Nouvelle note";
/// Le nom d'une membrane fraîche.
pub const NEW_MEMBRANE: &str = "Groupe";

/// Ce que dit un nœud qu'on vient de poser, et qui ne nomme rien.
pub const DE_NAISSANCE: [&str; 3] = [NEW_TEXT, NEW_STICKY, NEW_MEMBRANE];
/// Le nom d'un dossier frais.
pub const NEW_FOLDER: &str = "Dossier";

/// La taille d'une membrane et d'un dossier posés d'un clic, en unités monde — celle du noyau, d'où
/// la loi du titre des membranes part (TITRE-1).
pub const NEW_CONTAINER_SIZE: (f64, f64) = glucose_core::membrane_titre::NAISSANCE;

/// En deçà de cette longueur, en unités monde, une flèche tracée est tenue pour un simple
/// clic, et ne se pose pas.
///
/// La valeur n'est pas choisie : c'est la demi-bande qui la désigne au curseur
/// ([`glucose_core::arrow::BAND_PX`]). Plus courte qu'elle, une flèche tient entièrement
/// sous le point qui sert à l'attraper — elle ne serait qu'une cible sans trait.
pub const MIN_ARROW_LENGTH: f64 = glucose_core::arrow::BAND_PX / 2.0;

/// Une carte de texte **libre** (TEXT-FIT-3, fiche 197), haute comme son texte (TEXT-FIT-1) : large
/// de sa plus longue ligne, comme si on l'avait tapée — un texte collé, lâché ou d'accueil naît à
/// la largeur que la saisie lui donnerait (fiche 198 § 3) ; vide, il garde la place d'écrire.
pub fn text_card(
    typography: &Typography,
    math: &MathRenderer,
    id: impl Into<String>,
    x: f64,
    y: f64,
    text: impl Into<String>,
) -> Annotation {
    let text = text.into();
    let width = match text.is_empty() {
        true => DEFAULT_TEXT_CARD_WIDTH,
        false => {
            let mesure = (typography, math, &MisesEnPage::default());
            largeur_libre(mesure, &text, TextMode::Rendered)
        }
    };
    let height = text_card_fit_height(typography, math, &text, width);
    let mut card = Annotation::text(id, x, y, text);
    if let Annotation::Text {
        width: w,
        height: h,
        libre,
        ..
    } = &mut card
    {
        *w = Some(width);
        // Plus long qu'une page, il naît haut d'une page, et défile.
        *h = Some(height.min(hauteur_de_page(width)));
        *libre = true;
    }
    card
}

/// Un objet en train de naître sous la main.
///
/// # DRAW-1 — le geste se décide au relâchement
///
/// Un outil de création pose son objet dès l'appui, à sa taille de naissance, puis le suit
/// tant que la main glisse. Un **clic** garde donc la naissance, un **glisser** dessine —
/// et c'est la même différence, au même endroit, que celle qui sépare un pan d'un menu
/// contextuel au clic droit. Aucun mode, aucun modificateur : le curseur a bougé, ou non.
///
/// L'objet est créé tout de suite plutôt qu'au relâchement, pour qu'on le voie naître. Les
/// écritures qui suivent tiennent dans une seule entrée d'annulation.
#[derive(Debug, Clone)]
pub struct DrawSession {
    /// Le nœud posé à l'appui, celui que le glisser étire.
    pub id: String,
    /// Le point du monde où la main s'est posée.
    pub start: (f64, f64),
    /// Le nœud dont la flèche part, s'il y en a un : la pointe ne s'y accroche pas.
    pub source: Option<String>,
    /// Le côté du nœud, quand la flèche naît d'un « + » (fiche 666) : lâchée dans le vide, un texte naît à son bout.
    pub plus: Option<glucose_core::plus::Cote>,
    /// Le texte déjà touché, flèche en main : un second toucher les relie.
    pub depart: Option<Depart>,
}

impl GlucoseApp {
    /// Pose sous `(wx, wy)` ce que l'outil actif crée, puis rend l'outil de sélection.
    ///
    /// Rend `false` pour les outils qui ne créent rien — sélection et main — : le clic n'a
    /// pas été consommé.
    pub fn place_with_tool(&mut self, wx: f64, wy: f64) -> bool {
        // PLACEMENT-1 : l'élément se pose là où son fantôme était — aimanté.
        let (wx, wy) = self
            .placement_aimante((wx, wy))
            .map_or((wx, wy), |f| (f.rect.left, f.rect.top));
        self.ui.placement.fantome = None;
        if matches!(
            self.ui.active_tool,
            ActiveTool::Select | ActiveTool::Pan | ActiveTool::Plusieurs
        ) {
            return false;
        }
        // Poser valide ce qu'on tapait, comme cliquer ailleurs, et avant la pose : `Ctrl+Z` les défait dans l'ordre (🐞 364).
        self.commit_editing();
        let (w, h) = NEW_CONTAINER_SIZE;
        match self.ui.active_tool {
            ActiveTool::Select | ActiveTool::Pan | ActiveTool::Plusieurs => return false,
            ActiveTool::Text => self.place_text_card(wx, wy),
            ActiveTool::Sticky => self.place_sticky(wx, wy),
            ActiveTool::Arrow => self.place_arrow(wx, wy),
            ActiveTool::Membrane | ActiveTool::Folder => {
                return self.poser_le_contenant((wx, wy, w, h));
            }
        }
        self.annoncer_la_pose();
        true
    }

    /// **Pose une membrane ou un dossier sur ce rectangle du monde** — sa taille de naissance
    /// au clic, celle que la main a tracée sinon (TRACE-1). Rend `false` sous un autre outil.
    pub(crate) fn poser_le_contenant(&mut self, (x, y, w, h): (f64, f64, f64, f64)) -> bool {
        self.commit_editing();
        match self.ui.active_tool {
            ActiveTool::Membrane => self.place_membrane((x, y, w, h)),
            ActiveTool::Folder => self.place_folder((x, y, w, h)),
            _ => return false,
        }
        self.ui.placement.fantome = None;
        self.annoncer_la_pose();
        true
    }

    /// L'outil annonce ce qu'il vient de poser, et il l'annonce **ici**. Chaque fabrique
    /// portait son propre message : quatre sites pour un seul événement. Puis la main revient
    /// à la sélection.
    fn annoncer_la_pose(&mut self) {
        if let Some(pose) = self.ui.active_tool.creation_label() {
            self.annoncer(pose);
        }
        self.ui.active_tool = ActiveTool::Select;
    }

    pub(super) fn annoncer(&mut self, pose: &str) {
        // Refusée, la pose a déjà sa phrase, qui dit pourquoi.
        let refusee = self.store.rideau_retenu.is_some() || self.store.rideau_refuse.is_some();
        if !refusee {
            self.ui.show_toast(pose);
        }
    }

    /// **Ce qu'une flèche lâchée relie vraiment** (🐞 567) : un bout tombé à côté se voyait mal, et se disait « ajoutée ».
    fn annoncer_la_fleche(&mut self, board: &str, id: &str) {
        let Some(Annotation::Arrow {
            source_id,
            target_id,
            ..
        }) = self.store.project.annotation(board, id)
        else {
            return;
        };
        let dit = match (source_id.is_some(), target_id.is_some()) {
            (true, true) => "Flèche ajoutée",
            (false, false) => "Flèche posée, sans rien relier",
            _ => "Flèche posée, un bout dans le vide",
        };
        self.annoncer(dit);
    }

    fn place_text_card(&mut self, wx: f64, wy: f64) {
        let id = self.store.generate_id("text");
        let card = text_card(
            &self.renderer.typography,
            &self.renderer.math,
            &id,
            wx,
            wy,
            NEW_TEXT,
        );
        self.add_and_edit(card, id, NEW_TEXT);
    }

    fn place_sticky(&mut self, wx: f64, wy: f64) {
        let id = self.store.generate_id("sticky");
        let sticky = Annotation::sticky(&id, wx, wy, NEW_STICKY);
        self.add_and_edit(sticky, id, NEW_STICKY);
    }

    /// Une carte ou un pense-bête naît en édition : le texte de départ est là pour être
    /// remplacé, donc il naît **sélectionné** — la première touche l'efface.
    ///
    /// Il naissait le curseur à la fin, et il fallait `Ctrl+A` avant d'écrire : le commentaire
    /// disait « là pour être remplacé », et le code le laissait être prolongé.
    fn add_and_edit(&mut self, ann: Annotation, id: String, text: &str) {
        let board = self.store.project.active_board_id.clone();
        self.store.add_annotation(&board, ann);
        self.ecrire_dans_le_noeud_neuf(id, text);
    }

    /// Pose une flèche et ouvre le geste qui l'étire (DRAW-1), **accrochée** à ce qu'elle
    /// touche (ARROW-2).
    fn place_arrow(&mut self, wx: f64, wy: f64) {
        let board = self.store.project.active_board_id.clone();
        let id = self.store.generate_id("arrow");
        let depart = self.snap_for_arrow((wx, wy), &[]);
        let (sx, sy) = depart.point;

        self.store.begin_live_edit();
        let mut fleche = Annotation::arrow(&id, sx, sy, sx, sy);
        if let Annotation::Arrow { source_id, .. } = &mut fleche {
            *source_id = depart.node.clone();
        }
        self.store.add_annotation(&board, fleche);
        self.draw_session = Some(DrawSession {
            id,
            start: (sx, sy),
            source: depart.node,
            plus: None,
            depart: self.ui.depart.take(),
        });
    }

    /// Où un bout de flèche se pose ici, et à quoi il s'accroche (ARROW-2) — parmi ce que
    /// l'index trouve autour du point, et non le tableau entier (SNAP-3).
    pub(crate) fn snap_for_arrow(
        &mut self,
        point: (f64, f64),
        exclude: &[&str],
    ) -> glucose_core::arrow::Snap {
        let r = glucose_core::arrow::SNAP_DIST;
        let zone = (point.0 - r, point.1 - r, point.0 + r, point.1 + r);
        let rangs = self.renderer.rangs_du_present(&self.store, zone);
        let Some(board) = self.store.active_board() else {
            return glucose_core::arrow::Snap::free(point);
        };
        // La boîte même que le parcours du tableau lisait : une photo par sa boîte droite.
        // Une membrane se vise par sa frontière (ARROW-4, fiche 130).
        let boite_du_rang = |k: u32| {
            use glucose_core::arrow::Visee;
            use glucose_core::quadtree::Noeud;
            match glucose_core::quadtree::noeud_au_rang(board, k)? {
                Noeud::Image(i) => Some((i.id.as_str(), i.rect(), Visee::Boite)),
                Noeud::Annotation(a) => Some((a.id(), a.rect()?, Visee::de(a))),
                Noeud::Dossier(f) => Some((f.id.as_str(), f.rect(), Visee::Boite)),
            }
        };
        // Ce qu'une minimisée porte se vise là où elle le dessine (fiche 299, décision
        // 10/12) : jamais à sa place vraie, que l'œil ne voit pas.
        let mut en_clair = rangs;
        self.renderer.reduites.retirer_le_reduit(&mut en_clair);
        let mut candidats: Vec<_> = en_clair.into_iter().filter_map(boite_du_rang).collect();
        let reductions =
            (self.renderer.reduites.carte()).map_or_else(Vec::new, |c| c.reductions.clone());
        let par_reduction: Vec<Vec<u32>> = reductions
            .iter()
            .map(|r| {
                let (x0, y0) = r.depuis_le_monde((zone.0, zone.1));
                let (x1, y1) = r.depuis_le_monde((zone.2, zone.3));
                self.renderer
                    .rangs_du_present(&self.store, (x0, y0, x1, y1))
            })
            .collect();
        for (i, (r, rangs)) in reductions.iter().zip(par_reduction).enumerate() {
            for k in rangs {
                let porte = (self.renderer.reduites.carte()).and_then(|c| c.cadre_du_rang(k));
                if porte != Some(i as u32) {
                    continue;
                }
                if let Some((id, rect, visee)) = boite_du_rang(k) {
                    candidats.push((id, r.boite_vers_le_monde(rect), visee));
                }
            }
        }
        glucose_core::arrow::snap_parmi(candidats, point, exclude)
    }

    /// Le glisser en cours amène la pointe de la flèche sous le curseur — ou sur le nœud
    /// qu'elle vise, s'il est assez près (ARROW-2).
    pub fn update_draw(&mut self, wx: f64, wy: f64) {
        let Some(session) = self.draw_session.clone() else {
            return;
        };
        let board = self.store.project.active_board_id.clone();
        // La flèche elle-même et le nœud dont elle part sont écartés : sans quoi elle se
        // refermerait sur son origine dès le premier pixel de glisser.
        let mut exclude = vec![session.id.as_str()];
        exclude.extend(session.source.as_deref());
        let cible = self.snap_for_arrow((wx, wy), &exclude);

        self.store.update_annotation(&board, &session.id, |ann| {
            if let Annotation::Arrow {
                x2, y2, target_id, ..
            } = ann
            {
                *x2 = cible.point.0;
                *y2 = cible.point.1;
                *target_id = cible.node.clone();
            }
        });
        self.sonder();
    }

    /// Ferme le geste de création : une seule entrée d'annulation pour tout le tracé.
    ///
    /// **Un clic dont la main n'a pas bougé, ou un glisser revenu à son départ, ne pose rien** (🐞 250) :
    /// un petit trait qui ne reliait rien naissait sous le doigt. L'outil reste en main, et le texte touché est
    /// le premier de deux ([`super::fleche_touchee`]).
    pub fn finish_draw(&mut self) {
        // Un second doigt, ou l'appui long, finit le geste du premier : un « + » n'était pas demandé.
        let plus = self.draw_session.as_ref().is_some_and(|s| s.plus.is_some());
        if plus && self.un_doigt_est_pose() {
            self.renoncer_au_trace_d_une_fleche();
            return;
        }
        let Some(mut session) = self.draw_session.take() else {
            return;
        };
        if self.finir_un_plus(&session) {
            return;
        }
        let board = self.store.project.active_board_id.clone();
        let tracee = |a: &Annotation| match a {
            Annotation::Arrow { x, y, x2, y2, .. } => (x2 - x).hypot(y2 - y) >= MIN_ARROW_LENGTH,
            _ => false,
        };
        let glissee = (self.store.project.annotation(&board, &session.id)).is_some_and(tracee);
        if !glissee && !self.relier_au_premier_touche(&board, &mut session) {
            self.retenir_le_toucher(session);
            return;
        }
        // Les mêmes bouts qu'une autre : la question, avant que le geste n'existe (fiche 149 § 2).
        if !self.demander_si_en_double(&board, &session.id) {
            // Relié à un nœud du dedans, celui qui est posé sur le bord entre : le même geste (🐞 359).
            self.faire_entrer_par_la_fleche(&board, &session.id);
            self.store.end_live_edit();
            self.annoncer_la_fleche(&board, &session.id);
            self.rechoisir_sa_source(&session);
        }
        self.sonder();
    }

    /// La membrane prend ce qu'elle entoure (MEMB-9, la loi du dépôt) : la pose et l'adoption
    /// font **un** geste, comme le dossier.
    fn place_membrane(&mut self, (wx, wy, w, h): (f64, f64, f64, f64)) {
        let board = self.store.project.active_board_id.clone();
        let id = self.store.generate_id("membrane");
        let mut membrane = Annotation::membrane(&id, wx, wy, w, h);
        if let Annotation::Membrane { text, .. } = &mut membrane {
            *text = Some(NEW_MEMBRANE.to_string());
        }
        self.store.begin_live_edit();
        self.store.add_annotation(&board, membrane);
        self.store.adopter_ce_qu_elle_entoure(&board, &id);
        self.store.end_live_edit();
    }

    /// Le dossier capture ce qui se trouve sous lui : `create_folder` le fait, crée le tableau
    /// enfant, et enregistre le tout comme **un** geste annulable.
    fn place_folder(&mut self, (wx, wy, w, h): (f64, f64, f64, f64)) {
        let board = self.store.project.active_board_id.clone();
        let mut folder = CanvasFolder::new(self.store.generate_id("folder"), NEW_FOLDER, "");
        (folder.x, folder.y, folder.width, folder.height) = (wx, wy, w, h);
        self.store.create_folder(&board, folder);
    }
}

#[cfg(test)]
#[path = "tools/accroche_tests.rs"]
mod accroche_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use glucose_core::text::Selection;
    use glucose_core::types::{DEFAULT_STICKY_HEIGHT, DEFAULT_STICKY_WIDTH};

    fn app_with_tool(tool: ActiveTool) -> GlucoseApp {
        let mut app = GlucoseApp::new();
        app.ui.active_tool = tool;
        app
    }

    fn last_annotation(app: &GlucoseApp) -> &Annotation {
        app.store
            .active_board()
            .expect("un tableau")
            .annotations
            .last()
            .expect("une annotation")
    }

    /// Fiche 06 § 5.2 — un pense-bête naît de la taille de naissance du modèle, sans rien
    /// recopier dans le document : le rendu, la sélection et le magnétisme lisent la même boîte.
    #[test]
    fn test_a_sticky_is_born_with_the_model_size_and_nothing_hardcoded() {
        let mut app = app_with_tool(ActiveTool::Sticky);
        assert!(app.place_with_tool(10.0, 20.0));

        let sticky = last_annotation(&app);
        assert_eq!(
            sticky.size(),
            Some((DEFAULT_STICKY_WIDTH, DEFAULT_STICKY_HEIGHT))
        );
        let Annotation::Sticky {
            width,
            height,
            font_size,
            color,
            bg_color,
            ..
        } = sticky
        else {
            panic!("un pense-bête");
        };
        assert!(
            width.is_none() && height.is_none(),
            "la taille est celle du modèle"
        );
        assert!(font_size.is_none() && color.is_none() && bg_color.is_none());
        assert_eq!(
            app.ui.active_tool,
            ActiveTool::Select,
            "l'outil rend la main"
        );
        assert!(
            app.editing_session.is_some(),
            "le pense-bête naît en édition"
        );
    }

    /// TEXT-FIT-1 — une carte naît large de son texte (TEXT-FIT-3, fiche 198 § 3) et haute comme
    /// lui, et le document le sait : c'est ce que l'arbitre de clic et les poignées liront.
    #[test]
    fn test_a_text_card_is_born_at_its_birth_width_and_fitted_height() {
        let mut app = app_with_tool(ActiveTool::Text);
        assert!(app.place_with_tool(0.0, 0.0));

        let card = last_annotation(&app);
        let r = &app.renderer;
        let mesure = (&r.typography, &r.math, &r.mises_en_page);
        let largeur = largeur_libre(mesure, NEW_TEXT, TextMode::Rendered);
        assert!(largeur < DEFAULT_TEXT_CARD_WIDTH, "deux mots : {largeur}");
        let expected = text_card_fit_height(&r.typography, &r.math, NEW_TEXT, largeur);
        assert_eq!(card.size(), Some((largeur, expected)));
    }

    /// **Une carte et un pense-bête naissent leur texte sélectionné** : la première lettre
    /// tapée remplace « Nouveau texte » au lieu de s'y ajouter.
    #[test]
    fn test_le_texte_de_naissance_se_remplace_a_la_premiere_touche() {
        use crate::interactions::text_edit::keys::Command;
        for (outil, provisoire) in [
            (ActiveTool::Text, NEW_TEXT),
            (ActiveTool::Sticky, NEW_STICKY),
        ] {
            let mut app = app_with_tool(outil);
            assert!(app.place_with_tool(0.0, 0.0));
            let session = app.editing_session.as_ref().expect("en edition");
            assert_eq!(session.selection, Selection::all(provisoire));
            app.apply_text_command(Command::Insert("A".into()), false);
            assert_eq!(
                app.editing_session.as_ref().expect("en edition").buffer,
                "A"
            );
        }
    }

    /// Les outils qui ne créent rien ne consomment pas le clic.
    #[test]
    fn test_select_and_pan_create_nothing() {
        for tool in [ActiveTool::Select, ActiveTool::Pan, ActiveTool::Plusieurs] {
            let mut app = app_with_tool(tool);
            let before = app
                .store
                .active_board()
                .expect("un tableau")
                .annotations
                .len();
            assert!(!app.place_with_tool(0.0, 0.0));
            let after = app
                .store
                .active_board()
                .expect("un tableau")
                .annotations
                .len();
            assert_eq!(before, after);
            assert_eq!(app.ui.active_tool, tool);
        }
    }

    /// Un dossier et une membrane naissent de la même taille : ce sont les deux conteneurs du
    /// canevas.
    #[test]
    fn test_membrane_and_folder_are_born_the_same_size() {
        let mut app = app_with_tool(ActiveTool::Membrane);
        app.place_with_tool(0.0, 0.0);
        let membrane_size = last_annotation(&app).size();

        app.ui.active_tool = ActiveTool::Folder;
        app.place_with_tool(500.0, 500.0);
        let folder = &app.store.active_board().expect("un tableau").folders[0];

        assert_eq!(membrane_size, Some((folder.width, folder.height)));
        assert_eq!(membrane_size, Some(NEW_CONTAINER_SIZE));
    }
}
