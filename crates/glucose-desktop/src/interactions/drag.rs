//! Gestion du glisser-déplacer d'éléments avec alignement intelligent (SNAP-1).

use crate::app::GlucoseApp;
use crate::canvas::screen_to_world;
use glucose_core::geometry::Rect;
use glucose_core::hit_priority::PickOwner;
use glucose_core::smart_align::{snap_move_sur, union_rect, AlignRect, SnapGuides};
use std::collections::HashSet;

/// **La base d'un glisser**, notée à l'appui : ce que l'aimant regarde — les boîtes de ce qui est
/// emporté. Ce que chaque pas salit, la sonde de la scène le trouve (fiche 281) : l'encre de ce
/// qui bouge, le titre des membranes et les flèches qui s'y accrochent compris.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BaseDuGlisser {
    pub boite: AlignRect,
}

/// **GLISSER-2 — ce qu'on glisse avance de pixels entiers.** Le déplacement du geste, en unités
/// monde, arrondi au pixel entier de l'écran où il se fait (`echelle` : pixels par unité).
///
/// Sous Wayland, la souris donne des positions fractionnaires (l'accélération de libinput, une
/// échelle de 125 ou 150 %) : chaque pas posait ce qu'on glisse à une autre phase sous-pixel, et
/// chaque composant emporté — une membrane et tous ses textes — se rendait de nouveau, à chaque
/// image (fiche 151 : 3,4 ms de textures par image en 4K à 150 %, 0,03 ms par pas entiers). Par
/// pixels entiers, la phase reste celle du départ, et la texture celle qu'on avait. Un demi-pixel
/// de retard au plus sur la main : rien ne se voit, rien ne se refait.
fn au_pixel_entier((dx, dy): (f64, f64), echelle: f64) -> (f64, f64) {
    (
        (dx * echelle).round() / echelle,
        (dy * echelle).round() / echelle,
    )
}

/// **L'axe d'un glisser contraint** (fiche 228 ; `Maj` tenu, comme Figma, Illustrator et PureRef) :
/// celui où la main est allée le plus loin depuis l'appui — il peut changer en cours de route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Axe {
    Horizontal,
    Vertical,
}

impl Axe {
    pub(crate) fn du((dx, dy): (f64, f64)) -> Self {
        if dx.abs() >= dy.abs() {
            Axe::Horizontal
        } else {
            Axe::Vertical
        }
    }

    /// Le déplacement réduit à cet axe.
    pub(crate) fn garder(self, (dx, dy): (f64, f64)) -> (f64, f64) {
        match self {
            Axe::Horizontal => (dx, 0.0),
            Axe::Vertical => (0.0, dy),
        }
    }
}

/// **Ce qu'un glisser porte**, de l'appui au lâcher — un seul état, remis à zéro d'un coup.
#[derive(Debug, Clone, Default)]
pub struct Glisser {
    /// Où la main a appuyé, en unités monde.
    pub depart: (f64, f64),
    /// Ce que l'aimant regarde, et ce que chaque pas salit.
    pub base: Option<BaseDuGlisser>,
    /// Ce que le glisser emporte, que l'aimant ne regarde pas (SNAP-4).
    pub exclus: HashSet<String>,
    /// Le déplacement déjà appliqué, aimant compris.
    pub applique: (f64, f64),
    /// **Le dossier sous ce qu'on glisse** : le lâcher l'y range (RANGER-2, fiche 134).
    pub depot: Option<String>,
    /// **Un glisser qui règle l'opacité des images** plutôt que leur place (fiche 216).
    pub opacite: Option<crate::interactions::opacite_image::SessionOpacite>,
    /// **L'échelle de la membrane minimisée** où se dessine tout ce qu'on glisse (fiche 278) : un
    /// pas de la souris y vaut `1 / échelle` dans son contenu, pour que le nœud la suive.
    pub reduction: Option<f64>,
    /// Le glisser a déjà changé la sélection de membrane : son déplacement se compte depuis là, mais
    /// le geste a bien eu lieu (le lâcher doit finir son travail).
    pub deplace: bool,
    /// Où est la main, en unités monde : c'est elle qui décide de la membrane du dépôt.
    pub main: (f64, f64),
}

impl GlucoseApp {
    /// Initialise une session de drag pour les éléments sélectionnés.
    pub fn init_item_drag(&mut self, wx: f64, wy: f64) {
        self.is_dragging_item = true;
        self.glisser.depart = (wx, wy);
        self.glisser.applique = (0.0, 0.0);
        self.glisser.reduction = self.echelle_de_la_selection();
        self.store.begin_live_edit();
        // Un nœud tenu est en transit : le contenu des minimisées garde son échelle sous la main.
        let tableau = self.store.project.active_board_id.clone();
        self.store.figer_les_echelles(&tableau);

        self.preparer_la_base_du_glisser();
    }

    /// La boîte englobante de ce qu'on glisse, et ce que l'aimant ne regarde pas (SNAP-1) — à l'appui,
    /// et de nouveau quand le dépôt en transit change d'échelle.
    fn preparer_la_base_du_glisser(&mut self) {
        // Ce que l'aimant ne regarde pas (SNAP-1). Ce qui bouge
        // est ce que la sélection emporte — le contenu de ses membranes compris (MEMB-1) : il se
        // redessine avec elle, et une membrane ne s'aimante pas sur ses propres membres.
        let emport = self
            .store
            .ce_qu_emporte_la_selection(&self.store.project.active_board_id);
        if let Some(board) = self.store.active_board() {
            let mut exclude: HashSet<String> = emport.ids().cloned().collect();
            let mut rects = emport.boites(board);
            for f in board
                .folders
                .iter()
                .filter(|f| self.store.selected_folder_ids.contains(&f.id))
            {
                exclude.insert(f.id.clone());
                rects.push(f.rect());
            }
            self.glisser.base = union_rect(&rects).map(|boite| BaseDuGlisser { boite });
            self.glisser.exclus = exclude;
        }
    }

    /// L'échelle de la minimisée qui porte tout ce qu'on choisit, s'il y en a une seule.
    fn echelle_de_la_selection(&self) -> Option<f64> {
        self.echelle_commune(self.renderer.reduites.carte())
    }

    /// La même, lue dans une carte neuve (échelles figées) : le rendu n'a pas encore vu le dépôt.
    fn echelle_en_transit(&self) -> Option<f64> {
        let board = self.store.active_board()?;
        let carte = glucose_core::membrane_reduite::carte_des_reductions_figee(
            board,
            self.renderer.focus.membrane(),
            self.store.k_fige.as_ref(),
        );
        self.echelle_commune(carte.as_ref())
    }

    fn echelle_commune(
        &self,
        carte: Option<&glucose_core::membrane_reduite::CarteDesReductions>,
    ) -> Option<f64> {
        let store = &self.store;
        let mut ids = (store.selected_image_ids.iter()).chain(&store.selected_annotation_ids);
        let premiere = carte?.de(ids.next()?)?;
        let la_meme = |id: &String| {
            carte
                .and_then(|c| c.de(id))
                .is_some_and(|r| r.membrane == premiere.membrane)
        };
        (ids.all(la_meme) && store.selected_folder_ids.is_empty()).then_some(premiere.echelle)
    }

    /// **Un nœud tenu change de membrane sous la main** (fiche 278) : le dépôt a posé son
    /// appartenance et sa place (centre vu gardé) ; le geste repart de la main, à l'échelle de sa
    /// nouvelle membrane — la réduite en y entrant, la vraie en en sortant.
    fn reprendre_le_glisser(&mut self, (wx, wy): (f64, f64)) {
        self.glisser.depart = (wx, wy);
        self.glisser.applique = (0.0, 0.0);
        self.renderer.reduites.invalider();
        let de = self.glisser.reduction.unwrap_or(1.0);
        self.glisser.reduction = self.echelle_en_transit();
        // L'objet tenu prend la taille de son nouvel espace en douceur, sous la main.
        let vers = self.glisser.reduction.unwrap_or(1.0);
        if let (true, Some(ms)) = ((de - vers).abs() > 1e-9, self.renderer.horloge_ms) {
            let s = &self.store;
            let ids = (s.selected_image_ids.iter())
                .chain(&s.selected_annotation_ids)
                .cloned()
                .collect();
            self.renderer.reduites.lancer_l_entree(ids, de, ms);
        }
        self.preparer_la_base_du_glisser();
    }

    /// Déplace les éléments sélectionnés avec magnétisme en évitant toute dérive de curseur.
    pub fn handle_item_drag_move(&mut self, screen_x: f64, screen_y: f64) {
        let active_bid = self.store.project.active_board_id.clone();
        let vp = self.store.viewport();
        let (wx, wy) = screen_to_world(screen_x, screen_y, &vp);
        let k = self.glisser.reduction.unwrap_or(1.0);
        let (raw_dx, raw_dy) = au_pixel_entier(
            (
                (wx - self.glisser.depart.0) / k,
                (wy - self.glisser.depart.1) / k,
            ),
            vp.scale * k,
        );

        // `Maj` tenu : sur un seul axe, celui où la main va le plus (fiche 228).
        let axe = self
            .modifiers
            .shift_key()
            .then(|| Axe::du((raw_dx, raw_dy)));
        let (raw_dx, raw_dy) = axe.map_or((raw_dx, raw_dy), |a| a.garder((raw_dx, raw_dy)));
        let mut target_dx = raw_dx;
        let mut target_dy = raw_dy;
        self.active_guides = SnapGuides::default();

        // L'aimant regarde les voisines du monde : rien à aligner dans une minimisée.
        if self.ui.smart_align && self.glisser.reduction.is_none() {
            if let Some(base) = self.glisser.base.map(|b| b.boite) {
                let proposed = AlignRect {
                    left: base.left + raw_dx,
                    top: base.top + raw_dy,
                    width: base.width,
                    height: base.height,
                };
                // Les voisines de la sélection, parmi ce que l'écran montre (SNAP-4).
                let exclus = std::mem::take(&mut self.glisser.exclus);
                let lignes = self.lignes_d_aimant(proposed, &exclus);
                self.glisser.exclus = exclus;
                let snap = snap_move_sur(proposed, &lignes, self.options_d_aimant());
                target_dx += snap.dx;
                target_dy += snap.dy;
                self.active_guides = snap.guides;
            }
        }

        // L'aimant ne ramène pas sur l'axe qu'on a quitté.
        if let Some(a) = axe {
            (target_dx, target_dy) = a.garder((target_dx, target_dy));
        }
        self.glisser.applique = (target_dx, target_dy);

        // Chaque position devient son départ plus le déplacement **total** du geste : le geste
        // s'écrira en une seule translation, que le fichier rejoue au bit près (GLISSER-1).
        self.store
            .glisser_la_selection(&active_bid, (target_dx, target_dy));
        self.glisser.deplace = true;
        self.glisser.main = (wx, wy);
        // Le dépôt suit la main : dedans, le nœud prend la taille réduite ; il franchit la boîte,
        // il reprend sa taille vraie. Le contenu ne bouge pas (échelles figées).
        if self.store.k_fige.is_some()
            && self.store.deposer_la_selection_sous(&active_bid, (wx, wy))
        {
            self.reprendre_le_glisser((wx, wy));
        }
        self.glisser.depot = self.dossier_sous(screen_x, screen_y);
        // Ce qui a bougé — la sélection, ses flèches, les guides, le dossier où lâcher —, la
        // sonde le trouve en comparant l'image à la précédente (fiche 281).
        self.sonder();
    }

    /// **RANGER-2 — le dossier où lâcher range la sélection** : sous le pointeur, celui qu'un
    /// clic y prendrait (le même arbitre), s'il n'est pas emporté par elle.
    fn dossier_sous(&self, screen_x: f64, screen_y: f64) -> Option<String> {
        let (wx, wy) = screen_to_world(screen_x, screen_y, &self.store.viewport());
        self.pick_candidates_at(wx, wy)
            .into_iter()
            .find(|c| {
                c.owner == PickOwner::Folder && !self.store.selected_folder_ids.contains(&c.id)
            })
            .map(|c| c.id)
    }

    /// La boîte du dossier où lâcher rangera ce qu'on glisse, en unités monde (RANGER-2).
    pub(crate) fn boite_du_depot(&self) -> Option<Rect> {
        let id = self.glisser.depot.as_deref()?;
        glucose_core::arrow::node_rect(self.store.active_board()?, id)
    }

    /// **RANGER-2 — ce que la main lâche sur un dossier y entre**, dans le même geste que le
    /// déplacement : un seul `Ctrl+Z` défait les deux. Rien à dire de plus : la boîte du dossier
    /// l'annonçait pendant le glisser, et son badge compte ce qui est entré (le cliquet des toasts).
    /// Refusé — ce que la sélection ne permet pas —, ce qu'on a lâché reste où la main l'a posé.
    fn ranger_la_selection(&mut self, board: &str, dossier: &str) {
        let s = &self.store;
        let choisis: Vec<String> = s
            .selected_annotation_ids
            .iter()
            .chain(s.selected_image_ids.iter())
            .chain(s.selected_folder_ids.iter())
            .cloned()
            .collect();
        let ids: Vec<&str> = choisis.iter().map(String::as_str).collect();
        let _ = self.store.ranger_dans_un_dossier(board, dossier, &ids);
    }

    /// **Le glisser s'abandonne** : les nœuds reviennent à leur place, et l'annulation n'en
    /// garde rien — ce que fait `Échap`, et ce que fait un glisser qui part vers une autre
    /// fenêtre (fiche 51 § 2). Rend s'il y en avait un.
    pub(crate) fn abandonner_le_glisser(&mut self) -> bool {
        if !self.is_dragging_item {
            return false;
        }
        self.is_dragging_item = false;
        self.store.degeler_les_echelles();
        self.store.cancel_live_edit();
        self.glisser = Glisser::default();
        self.active_guides = SnapGuides::default();
        self.sonder();
        true
    }

    /// Termine la session de drag et nettoie les guides.
    pub fn finish_item_drag(&mut self) {
        if self.is_dragging_item {
            self.is_dragging_item = false;
            // Le dépôt : ce qu'on lâche change peut-être de membrane (MEMB-1) — dans le même
            // geste que le déplacement, qu'un seul `Ctrl+Z` défait.
            if self.glisser.applique != (0.0, 0.0) || self.glisser.deplace {
                let board = self.store.project.active_board_id.clone();
                if self.store.k_fige.is_some() {
                    self.store
                        .deposer_la_selection_sous(&board, self.glisser.main);
                } else {
                    self.store.rattacher_la_selection(&board);
                }
                // Ce qu'on lâche contre le bord gauche ou haut d'une membrane glisse dans sa marge ;
                // à droite et en bas, elle grandit pour le contenir et pousse (fiches 278, 315).
                self.store.cadrer_la_selection(&board);
                let laches: Vec<String> = (self.store.selected_image_ids.iter())
                    .chain(&self.store.selected_annotation_ids)
                    .cloned()
                    .collect();
                self.etirer_autour_de(&board, &laches, &mut Vec::new());
                // Le nœud lâché compte de nouveau dans l'étendue : les échelles se recalculent.
                self.store.degeler_les_echelles();
                // Une image lâchée dans une case du storyboard s'y ajuste — dans le même geste,
                // après les pas du glisser : défaire rend l'ajustement, puis le déplacement.
                let images = self.store.selected_image_ids.to_vec();
                self.store.ajuster_dans_les_cases(&board, &images);
                if let Some(dossier) = self.glisser.depot.take() {
                    self.ranger_la_selection(&board, &dossier);
                }
            }
            self.store.degeler_les_echelles();
            self.store.end_live_edit();
            self.glisser = Glisser::default();
            self.active_guides = SnapGuides::default();
        }
    }
}

#[cfg(test)]
mod axe_tests;
#[cfg(test)]
mod bug_121_tests;
#[cfg(test)]
mod ranger_tests;
#[cfg(test)]
mod tests;
