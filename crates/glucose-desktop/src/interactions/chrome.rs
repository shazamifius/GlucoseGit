//! Les clics sur la chrome : le fil d'Ariane, la barre d'outils, les onglets, la minimap.
//!
//! La chrome dit ce qui a été cliqué — un [`UiAction`] — et ce module dit ce que ça fait.
//! La géométrie, elle, n'est calculée qu'une fois, par le même code qui dessine (loi L4) :
//! c'est [`handle_ui_click`] qui la lit.

use crate::animation::fly_out_to_depth;
use crate::app::GlucoseApp;
use crate::dock::TabId;
use crate::interactions::temps::vu;
use crate::params::{Pointer, ScreenFrame};
use crate::ui::action_bar::ActionBarClick;
use crate::ui::context_menu::MenuAction;
use crate::ui::onglets::MenuDesOnglets;
use crate::ui::{handle_ui_click, UiAction};
use glucose_core::membrane_focus::ScreenSize;

impl GlucoseApp {
    /// Le fil d'Ariane occupe une bande sous les onglets, donc il passe avant la chrome.
    /// Remonter change le tableau : plus rien de ce clic ne vaut ensuite, même si le vol n'a
    /// pas pu partir.
    pub fn click_breadcrumb(&mut self, pointer: Pointer, screen: ScreenFrame) -> bool {
        let Some(depth) = crate::ui::breadcrumb::hit_breadcrumb(
            self.vu(),
            &self.renderer.typography,
            crate::ui::breadcrumb::coin(&self.ui),
            screen.scale,
            (pointer.x, pointer.y),
        ) else {
            return false;
        };
        self.remonter_au_niveau(depth, screen);
        true
    }

    /// **Remonte à cette profondeur** : le fil d'Ariane, et le geste retour d'Android.
    pub(crate) fn remonter_au_niveau(&mut self, depth: usize, screen: ScreenFrame) {
        if self.disque.voyage.is_some() {
            if let Some((porteur, _)) = self.vu().folder_stack.get(depth).cloned() {
                self.regarder_le_tableau(&porteur);
            }
            return self.sonder();
        }
        // D'un rideau au tableau de sa membrane : en focus sur elle, comme sa languette (RIDEAU-2).
        if depth + 1 == self.store.folder_stack.len() && self.revenir_a_la_membrane() {
            return;
        }
        fly_out_to_depth(
            &mut self.store,
            &mut self.animator,
            depth,
            screen_size(screen),
        );
    }

    /// Un clic droit relâché **sur place** ouvre le menu contextuel ; un clic droit qui a
    /// déplacé le curseur était un pan, et n'ouvre rien.
    ///
    /// Le seuil est celui du double-clic (`DOUBLE_CLICK_SLOP_PX`) : la même tolérance de main
    /// tremblante, et une constante de moins.
    pub fn open_context_menu_if_still(&mut self) {
        let Some((dx, dy)) = self.boutons.droit_appuye_a.take() else {
            return;
        };
        let bouge = (dx - self.mouse_pos.0).hypot(dy - self.mouse_pos.1);
        if bouge > self.tremblement() || self.ouvrir_le_menu_du_passe() {
            return;
        }
        self.choisir_dans_la_fenetre();
        self.choisir_sous_le_clic_droit();
        self.ui.coude_vise = self.coude_sous_la_souris();
        self.ui.script_a_son_fichier = self.le_script_a_son_fichier();
        self.ui.ancien_du_script = self.l_ancien_du_script().is_some();
        let (x, y) = (self.mouse_pos.0 as f32, self.mouse_pos.1 as f32);
        // Sur un onglet, le menu est celui de l'onglet (BOARDS-1).
        let onglets = self.rangee_des_onglets();
        self.ui.onglets.menu = match crate::ui::onglets::cible(&onglets, x, y) {
            Some(
                crate::ui::onglets::CibleOnglet::Onglet(id)
                | crate::ui::onglets::CibleOnglet::Fermer(id),
            ) => Some(crate::ui::onglets::MenuDesOnglets::Sur(id)),
            _ => None,
        };
        self.ui.context_menu_at = Some((x, y));
        self.ui.menu_au_doigt = false;
        self.voir_s_il_y_a_de_quoi_coller();
        self.sonder();
    }

    /// **Deux touchers rapprochés sur le vide ouvrent le menu** (fiche 56) : la main n'a pas
    /// de clic droit. Au doigt, ses entrées prennent la taille d'un doigt.
    pub(crate) fn ouvrir_le_menu_au_doigt(&mut self) {
        self.ui.onglets.menu = None;
        self.ui.context_menu_at = Some((self.mouse_pos.0 as f32, self.mouse_pos.1 as f32));
        self.ui.menu_au_doigt = true;
        self.voir_s_il_y_a_de_quoi_coller();
        self.sonder();
    }

    /// Demandé à l'ouverture, sans rien lire : ni message d'Android, ni attente d'une autre application.
    fn voir_s_il_y_a_de_quoi_coller(&mut self) {
        let acces = crate::interactions::presse_papiers::ouvrir().ok();
        self.ui.a_coller = acces.and_then(|a| a.porte_quelque_chose());
    }

    /// Le menu contextuel prend le clic gauche avant toute autre couche : tant qu'il est
    /// ouvert, c'est lui qui attend une décision.
    ///
    /// Il prend **tout** ce qui tombe sur lui, entrée ou pas, et se referme dans les deux cas
    /// — cliquer à côté ferme, comme dans n'importe quel menu.
    pub fn click_context_menu(&mut self, pointer: Pointer, screen: ScreenFrame) -> bool {
        let Some(at) = self.ui.context_menu_at else {
            return false;
        };
        if crate::ui::neuve::panneau::est_un_panneau(self.ui.onglets.menu.as_ref()) {
            return self.click_le_panneau(pointer, screen);
        }
        let onglet = self.ui.onglets.menu.take();
        let menu = crate::ui::context_menu::layout_context_menu(
            self.vu(),
            (&self.renderer.typography, &self.ui),
            (at, onglet.as_ref()),
            (screen.width, screen.height),
            self.ui.scale_factor,
            self.ui.menu_au_doigt,
        );
        self.ui.context_menu_at = None;
        self.sonder();
        let Some(menu) = menu else {
            return false;
        };
        if !crate::ui::context_menu::covers(&menu, pointer.x, pointer.y) {
            // Le clic n'était pas pour le menu : il le referme et continue sa descente.
            return false;
        }
        if let Some(action) = crate::ui::context_menu::hit_context_menu(&menu, pointer.x, pointer.y)
        {
            // Le geste vise le point où le menu s'est ouvert, jamais l'entrée touchée : « Coller »
            // pose là où l'on a cliqué droit, ou touché deux fois — au téléphone, le menu s'ouvre
            // en haut de l'écran, et le collé tombait sous lui (fiche 171 § 4).
            let pointe = std::mem::replace(&mut self.mouse_pos, (f64::from(at.0), f64::from(at.1)));
            let onglet = onglet.as_ref().and_then(|m| m.onglet());
            self.apply_menu_action(action, onglet);
            self.mouse_pos = pointe;
        }
        true
    }

    pub(super) fn apply_menu_action(&mut self, action: MenuAction, onglet: Option<&str>) {
        // Une entrée du menu est une commande de la table (P4, fiche 72) : le menu, le clavier
        // et la palette appellent le même geste. Seuls ceux d'un onglet portent son nom.
        if let Some(commande) = action.commande() {
            self.executer(commande);
            // Le menu s'est ouvert à un endroit : le texte y naît, sans un clic de plus.
            if action == MenuAction::Ecrire {
                let (x, y) = self.store.viewport().vers_le_monde(self.mouse_pos);
                self.place_with_tool(x, y);
            }
            return;
        }
        match (action, onglet) {
            (MenuAction::RenommerOnglet, Some(id)) => self.commencer_le_renommage(id),
            (MenuAction::SupprimerOnglet, Some(id)) => self.fermer_l_onglet(id),
            (MenuAction::AllerALOnglet(rang), _) => self.aller_a_l_onglet(rang),
            (MenuAction::RetirerLeCoude, _) => self.retirer_le_coude_vise(),
            (MenuAction::Partager, _) => self.ouvrir_partager(),
            (MenuAction::Inviter(i), _) => self.ouvrir_un_panneau(|_| MenuDesOnglets::Inviter(i)),
            (MenuAction::Partage(r), _) => self.repondre_au_panneau(r),
            (MenuAction::Tableaux, _) => self.ouvrir_les_tableaux(),
            (MenuAction::TousLesTableaux, _) => self.ouvrir_tous_les_tableaux(),
            (MenuAction::MiseAJour, _) => self.toucher_la_ligne_de_mise_a_jour(),
            _ => {}
        }
        self.sonder();
    }

    /// La barre d'action contextuelle, en bas de l'écran (fiche 10 § 3).
    ///
    /// Elle passe avant la chrome et avant le canevas, et elle prend **tout** ce qui tombe
    /// sur elle, boutons ou pas : un clic entre deux boutons qui filerait jusqu'au canevas
    /// désélectionnerait — donc ferait disparaître la barre sous le doigt.
    pub fn click_action_bar(&mut self, pointer: Pointer, screen: ScreenFrame) -> bool {
        let Some(bar) = crate::ui::action_bar::layout_action_bar(
            &self.store,
            &self.renderer.typography,
            (
                self.ui.ecran_visible((screen.width, screen.height)),
                screen.scale,
            ),
            self.ui.origine_du_groupe,
        ) else {
            return false;
        };
        if !crate::ui::action_bar::covers(&bar, pointer.x, pointer.y) {
            return false;
        }
        if let Some(clic) = crate::ui::action_bar::hit_action_bar(&bar, pointer.x, pointer.y) {
            self.faire_le_geste(clic);
        }
        true
    }

    /// **Ce que fait un bouton du choix**, d'où qu'on le touche : la barre d'action, ou la rangée de l'interface neuve.
    pub(super) fn faire_le_geste(&mut self, clic: ActionBarClick) {
        match clic {
            ActionBarClick::ToggleLock => self.toggle_lock(),
            ActionBarClick::Delete => self.delete_selection(),
            ActionBarClick::BasculerLOrigine => self.basculer_l_origine_du_groupe(),
            ActionBarClick::Faire(commande) => {
                use crate::commandes::Commande as C;
                let a_la_photo = matches!(commande, C::TournerDUnQuart | C::ArmerLaPhoto(_));
                if !self.executer(commande) && a_la_photo {
                    self.dire_un_refus("Photo verrouillée : déverrouille-la d'abord");
                }
            }
        }
    }

    /// **Bascule l'origine des transformations du groupe** (fiche 53 § 10) — l'origine du groupe,
    /// ou celle de chaque nœud. Un réglage d'outil, comme le point de pivot de Blender : il vaut
    /// pour toutes les sélections suivantes, et n'entre pas dans le document.
    pub(crate) fn basculer_l_origine_du_groupe(&mut self) {
        self.ui.origine_du_groupe = self.ui.origine_du_groupe.autre();
        self.sonder();
    }

    /// **La barre d'options des flèches sélectionnées** (FLECHE-3), au-dessus de la barre
    /// d'action. Elle prend tout ce qui tombe sur elle, comme sa voisine ; un réglage est un
    /// geste, qu'un `Ctrl+Z` défait, et il s'applique à toutes les flèches sélectionnées.
    pub fn click_options_de_fleche(&mut self, pointer: Pointer, screen: ScreenFrame) -> bool {
        use crate::ui::options_de_fleche::{action_sous, couvre, layout_options_de_fleche};
        // Pendant l'édition des ancres, c'est son panneau qui parle (FLECHE-4).
        if self.ui.ancrage.is_some() {
            return false;
        }
        let Some(barre) = layout_options_de_fleche(
            &self.store,
            &self.renderer.typography,
            self.ui.ecran_visible((screen.width, screen.height)),
            screen.scale,
        ) else {
            return false;
        };
        if !couvre(&barre, pointer.x, pointer.y) {
            return false;
        }
        if let Some(action) = action_sous(&barre, pointer.x, pointer.y) {
            self.agir_sur_la_fleche(action);
        }
        true
    }

    /// **Ce qu'un bouton de la barre des flèches fait**, touché ou lancé par sa commande (fiche 689).
    pub(crate) fn agir_sur_la_fleche(&mut self, action: crate::ui::options_de_fleche::Action) {
        use crate::ui::options_de_fleche::Action;
        let reglage = match action {
            Action::Ancrer => return self.commencer_l_ancrage(),
            Action::Ecrire => return self.ecrire_sur_la_fleche(),
            Action::Regler(reglage) => reglage,
        };
        let fleches: Vec<String> = (self.store.selected_arrows().iter())
            .map(|a| a.id().to_string())
            .collect();
        let board = self.store.project.active_board_id.clone();
        self.store.begin_live_edit();
        self.store.regler_les_fleches(&board, &fleches, reglage);
        self.store.end_live_edit();
        self.sonder();
    }

    /// **« Écrire sur la flèche »** (GESTE-19) : la saisie de son étiquette s'ouvre, le curseur à
    /// la fin — exactement ce que fait son double-clic (`open_node`).
    pub(crate) fn ecrire_sur_la_fleche(&mut self) {
        let Some(id) = self
            .store
            .selected_arrows()
            .first()
            .map(|a| a.id().to_string())
        else {
            return;
        };
        let Some(texte) = self.editable_text_of(&id) else {
            return;
        };
        self.start_text_edit(id, texte);
        self.sonder();
    }

    /// La barre d'outils, les onglets et la minimap.
    ///
    /// **VIDE-1 — la bande prend tout clic qui tombe sur elle**, bouton ou non. Le vide entre
    /// deux boutons, ou à côté des onglets, n'est pas le canevas : un appui y commençait une
    /// sélection élastique sous la bande, que le défilement au bord emportait vers le haut (sa
    /// capture du 17/11, sous Windows, où chaque clic décalé tombait ainsi dans le vide).
    pub fn click_chrome(&mut self, pointer: Pointer, screen: ScreenFrame) -> bool {
        let Some(action) = handle_ui_click(
            pointer.x,
            pointer.y,
            screen.width,
            screen.height,
            vu(&self.store, &self.disque.voyage),
            &mut self.ui,
            &self.renderer.typography,
        ) else {
            return pointer.y < self.ui.header_height();
        };
        // Un tiroir se dessine par-dessus la minimap : la rangée qu'on y voit prend son clic, pas elle.
        let minimap = matches!(action, UiAction::MinimapPan(..));
        if minimap && self.un_tiroir_sous((pointer.x, pointer.y)) {
            return false;
        }
        if se_fait_dans_le_passe(&action) || !self.refuser_dans_le_passe() {
            self.apply_ui_action(action, screen);
        }
        true
    }

    /// Un bouton pressé qui ne peut rien : il dit ce qui manque.
    fn dire_un_refus(&mut self, manque: &str) {
        self.ui.show_toast_a_lire(manque);
    }

    pub(super) fn apply_ui_action(&mut self, action: UiAction, screen: ScreenFrame) {
        match action {
            UiAction::SelectTool(tool) => self.ui.active_tool = tool,
            UiAction::AddImages => self.pick_and_import_images(),
            // La loi de la commande et du menu : un nœud hors de toute membrane n'a rien à ranger, et cela
            // se dit. Le tableau entier se rangeait alors, pour un seul nœud choisi (fiche 654).
            UiAction::Ranger => match self.store.a_mettre_en_ordre() {
                Some(dans) => self.mettre_en_ordre(dans),
                None if self.store.compte_de_la_selection() > 0 => {
                    self.dire_un_refus(RIEN_A_RANGER);
                }
                None => {}
            },
            UiAction::Organize => self.dock_manager.toggle_tab(TabId::Organize),
            UiAction::ToggleTimer => self.dock_manager.toggle_tab(TabId::Pomodoro),
            UiAction::ToggleTimeMachine => self.basculer_la_machine(),
            UiAction::ToggleStoryboard => self.dock_manager.toggle_tab(TabId::Storyboard),
            UiAction::TogglePlugins => self.dock_manager.toggle_tab(TabId::Plugins),
            UiAction::TogglePreset => self.dock_manager.toggle_tab(TabId::Preset),
            UiAction::ToggleDomains => self.dock_manager.toggle_tab(TabId::Domains),
            // L'aimant et Trans-domaines ont déjà dit ou basculé ce qu'ils avaient à dire dans
            // `handle_ui_click`.
            UiAction::ToggleMagnet | UiAction::TransDomain | UiAction::Rien => {}
            // La porte aux IA publiques, et plus tard le co-working (fiche 116).
            UiAction::ToggleCollab => self.montrer_collaborer(),
            UiAction::Reglages => self.montrer_les_reglages(),
            UiAction::ExportMenu => self.export_board(),
            UiAction::SelectBoard(id) => self.cliquer_un_onglet(id),
            UiAction::OuvrirLeRideau(tableau) => self.ouvrir_le_rideau(&tableau),
            UiAction::MontrerLeRideau(tableau) => {
                crate::ui::rideaux::choisir(&mut self.ui, tableau)
            }
            UiAction::VolerVersLeMur(mur) => {
                self.voler_vers_le_noeud(&mur);
            }
            UiAction::CreerUnRideau => self.creer_un_rideau(),
            UiAction::AQuiEstLeRideau => self.demander_a_qui_est_le_rideau(),
            UiAction::ChangerLeMode(mode) => self.changer_le_mode_du_focus(mode),
            UiAction::PrendreLaBande => self.ui.bande_tenue = true,
            UiAction::RevenirALaMembrane => {
                self.revenir_a_la_membrane();
            }
            UiAction::CloseBoard(id) => self.fermer_l_onglet(&id),
            UiAction::AddBoard => self.ajouter_un_onglet(),
            UiAction::ListeDesOnglets => self.ouvrir_la_liste_des_onglets(),
            UiAction::MiseAJour => self.toucher_la_ligne_de_mise_a_jour(),
            UiAction::DireLeTemoin(synchro) => {
                let phrase =
                    crate::ui::bande::phrase_du_temoin(synchro, &self.dire_enregistrer_ailleurs());
                self.ui.show_toast_a_lire(phrase);
            }
            UiAction::MinimapPan(wx, wy) => {
                self.minimap_tenue = true;
                self.center_view_on(wx, wy, screen);
            }
        }
    }

    /// Recentre la caméra sur un point du monde, à l'échelle courante.
    /// Vise ce point du monde — par un **vol**, jamais par une téléportation.
    ///
    /// L'utilisateur : « la minimap est horrible car il faut cliquer et ça nous TP instant
    /// là où on a cliqué, or sur Glucose tu peux maintenir directement la minimap et tu
    /// voyages comme ça, en plus d'avoir un smooth qui ne nous TP pas instant. »
    ///
    /// Les deux moitiés de la réparation sont ailleurs et ne se voient pas ici : le vol est
    /// dans [`crate::interactions::vol`], le suivi du curseur dans `handle_cursor_moved`.
    /// Cette fonction ne fait plus que traduire un point en destination.
    fn center_view_on(&mut self, wx: f64, wy: f64, screen: ScreenFrame) {
        let ecran = glucose_core::membrane_focus::ScreenSize {
            width: f64::from(screen.width),
            height: f64::from(screen.height),
        };
        self.viser_par_la_minimap((wx, wy), ecran, f64::from(screen.header_h));
    }
}

/// La taille d'écran que les vols de caméra attendent.
/// Ce que dit « Ranger » quand ce qui est choisi n'est dans aucune membrane.
pub(crate) const RIEN_A_RANGER: &str = "Choisis une membrane, ou rien du tout";

pub(super) fn screen_size(screen: ScreenFrame) -> ScreenSize {
    ScreenSize {
        width: f64::from(screen.width),
        height: f64::from(screen.height),
    }
}

/// **Ce clic de la bande se fait-il pendant qu'on regarde le passé ?** (🐞 31, fiche 399) Ouvrir
/// un panneau, changer d'onglet, voler vers un mur : oui ; ce qui changerait le document : non.
/// Sans joker : une action ajoutée choisit son camp pour compiler.
pub(super) fn se_fait_dans_le_passe(action: &UiAction) -> bool {
    use UiAction as A;
    match action {
        A::Organize | A::ToggleTimer | A::ToggleTimeMachine | A::ToggleStoryboard => true,
        A::ToggleMagnet | A::TransDomain | A::ToggleCollab | A::Reglages => true,
        A::TogglePlugins | A::TogglePreset | A::ToggleDomains | A::SelectBoard(_) => true,
        A::OuvrirLeRideau(_) | A::MontrerLeRideau(_) | A::VolerVersLeMur(_) => true,
        A::RevenirALaMembrane | A::PrendreLaBande | A::MinimapPan(..) | A::MiseAJour => true,
        A::ListeDesOnglets | A::DireLeTemoin(_) | A::Rien => true,
        A::SelectTool(_) | A::AddImages | A::ExportMenu | A::CreerUnRideau => false,
        A::ChangerLeMode(_) | A::CloseBoard(_) | A::AddBoard | A::AQuiEstLeRideau => false,
        A::Ranger => false,
    }
}
