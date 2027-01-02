//! Le clic sur le canevas : ce qu'il vise, et le geste qu'il commence.
//!
//! Dans l'ordre : le pan (espace tenu, ou l'outil main), un outil de création, une poignée
//! de redimensionnement, puis **l'arbitre de clic** (PICK-1, `hit_priority`) qui dit quel nœud
//! est sous le curseur — et selon qu'il s'agit d'un premier clic ou d'un double, un glisser
//! commence, ou le nœud s'ouvre.

use crate::animation::fly_into_folder;
use crate::app::{GlucoseApp, LastClickInfo};
use crate::interactions::chrome::screen_size;
use crate::params::ScreenFrame;
use crate::ui::ActiveTool;
use glucose_core::hit_priority::{
    advance_on_release, pick_at_down, PickCandidate, PickKind, PickOptions, PickOwner,
};
use glucose_core::types::Annotation;

/// Au-delà de ce déplacement entre deux clics, en pixels **logiques**, ce n'est plus un
/// double-clic.
pub(crate) const DOUBLE_CLICK_SLOP_PX: f64 = 8.0;

/// La clé du vide dans le compte des clics : deux touchers sur le vide se suivent comme deux
/// clics sur un même nœud. Aucun identifiant de nœud n'est vide.
const LE_VIDE: &str = "";

impl GlucoseApp {
    /// **La densité de l'écran** : combien de pixels physiques font un pixel logique (DPI-1).
    pub(crate) fn densite(&self) -> f64 {
        f64::from(self.ui.scale())
    }

    /// **Le zoom que la main perçoit** : des pixels logiques par unité monde (DPI-1).
    ///
    /// C'est ce que le noyau reçoit pour viser : ses tolérances — la bande d'une flèche, la
    /// prise d'une poignée, l'aimant — sont des longueurs que l'œil et la main perçoivent. Le
    /// noyau ne sait rien des pixels physiques, et n'a pas à le savoir.
    pub(crate) fn zoom_logique(&self) -> f64 {
        self.store.viewport().scale / self.densite()
    }

    /// La tolérance d'une main qui tremble, en pixels de l'écran.
    pub(crate) fn tremblement(&self) -> f64 {
        DOUBLE_CLICK_SLOP_PX * self.densite()
    }

    /// Le clic a traversé toutes les couches de l'interface : il est pour le canevas.
    pub fn click_canvas(&mut self, screen: ScreenFrame) {
        let vp = self.store.viewport();
        let (wx, wy) = vp.vers_le_monde((self.mouse_pos.0, self.mouse_pos.1));
        // La fenêtre des liens ne se regarde qu'en s'y déplaçant et n'y prend qu'un nœud
        // (LIEN-3, fiche 102).
        if self.appuyer_dans_la_fenetre((wx, wy), false) {
            return;
        }
        if self.ui.active_tool == ActiveTool::Pan {
            self.is_panning = true;
            return;
        }

        if self.toucher_pour_choisir((wx, wy)) {
            return;
        }

        // Les poignées de coude passent avant le redimensionnement : elles appartiennent à
        // un objet déjà sélectionné, comme lui, et une flèche n'a pas de poignée de taille.
        // En écriture, l'appui dans le texte est au texte (EDIT-PRISE) : ses poignées ne se
        // prennent que du dehors.
        let au_texte = self.dans_le_texte_ecrit((wx, wy));
        // `Ctrl+Alt+Maj` sur une image règle son opacité (fiche 216), poignées comprises.
        if self.place_with_tool(wx, wy)
            || self.commencer_l_opacite(wx, wy)
            || (!au_texte && (self.begin_arrow_bend(wx, wy) || self.begin_resize_at(wx, wy)))
            || self.prendre_un_plus((wx, wy))
            || self.prendre_la_zone_choisie()
            || self.prendre_la_case_choisie()
            || self.prendre_la_poignee_du_storyboard()
        {
            return;
        }
        self.click_node_at(wx, wy, screen);
    }

    /// L'arbitre de clic désigne le nœud sous le curseur ; un double-clic l'ouvre, un simple le
    /// sélectionne et commence un glisser. Dans le vide, la sélection élastique commence.
    fn click_node_at(&mut self, wx: f64, wy: f64, screen: ScreenFrame) {
        // L'index doit refléter le document AVANT qu'on l'interroge : sans cela, un nœud créé
        // au clic précédent serait introuvable jusqu'à la frame suivante.
        self.renderer.sync_spatial_index(&self.store);

        // `Ctrl`+clic sur un lien l'ouvre, avant tout le reste : c'est le seul geste qui
        // vise le **contenu** d'une carte sans vouloir la prendre.
        if self.click_link_at(self.mouse_pos) {
            return;
        }
        // `Ctrl`+clic sur une flèche la suit, jusqu'à son autre bout (LIEN-2, fiche 102).
        if self.suivre_la_fleche_cliquee((wx, wy)) {
            return;
        }

        let Some(top) = self.pick_for_click(wx, wy) else {
            self.appuyer_dans_le_vide();
            return;
        };
        // L'étiquette d'un texte serré se touche : une page dans son sens (🐞 192 A).
        if self.toucher_l_etiquette(&top.id, (wx, wy)) {
            return;
        }

        let count = self.click_count_on(&top);
        self.last_click = Some(LastClickInfo {
            at_ms: self.now_ms(),
            pos: self.mouse_pos,
            id: top.id.clone(),
            count,
        });

        // Une carte déjà ouverte à la saisie reçoit le clic **dans son texte** : c'est là que
        // le curseur se pose, qu'un mot se prend et qu'une sélection s'étend au `Maj`. Le nœud,
        // lui, ne se resélectionne pas et ne se met pas à glisser — on écrit dedans.
        if self
            .editing_session
            .as_ref()
            .is_some_and(|s| s.ann_id == top.id)
            && self.click_text_at(self.mouse_pos, count, self.modifiers.shift_key())
        {
            self.pick_cycle = None;
            return;
        }

        // `Maj` ou `Ctrl` tenu : une sélection, jamais un glisser ni une ouverture (🐞 121).
        if self.appuyer_pour_choisir(Some(&top)) {
            return;
        }
        if count > 1 && self.open_node(&top, screen) {
            // La fiche 07 § 3.3 le dit : un double-clic réinitialise le cycle. On vient
            // d'ouvrir ce qu'on visait, on ne cherche plus ce qu'il y a dessous.
            self.pick_cycle = None;
            return;
        }

        if self.appuyer_dans_une_membrane(&top) {
            return;
        }
        // Cliquer ailleurs valide la saisie en cours. Le corps d'une membrane dont on écrit le
        // titre est ailleurs : un clic dans son nom a été pris plus haut, par le texte (fiche 188
        // § 4) — le reste porte le même identifiant, mais pas les mêmes lettres.
        if self
            .editing_session
            .as_ref()
            .is_some_and(|s| s.ann_id != top.id || top.owner == PickOwner::Membrane)
        {
            self.commit_editing();
        }
        self.select_node(&top);
        self.init_item_drag(wx, wy);
    }

    /// **L'appui dans le vide.** Le bandeau d'une zone de gabarit la prend ; ailleurs, le vide est
    /// au canevas (PRESET-1). Une case du storyboard passe au-dessus des zones : sa bande d'abord.
    fn appuyer_dans_le_vide(&mut self) {
        if self.prendre_la_bande() || self.prendre_le_bandeau() {
            return;
        }
        // `Maj` ou `Ctrl` : le rectangle ajoute ou retire, et la sélection reste (🐞 121).
        if self.appuyer_pour_choisir(None) {
            return;
        }
        self.commit_editing();
        self.store.clear_selection();
        // Le doigt, sur le vide, déplace le canevas ; la souris y trace un cadre (fiche 54).
        // Deux touchers rapprochés y ouvrent le menu : la main n'a pas de clic droit (fiche 56).
        if self.au_doigt() {
            let rang = self.click_count_at(LE_VIDE);
            self.remember_click(LE_VIDE.to_string(), rang);
            if rang == 2 {
                self.ouvrir_le_menu_au_doigt();
            } else {
                self.is_panning = true;
            }
        } else {
            self.start_selection_box(self.mouse_pos.0, self.mouse_pos.1);
        }
    }

    /// Le nœud que ce clic désigne — **cycle de profondeur compris** (PICK-1, fiche 07 § 3.3).
    ///
    /// Le premier clic prend le sommet de la pile. Un re-clic au même endroit, moins de
    /// 2,5 s plus tard et après la fenêtre du double-clic, vise le même nœud : c'est au
    /// **relâchement** que le cycle descend d'un cran ([`Self::advance_pick_cycle`]), afin de
    /// ne jamais gêner un glisser.
    fn pick_for_click(&mut self, wx: f64, wy: f64) -> Option<PickCandidate> {
        if let Some(texte) = self.le_texte_ecrit_sous((wx, wy)) {
            self.pick_cycle = None;
            return Some(texte);
        }
        let candidates = self.pick_candidates_at(wx, wy);
        // Le cycle compare deux clics en pixels logiques, comme son rayon (DPI-1).
        let densite = self.densite();
        let (picked, cycle) = pick_at_down(
            &candidates,
            self.pick_cycle.as_ref(),
            self.mouse_pos.0 / densite,
            self.mouse_pos.1 / densite,
            self.now_ms(),
            PickOptions {
                alt: self.modifiers.alt_key(),
                // Ajouter ou retirer n'est pas explorer la pile : on choisit ce qu'on voit, on
                // ne cherche pas ce qu'il y a derrière (🐞 121 : `Ctrl` retire).
                multi: self.modifiers.shift_key() || self.modifiers.control_key(),
            },
        );
        self.pick_cycle = cycle;
        picked
    }

    /// **EDIT-PRISE — en écriture, l'appui dans le texte qu'on écrit est au texte** (demande du
    /// 23/11 : *« parfois on ne peut pas sélectionner à la souris une partie du
    /// texte, car… ça quitte le bloc texte carrément »*). Une poignée de son bord (24 px de prise,
    /// la première et la dernière ligne d'un petit texte dedans) et une flèche qui passe dessus
    /// (rang 20 contre 40) prenaient l'appui avant lui : le glisser redimensionnait, ou validait la
    /// saisie et emportait la flèche. Dans la boîte que le texte montre, rien ne passe devant lui ;
    /// ses poignées se prennent par leur moitié du dehors (tldraw les cache pendant l'écriture).
    pub(crate) fn dans_le_texte_ecrit(&self, point: (f64, f64)) -> bool {
        let Some(s) = self.editing_session.as_ref() else {
            return false;
        };
        // Sa boîte est vraie ; dans une minimisée, la main vise là où il se dessine (fiche 278).
        let (wx, wy) = self.renderer.reduites.sous(&s.ann_id, point);
        self.boite_du_texte_ecrit()
            .is_some_and(|b| b.contains_point(glucose_core::geometry::Point::new(wx, wy)))
    }

    /// **La boîte que montre ce qu'on écrit** : celle d'un texte, qui grandit pendant la frappe
    /// (posée par le rendu à chaque image) ; celle d'un post-it, qui ne grandit pas. Sans le
    /// post-it, appuyer sur sa première lettre prenait la poignée de son bord, et le glisser le
    /// rétrécissait au lieu de choisir des mots (vu au pilote le 30/11, bulle 29).
    fn boite_du_texte_ecrit(&self) -> Option<glucose_core::geometry::Rect> {
        let s = self.editing_session.as_ref()?;
        match &self.renderer.boite_vivante {
            Some((id, boite)) if *id == s.ann_id => Some(*boite),
            _ => (self.store.active_board()?.annotation(&s.ann_id))
                .filter(|a| matches!(a, Annotation::Sticky { .. }))
                .and_then(Annotation::rect),
        }
    }

    /// **Le texte qu'on écrit**, si l'appui tombe dans la boîte qu'il montre (EDIT-PRISE) : posé
    /// d'office, car l'arbitre ne connaît que la boîte du document — un texte qui grandit pendant
    /// qu'on l'écrit dépasse de la sienne.
    fn le_texte_ecrit_sous(&self, point: (f64, f64)) -> Option<PickCandidate> {
        use glucose_core::hit_priority::{PickKind, PICK_RANK_TEXT};
        let s = self.editing_session.as_ref()?;
        let boite = self.boite_du_texte_ecrit()?;
        self.dans_le_texte_ecrit(point).then(|| PickCandidate {
            owner: PickOwner::Annotation,
            id: s.ann_id.clone(),
            kind: PickKind::Text,
            rank: PICK_RANK_TEXT,
            z: 0,
            corner: None,
            dist: 0.0,
            area: boite.area(),
        })
    }

    /// Le relâchement d'un clic qui n'a rien déplacé fait descendre le cycle d'un cran.
    ///
    /// Rien ne se passe au premier clic d'une série : `advance_on_release` ne descend que si
    /// le clic précédent avait armé la répétition. Arrivé au fond de la pile, il en recommence
    /// le sommet (PICK-2) : un texte n'est plus un terminus, puisque le double-clic qui l'ouvre
    /// est plus rapide que le re-clic qui descend.
    pub fn advance_pick_cycle(&mut self) {
        if self.pick_cycle.is_none() {
            return;
        }
        let vp = self.store.viewport();
        let (wx, wy) = vp.vers_le_monde((self.mouse_pos.0, self.mouse_pos.1));
        let candidates = self.pick_candidates_at(wx, wy);
        let (picked, cycle) =
            advance_on_release(&candidates, self.pick_cycle.as_ref(), self.now_ms());
        self.pick_cycle = cycle;
        // Le relâchement qui l'appelle demande la sonde : elle repeint ce que le choix change.
        if let Some(next) = picked {
            self.select_node(&next);
        }
    }

    /// Les millisecondes écoulées depuis l'origine du temps des clics.
    pub fn now_ms(&self) -> i64 {
        i64::try_from(self.click_epoch.elapsed().as_millis()).unwrap_or(i64::MAX)
    }

    /// Le rang de ce clic dans une série rapprochée : 1 s'il ouvre la série, 2 pour un
    /// double-clic, 3 pour un triple.
    ///
    /// Même nœud, moins de `DBLCLICK_MS` depuis le précédent, et le curseur n'a presque pas
    /// bougé — les trois mêmes conditions qu'avant, mais **comptées** au lieu d'être réduites
    /// à un booléen : c'est ce qui permet au triple-clic d'exister.
    fn click_count_on(&self, top: &PickCandidate) -> u32 {
        self.click_count_at(&top.id)
    }

    /// Ce qu'un double-clic ouvre : un dossier, en y plongeant ; une annotation à texte, en
    /// édition. Rend `false` si le nœud n'a rien à ouvrir.
    fn open_node(&mut self, top: &PickCandidate, screen: ScreenFrame) -> bool {
        if top.owner == PickOwner::Folder {
            self.plonger_dans(&top.id, screen_size(screen));
            return true;
        }
        // Un nœud né d'un fichier mène à ce fichier — c'est ce que son lanceur promet, et
        // c'est plus utile que d'éditer un nom de fichier sur place.
        if self.reveal_launcher_target(&top.id) {
            return true;
        }
        // Une page web posée en photo s'ouvre dans le navigateur (fiche 75).
        if top.owner == PickOwner::Image && self.ouvrir_la_page_d_une_photo(&top.id) {
            return true;
        }
        // **Le vide d'une membrane y fait entrer** (FOCUS-2, demande du 07/12) : son titre se
        // modifie toujours d'un double-clic sur le titre (son bord, `MembraneEdge`) ; le vide le
        // faisait aussi, un doublon. Entrer reste un geste choisi — jamais au zoom (le 8/11).
        if top.kind == PickKind::MembraneBody {
            self.entrer_dans(&top.id);
            return true;
        }
        let Some(text) = self.editable_text_of(&top.id) else {
            return false;
        };
        // Une **étiquette de flèche** s'ouvre le curseur à la fin, et non sur le mot visé :
        // viser un mot demande la mise en page d'une carte, et une flèche n'a pas de boîte.
        // Le geste reste juste : on double-clique une flèche pour écrire ce qu'elle dit,
        // presque toujours sur une étiquette encore vide.
        if top.owner == PickOwner::Arrow {
            self.start_text_edit(top.id.clone(), text);
            return true;
        }
        // Ouvrir une carte au double-clic sélectionne le mot visé : c'est ce que fait un
        // traitement de texte, et c'est ce qui permet de remplacer un mot d'un seul geste.
        let selection = self.selection_opening_at(&top.id, &text, self.mouse_pos);
        self.start_text_edit_at(top.id.clone(), text, selection);
        true
    }

    /// **Entre dans ce dossier** : la caméra plonge, et la bascule attend l'arrivée. S'il a disparu
    /// entre-temps, on entre sans cérémonie plutôt que de ne rien faire.
    pub(crate) fn plonger_dans(
        &mut self,
        dossier: &str,
        ecran: glucose_core::membrane_focus::ScreenSize,
    ) {
        if !fly_into_folder(&self.store, &mut self.animator, dossier, ecran) {
            drop(self.store.try_enter_folder(dossier));
        }
    }

    /// Le texte qu'une annotation offre à l'édition — `None` si l'identifiant est inconnu.
    pub(crate) fn editable_text_of(&self, id: &str) -> Option<String> {
        let board = self.store.active_board()?;
        let ann = board.annotations.iter().find(|a| a.id() == id)?;
        match ann {
            Annotation::Text { text, .. } | Annotation::Sticky { text, .. } => Some(text.clone()),
            Annotation::Membrane { text, .. } | Annotation::Arrow { text, .. } => {
                Some(text.clone().unwrap_or_default())
            }
        }
    }

    pub(crate) fn select_node(&mut self, top: &PickCandidate) {
        self.choisir_le_noeud(top, self.modifiers.shift_key());
    }

    /// Choisit ce nœud — en plus de la sélection si `ajoute`, sinon à sa place.
    pub(crate) fn choisir_le_noeud(&mut self, top: &PickCandidate, ajoute: bool) {
        // **SEL-MULTI-1 -- presser sur un element deja selectionne ne reduit pas la
        // selection.**
        //
        // `select_image(id, false)` commence par `clear_selection()`. Selectionner douze
        // images puis presser sur l'une d'elles pour les deplacer ramenait donc la selection
        // a UNE avant meme que le glissement ne demarre : `init_item_drag` n'en voyait plus
        // qu'une, et on ne pouvait deplacer les images qu'une par une.
        //
        // La reduction n'est pas supprimee, elle est **differee** : un clic simple sur un
        // membre de la selection doit toujours ramener la selection a lui seul, sinon on ne
        // pourrait plus en sortir sans passer par le vide. Les deux gestes commencent par la
        // meme pression et ne se distinguent qu'a la fin, donc c'est le relachement qui
        // tranche (voir `trancher_la_selection_au_relache`). Ajouter un membre ne change rien :
        // `Maj` ajoute toujours, jamais il ne retire (🐞 121 ; c'est `Ctrl` qui retire).
        if self.est_deja_selectionne(top) {
            self.au_relache = (!ajoute).then(|| top.id.clone());
            return;
        }
        self.au_relache = None;
        match top.owner {
            PickOwner::Image => self.store.select_image(top.id.clone(), ajoute),
            PickOwner::Annotation | PickOwner::Membrane | PickOwner::Arrow => {
                self.store.select_annotation(top.id.clone(), ajoute);
            }
            PickOwner::Folder => self.store.select_folder(top.id.clone(), ajoute),
            // Les poignées du groupe sont la sélection elle-même : rien à choisir.
            PickOwner::Groupe => {}
        }
    }

    /// Ce noeud fait-il deja partie de la selection ?
    pub(crate) fn est_deja_selectionne(&self, top: &PickCandidate) -> bool {
        match top.owner {
            PickOwner::Image => self.store.selected_image_ids.contains(&top.id),
            PickOwner::Annotation | PickOwner::Membrane | PickOwner::Arrow => {
                self.store.selected_annotation_ids.contains(&top.id)
            }
            PickOwner::Folder => self.store.selected_folder_ids.contains(&top.id),
            PickOwner::Groupe => true,
        }
    }

    /// **Quand le geste n'était qu'un clic sur un membre de la sélection** : la ramène à lui
    /// seul (retirer un membre, c'est `Ctrl`+clic : 🐞 121).
    ///
    /// Appelee au relachement, et seulement si rien n'a bouge : un glissement garde la
    /// selection entiere, un clic la reduit. Le cycle de profondeur a deja eu sa chance juste
    /// avant, et s'il a designe un autre noeud il a efface cette demande en le selectionnant.
    pub(crate) fn trancher_la_selection_au_relache(&mut self) {
        let Some(id) = self.au_relache.take() else {
            return;
        };
        if self.store.selected_image_ids.contains(&id) {
            self.store.clear_selection();
            self.store.select_image(id, false);
        } else if self.store.selected_annotation_ids.contains(&id) {
            self.store.clear_selection();
            self.store.select_annotation(id, false);
        } else if self.store.selected_folder_ids.contains(&id) {
            self.store.clear_selection();
            self.store.select_folder(id, false);
        }
        // Le relâchement qui l'appelle demande la sonde : elle repeint ce que le choix change.
    }
}

#[cfg(test)]
mod edit_prise_tests;
#[cfg(test)]
mod tests;
