//! La souris : chaque événement est traduit en une question posée à une couche, du haut vers
//! le bas — jamais en logique.
//!
//! # Les preneurs
//!
//! Un clic gauche traverse les couches de l'écran dans l'ordre où elles se superposent : la
//! plongée en cours, le fil d'Ariane, la chrome (barre d'outils, onglets, minimap), les
//! panneaux du dock, et enfin le canevas. Chaque couche est un **preneur** — une fonction qui
//! rend `true` si le clic était pour elle — et le premier qui le prend arrête la descente.
//!
//! Le gestionnaire d'événement ne contient aucune logique : il connaît l'ordre des couches. Ce que chaque couche fait du clic est dans
//! son module : [`chrome`](super::chrome), [`panels`](super::panels), [`pick`](super::pick).
//!
//! Le gestionnaire précédent faisait 471 lignes sur sept niveaux : c'était `window_event`
//! qui avait changé d'adresse, et chaque geste nouveau s'y entassait faute d'un endroit où aller.

use crate::app::GlucoseApp;
use crate::params::{Pointer, ScreenFrame};
use crate::ui::toast::{Bouton, Trouve};
use winit::dpi::PhysicalPosition;
use winit::event::MouseButton;

/// **Les boutons de la souris enfoncés, pour Glucose** — ce que ses appuis et ses
/// relâchements lui ont dit, qui peut différer de la main : un relâchement se perd (hors de
/// la fenêtre, avalé par la frise).
#[derive(Debug, Default)]
pub struct Boutons {
    /// Le gauche : un appui qui le trouve déjà enfoncé rattrape d'abord le relâchement perdu
    /// (`handle_mouse_down`).
    pub gauche: bool,
    pub droit_ou_milieu: bool,
    /// Où le clic droit s'est enfoncé, tant qu'il l'est : **au relâchement**, la seule
    /// différence entre déplacer la vue et demander le menu contextuel est que le curseur a
    /// bougé, ou non.
    pub droit_appuye_a: Option<(f64, f64)>,
    /// **Le dernier mouvement de la main, pas encore lu** : pendant un
    /// redimensionnement, les mouvements d'une image se regroupent en un — le travail suit la
    /// cadence de l'écran, pas celle de la souris.
    pub mouvement_en_attente: Option<(f64, f64)>,
    /// Ce qu'un Mac dit autrement (MAC-1).
    pub mac: crate::app::touches::mac::Porte,
}

impl GlucoseApp {
    /// La position du curseur, en unités logiques d'écran.
    pub fn pointer(&self) -> Pointer {
        Pointer {
            x: self.mouse_pos.0 as f32,
            y: self.mouse_pos.1 as f32,
        }
    }

    /// Le cadre de la fenêtre tel que les couches le lisent.
    pub fn screen_frame(&self, screen_w: f32, screen_h: f32) -> ScreenFrame {
        ScreenFrame {
            width: screen_w,
            height: screen_h,
            header_h: self.ui.header_height(),
            scale: self.ui.scale_factor,
        }
    }

    /// Mouvement continu de la souris : il nourrit le geste en cours, s'il y en a un.
    pub fn handle_cursor_moved(&mut self, position: PhysicalPosition<f64>) {
        let prev_pos = self.mouse_pos;
        self.mouse_pos = (position.x, position.y);
        self.curseur.vu = true;
        self.curseur.leve = false;
        self.noter_la_main(self.un_doigt_est_pose());
        // Une question ou un menu ouverts allument la réponse sous la main : la sonde de la
        // chrome dit si elle a changé, et ne repeint qu'elle. Rien ne le demandait
        // quand un bouton était tenu — le singe l'a trouvé : la réponse restait éteinte.
        if self.ui.question.is_some() || self.ui.context_menu_at.is_some() {
            self.sonder();
        }
        self.survoler_les_languettes(prev_pos);
        let dx = position.x - prev_pos.0;
        let dy = position.y - prev_pos.1;

        if self.suivre_ce_qui_est_tenu(position) {
            return;
        }
        // La roue de couleur tenue suit la main (ROUE-1).
        if self.glisser_la_roue((position.x as f32, position.y as f32)) {
            return;
        }
        // La pipette armée montre ce qu'elle prendrait (PIPETTE-2).
        self.viser_a_la_pipette((position.x as f32, position.y as f32));
        // Une poignée ou la fenêtre de la frise chronologique, tenue (FRISE-1).
        if self.glisser_la_frise(position.x as f32) {
            return;
        }

        if self.glisser_le_tiroir((position.x as f32, position.y as f32)) {
            return;
        }

        // Le choix d'un passage dans l'éditeur d'ancres (FLECHE-4).
        if self.glisser_l_ancrage() {
            return;
        }
        // Un glisser de sélection de texte passe avant tous les autres : tant qu'il dure, la
        // souris écrit dans une carte et ne déplace ni nœud ni caméra.
        if self.drag_text_to(self.mouse_pos) {
            self.update_cursor();
            return;
        }

        if self.is_panning {
            self.handle_pan_move(dx, dy);
        } else if self.draw_session.is_some() {
            // Un objet qui naît sous la main suit le curseur (DRAW-1). Il passe avant le
            // redimensionnement et le glisser : ces deux-là agissent sur ce qui existait
            // déjà, celui-ci sur ce qui vient d'apparaître sous le doigt.
            let vp = self.store.viewport();
            let (wx, wy) = vp.vers_le_monde((position.x, position.y));
            self.update_draw(wx, wy);
        } else if self.bend_session.is_some() {
            // Un coude tenu suit la main (ARROW-3). Ce câblage n'avait jamais existé : le coude
            // naissait à l'appui et restait au milieu du tronçon — « il est là, mais on ne
            // peut rien en faire » (essai du 26/09).
            let vp = self.store.viewport();
            let (wx, wy) = vp.vers_le_monde((position.x, position.y));
            self.update_bend(wx, wy);
        } else if self.resize_session.is_some() {
            self.handle_resize_move(position.x, position.y);
        } else if self.glisser.opacite.is_some() {
            self.glisser_l_opacite(position.x);
        } else if self.is_dragging_item && self.part_ailleurs(position) {
            // Les nœuds tenus partent vers une autre fenêtre : au bord, ou
            // dès que `Ctrl` est pressé en route.
            self.emporter_hors_de_la_fenetre((position.x, position.y));
        } else if self.is_dragging_item {
            self.handle_item_drag_move(position.x, position.y);
        } else if self.selection_box.is_some() {
            self.update_selection_box(position.x, position.y);
            self.sonder();
        } else {
            self.suivre_la_main_libre(position.y, prev_pos.1);
        }

        self.update_cursor();
    }

    /// La main bouge sans rien tenir : ce qu'elle survole, ce qu'elle annonce (`y` et `y_avant`,
    /// en pixels : la bande ne se suit que si la main y est, ou en sort).
    fn suivre_la_main_libre(&mut self, y: f64, y_avant: f64) {
        let bande = f64::from(self.ui.header_height());
        if y < bande || y_avant < bande {
            self.suivre_le_survol_de_la_bande();
            self.suivre_le_nom_du_bouton();
        }
        self.suivre_la_rangee();
        self.suivre_le_survol();
        self.suivre_le_noeud_pressenti();
        self.suivre_le_fantome();
        self.suivre_le_gabarit();
        self.suivre_la_grille_armee();
    }

    /// **La bande ne se redessine que quand le survol change** : d'un bouton à un autre, d'un
    /// onglet à un autre, ou hors de la bande.
    ///
    /// Elle se redessinait à chaque mouvement du pointeur au-dessus d'elle — l'image entière,
    /// pour des pixels identiques tant qu'il restait sur le même bouton. Et elle ne se
    /// redessinait pas quand il la quittait, si bien qu'un bouton restait éclairé sous un
    /// pointeur parti.
    fn suivre_le_survol_de_la_bande(&mut self) {
        let survol = crate::ui::bande::survol_de_la_bande(
            &self.store,
            &self.ui,
            &self.renderer.typography,
            self.taille_de_la_fenetre().0,
            self.pointer(),
        );
        if survol != self.ui.survol {
            self.ui.survol = survol;
            self.sonder();
        }
    }

    /// Le curseur tient la minimap : la destination du vol le suit.
    fn suivre_la_minimap(&mut self, position: PhysicalPosition<f64>) {
        let Some(fenetre) = &self.window else {
            return;
        };
        let taille = fenetre.inner_size();
        let (w, h) = (taille.width as f32, taille.height as f32);
        let echelle = crate::theme::clamp_ui_scale(self.ui.scale());
        let Some(monde) = crate::ui::point_minimap(
            &self.store,
            position.x as f32,
            position.y as f32,
            (w, h),
            (echelle, self.ui.ecran_visible((w, h))),
        ) else {
            // Sorti de la minimap en glissant : la derniere destination reste la bonne, et
            // le vol l'atteint. Relacher le bouton est ce qui termine le geste, pas le bord.
            return;
        };
        let ecran = glucose_core::membrane_focus::ScreenSize {
            width: f64::from(w),
            height: f64::from(h),
        };
        self.viser_par_la_minimap(monde, ecran, f64::from(self.ui.header_height()));
    }

    /// **Ce que la main tient hors du canevas** suit le curseur, et rien d'autre ne bouge : la
    /// fenêtre en mode référence, la minimap, un onglet, la réglette de la Time Machine. Rend
    /// `true` si l'un d'eux a pris le mouvement.
    fn suivre_ce_qui_est_tenu(&mut self, position: PhysicalPosition<f64>) -> bool {
        // La fenêtre tenue au bouton droit, en mode référence.
        if self.deplacer_la_fenetre() {
            return true;
        }
        // La minimap tenue : le curseur ne désigne rien d'autre qu'une destination.
        if self.minimap_tenue {
            self.suivre_la_minimap(position);
            return true;
        }
        // Le bord de la bande des rideaux tenu : la part suit la main.
        if self.ui.bande_tenue {
            self.suivre_la_bande(position.x as f32);
            return true;
        }
        // Un onglet tenu : il glisse vers sa nouvelle place (BOARDS-1).
        if self.suivre_l_onglet_tenu() {
            return true;
        }
        // Une zone de gabarit tenue, une case du storyboard tenue, un rectangle qu'on trace :
        // ils suivent la main (PRESET-1, STORYBOARD-1, TRACE-1).
        if self.suivre_la_zone_tenue() || self.suivre_la_case_tenue() || self.suivre_le_trace() {
            return true;
        }
        // Un champ de nombre tenu : sa valeur suit la main (CHAMP-1).
        if self.glisser_le_champ(position.x as f32) {
            return true;
        }
        // La réglette de la Time Machine tenue : le passé suit le curseur.
        if self.dock_manager.temps.glisse {
            self.glisser_la_reglette(position.x as f32);
            return true;
        }
        false
    }

    /// **Les nœuds tenus partent-ils vers une autre fenêtre ?** Quand la main sort de celle-ci —
    /// la souris tenue continue d'être suivie au-delà de ses bords ; en deçà, la bande du bord fait
    /// défiler le canevas (DEFILE-1) —, ou dès que `Ctrl` est pressé **pendant** le
    /// glisser (Q10) : une fenêtre posée par-dessus Glucose, Discord ou un
    /// navigateur, ne se rejoint pas en sortant de la sienne, ni un Glucose en plein écran. `Ctrl`
    /// tenu **à l'appui** ne glisse plus rien : il retire de la sélection ; on
    /// n'arrive donc ici avec lui que s'il est venu en route, comme `Maj` y donne l'axe. Alt n'est
    /// pas pris : KDE déplace ses fenêtres par Alt+glisser, Glucose ne recevrait pas le geste (et
    /// GNOME, niri, par la touche du logo — d'où `Ctrl`, que nul bureau ne prend).
    ///
    /// Seulement là où un glisser sait partir vers une autre fenêtre — Windows, et Wayland par
    /// son pont ; ailleurs, les nœuds continuent de suivre la main. Et seulement
    /// avec une vraie fenêtre : sans elle, il n'y a nulle part d'où partir.
    fn part_ailleurs(&self, position: PhysicalPosition<f64>) -> bool {
        let (largeur, hauteur) = self.taille_de_la_fenetre();
        let dehors = position.x < 0.0
            || position.y < 0.0
            || position.x >= f64::from(largeur)
            || position.y >= f64::from(hauteur);
        crate::plateforme::sait_glisser_dehors()
            && self.window.is_some()
            && (dehors || self.modifiers.control_key())
    }

    /// Un message à lire tombe au premier appui ; appuyer sur lui le ferme, ou touche son bouton, et l'appui ne va pas plus
    /// loin : rend `true`.
    fn appuyer_sur_le_message(&mut self, ecran: (f32, f32)) -> bool {
        let p = self.pointer();
        let trouve = (self.ui).un_geste(
            Some(((p.x, p.y), ecran)),
            &self.store,
            &self.renderer.typography,
        );
        let Some(trouve) = trouve else {
            return false;
        };
        self.sonder();
        if trouve == Trouve::Ailleurs {
            return false;
        }
        // Le doigt qui l'a touché n'appuie sur rien d'autre, même s'il reste.
        self.toucher.appui = None;
        if let Trouve::Bouton(bouton) = trouve {
            use crate::commandes::Commande as C;
            match bouton {
                Bouton::Revenir => _ = self.executer(C::DefaireLeRangement),
                Bouton::Remettre => _ = self.executer(C::Enregistrer),
                Bouton::Annuler => self.annuler_la_suppression(),
            }
        }
        true
    }

    /// Enfoncement d'un bouton de la souris.
    pub fn handle_mouse_down(&mut self, button: MouseButton, screen_w: f32, screen_h: f32) {
        self.taire_le_nom_du_bouton();
        self.recueillir_le_clavier();
        if self.appuyer_sur_le_message((screen_w, screen_h)) || self.appuyer_sur_coller() {
            return;
        }
        // La lecture prend toute la main.
        if self.bouton_pendant_la_lecture(button) {
            return;
        }
        // Un onglet qu'on renomme se valide dès qu'on clique ailleurs que dans son champ — le
        // champ de Glucose Tauri validait en perdant le focus.
        if self.ui.onglets.renomme.is_some() && !self.clic_dans_le_champ_de_l_onglet() {
            self.valider_le_renommage();
        }
        // De même, le champ de nombre qu'on tape (CHAMP-1) ; et le champ de la discussion rend le
        // clavier — un clic dans ce champ le lui redonne.
        self.valider_le_champ_quitte(self.screen_frame(screen_w, screen_h));
        self.dock_manager.discussion.tape = false;
        // Une question posée ne répond qu'au bouton gauche : un clic droit derrière son voile
        // ouvrirait un menu, et une autre question à sa place (POPUP-1). Sur une rangée, il la tient, comme le doigt.
        if self.ui.question.is_some() && button != MouseButton::Left {
            if button == MouseButton::Right {
                self.clic_droit_sur_la_question();
            }
            return;
        }
        match button {
            MouseButton::Right | MouseButton::Middle => {
                self.boutons.droit_ou_milieu = true;
                // En mode référence, le bouton droit déplace la fenêtre, comme dans PureRef.
                self.is_panning =
                    button == MouseButton::Middle || !self.commencer_a_deplacer_la_fenetre();
                // Un menu ouvert se referme au premier clic, où qu'il soit.
                self.ui.context_menu_at = None;
                if button == MouseButton::Right {
                    self.boutons.droit_appuye_a = Some(self.mouse_pos);
                } else {
                    // Le clic du milieu sur un nœud de la fenêtre des liens la refait autour de
                    // lui ; le glisser y déplace la vue, comme partout.
                    let vue = self.store.viewport();
                    let (x, y) = (self.mouse_pos.0, self.mouse_pos.1);
                    self.appuyer_dans_la_fenetre(vue.vers_le_monde((x, y)), true);
                }
            }
            MouseButton::Left => {
                // Un appui gauche alors que le précédent n'a jamais été relâché — un
                // relâchement perdu hors de la fenêtre, deux dispositifs de pointage : le
                // relâchement manqué d'abord. Sans lui, le geste en cours restait ouvert, une
                // flèche à moitié tracée et chaque geste suivant pris dedans
                // (trouvé par le singe).
                if self.boutons.gauche {
                    self.handle_mouse_up(MouseButton::Left);
                }
                self.boutons.gauche = true;
                self.handle_left_down(self.screen_frame(screen_w, screen_h));
                // Un champ encore ouvert après l'appui ressort le clavier, que le geste retour a
                // pu rentrer.
                self.redemander_pour_un_champ();
            }
            _ => return,
        }
        self.update_cursor();
        // Ce que l'appui a changé — une sélection, une poignée, un panneau, un tracé qui commence
        // —, la sonde le trouve en comparant l'image à la précédente : il salissait
        // tout l'écran, quoi qu'il change.
        self.sonder();
    }

    /// Le clic gauche descend les couches ; la première qui le prend l'arrête.
    fn handle_left_down(&mut self, screen: ScreenFrame) {
        let pointer = self.pointer();
        if self.cliquer_la_question(pointer, screen) || self.click_context_menu(pointer, screen) {
            return;
        }
        let taken = self.click_roue(pointer, screen)
            || self.click_ancrage(pointer)
            || self.click_skips_flight()
            || self.redimensionner_par_le_bord()
            || self.deplacer_la_fenetre_avec_alt()
            || self.cliquer_le_cadre(pointer)
            // « ZEN · F11 », la seule interface du mode zen (ZEN-1).
            || self.click_zen(pointer, screen)
            || !self.ui.sans_interface() && self.click_l_interface(pointer, screen)
            // Un gabarit qui suit le curseur se pose au premier clic sur le canevas
            // (PRESET-1) ; la grille du storyboard, une membrane, un dossier commencent un
            // tracé, que le relâchement pose (TRACE-1).
            // Le canevas du passé se regarde, se choisit et se copie : rien ne s'y change.
            || self.choisir_dans_le_passe()
            || self.cliquer_les_reponses(pointer)
            || self.cliquer_une_marque(pointer)
            || self.poser_le_gabarit_arme()
            || self.commencer_un_trace();
        if taken {
            // Un clic hors du canevas — l'interface, un outil — ferme la fenêtre des liens : elle
            // est passagère (LIEN-3).
            self.fermer_la_fenetre_des_liens();
        } else {
            self.click_canvas(screen);
        }
    }

    /// L'interface : ce que le mode référence retire, et dont les clics partent avec elle.
    fn click_l_interface(&mut self, pointer: Pointer, screen: ScreenFrame) -> bool {
        self.click_la_neuve(pointer, screen)
            || self.click_l_allumage(pointer)
            || self.click_breadcrumb(pointer, screen)
            || !self.ui.au_passe && self.click_les_barres(pointer, screen)
            || self.click_frise(pointer, screen)
            || self.click_chrome(pointer, screen)
            || self.click_dock(pointer, screen)
    }

    /// Les barres d'une sélection : elles changent le document, et n'existent pas devant le passé.
    fn click_les_barres(&mut self, pointer: Pointer, screen: ScreenFrame) -> bool {
        self.click_barre_de_couleur(pointer, screen)
            || self.click_choix_de_page(pointer, screen)
            || self.click_options_de_fleche(pointer, screen)
            || self.click_action_bar(pointer, screen)
    }

    /// Un clic pendant une plongée l'abrège : on arrive tout de suite. Le clic est consommé —
    /// le viser dans le tableau d'arrivée, à une position qui n'a rien à voir avec celle
    /// qu'on visait au départ, serait pire que de l'ignorer.
    fn click_skips_flight(&mut self) -> bool {
        self.animator.skip(&mut self.store)
    }

    /// Relâchement d'un bouton de souris : le geste en cours se termine.
    pub fn handle_mouse_up(&mut self, button: MouseButton) {
        // La main est là où elle s'est arrêtée : le dernier mouvement regroupé se lit avant de lâcher.
        self.vider_le_mouvement();
        match button {
            MouseButton::Right | MouseButton::Middle => {
                self.boutons.droit_ou_milieu = false;
                self.is_panning = false;
                if button == MouseButton::Middle && self.relacher_dans_la_fenetre(true) {
                    self.update_cursor();
                    self.sonder();
                    return;
                }
                // Le geste se termine, même sous une question ; le menu, lui, n'y paraît pas.
                if button == MouseButton::Right
                    && !self.finir_de_deplacer_la_fenetre()
                    && self.ui.question.is_none()
                {
                    self.open_context_menu_if_still();
                }
            }
            MouseButton::Left => {
                self.boutons.gauche = false;
                if self.relacher_la_question()
                    || self.relacher_la_roue()
                    || self.relacher_la_frise()
                    || self.lacher_l_onglet()
                    || self.lacher_l_ancrage()
                    || self.lacher_le_champ()
                {
                    return;
                }
                self.minimap_tenue = false;
                self.relacher_la_bande();
                // Un appui dans la fenêtre des liens, relâché sans bouger, y mène (LIEN-3).
                self.relacher_dans_la_fenetre(false);
                self.dock_manager.temps.glisse = false;
                if self.lacher_le_tiroir().is_some() {
                    self.sonder();
                    return;
                }
                if !self.boutons.droit_ou_milieu {
                    self.is_panning = false;
                }
                // Le tracé se referme ici, et nulle part ailleurs : c'est le relâchement qui
                // dit si le geste était un clic ou un glisser (DRAW-1).
                self.finish_draw();
                self.finir_le_trace();
                self.end_text_drag();
                // Le cycle descend avant que le glisser ne s'efface : c'est ce qui a bougé,
                // pas la distance parcourue par le curseur, qui dit si on déplaçait un nœud
                // ou si on cherchait celui du dessous.
                if self.glisser.applique == (0.0, 0.0) && !self.toucher.parti {
                    // ▶ ou le son d'une vidéo (VIDEO-1) : le clic la sélectionne aussi.
                    self.toucher_une_video();
                    self.advance_pick_cycle();
                    // SEL-MULTI-1 : rien n'a bouge, donc c'etait un clic -- la selection se
                    // ramene a l'element presse. Un glissement, lui, la garde entiere.
                    self.trancher_la_selection_au_relache();
                } else {
                    self.au_relache = None;
                }
                self.finish_bend();
                self.finish_resize();
                self.lacher_l_opacite();
                self.lacher_la_zone();
                self.lacher_la_case();
                self.finish_item_drag();
                self.finish_selection_box();
            }
            _ => return,
        }
        self.update_cursor();
        // Comme l'appui : la sonde trouve ce que le relâchement a changé.
        self.sonder();
    }
}

#[cfg(test)]
mod arret_a_l_interface_tests;
#[cfg(test)]
mod tests;
