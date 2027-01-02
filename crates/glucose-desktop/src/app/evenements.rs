//! La boucle d'evenements : ce que le systeme envoie, et a qui Glucose le confie.
//!
//! # Pourquoi ce fichier existe a part
//!
//! `window_event` est un aiguillage, et la fiche 05 § 1.7 est explicite : un gestionnaire
//! d'evenements ne contient **aucune logique**, il traduit un evenement en intention. Il
//! avait pourtant grossi jusqu'a melanger le redimensionnement d'une surface graphique, la
//! garde du clic de reveil et la lecture d'une taille de fenetre -- trois raisons de changer
//! dans un seul `match`.
//!
//! Les evenements sont donc ranges par famille, et chaque famille sait ce qu'elle fait : la
//! **fenetre** (naitre, grandir, se fermer), la **main** (souris, clavier, fichiers deposes),
//! et le **rythme** (redessiner, attendre).

use super::GlucoseApp;
use crate::chronique::entracte::Poste;
use glucose_core::raccourcis::MAC;
use std::num::NonZeroU32;
use tiny_skia::Pixmap;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::window::WindowId;

impl GlucoseApp {
    /// **Ce que la main envoie** : la souris, le clavier, les fichiers deposes — et le focus,
    /// qui decide de la facon dont le premier clic sera lu.
    ///
    /// Rend `true` quand l'evenement lui appartenait, pour que l'aiguillage principal n'ait
    /// plus a le connaitre. La fiche 05 § 1.7 demande un gestionnaire qui traduit un evenement
    /// en intention et rien d'autre ; melanger la naissance d'une fenetre et le relachement
    /// d'un bouton dans un seul `match` est ce qui l'a fait passer les quatre-vingts lignes.
    pub(crate) fn evenement_de_la_main(&mut self, event: &WindowEvent) -> bool {
        // Tout autre geste (un clic, une touche, la molette) trouve la main là où elle est.
        if !matches!(event, WindowEvent::CursorMoved { .. }) {
            self.vider_le_mouvement();
        }
        // Ce qu'il avait sous les yeux avant ce geste est lu (LU-1). La souris qui passe n'est pas un geste.
        match event {
            WindowEvent::MouseWheel { .. } | WindowEvent::PinchGesture { .. } => {
                self.la_main_a_lu()
            }
            WindowEvent::MouseInput { .. } | WindowEvent::KeyboardInput { .. } => {
                self.la_main_a_lu()
            }
            WindowEvent::Touch(_) => self.la_main_a_lu(),
            _ => {}
        }
        match event {
            WindowEvent::ModifiersChanged(mods) => {
                self.modifiers = match MAC {
                    true => self.boutons.mac.modificateurs(mods.state()),
                    false => mods.state(),
                };
            }
            // **Le focus n'etait ecoute nulle part** (REVEIL-1). Le clic qui ramene Glucose au
            // premier plan s'executait donc sur le canevas.
            // Armé jusqu'à la fin de cette salve seulement (🐞 130, `fin_de_salve`).
            WindowEvent::Focused(actif) => self.la_fenetre_a_le_focus(*actif),
            // Le mouvement ne touche pas au réveil (🐞 131) : seule la fin de la salve le fait
            // tomber. macOS envoie un mouvement juste avant l'appui qui l'active.
            WindowEvent::CursorMoved { position, .. } => {
                // GLUCOSE_PERF : le temps de CHAQUE mouvement, geste compris (la poussée, l'écriture) —
                // le dessin d'une image ne dit pas ce que coûte la main (🐞 69, fiche 299).
                let debut = std::time::Instant::now();
                self.mouvement_de_la_main(*position);
                crate::perf::event("souris", debut);
            }
            WindowEvent::CursorLeft { .. } => self.taire_le_nom_du_bouton(),
            WindowEvent::MouseWheel { delta, .. } => self.handle_mouse_wheel(*delta),
            // Le pincement de macOS et d'iOS ; sous Wayland, il arrive par le pavé natif (fiche 93).
            WindowEvent::PinchGesture { delta, .. } => self.pincement_du_systeme(*delta),
            WindowEvent::MouseInput { button, state, .. } => self.clic(*button, *state),
            WindowEvent::KeyboardInput { event, .. } => {
                #[cfg(target_os = "android")]
                {
                    self.modifiers = super::touches::modificateurs_suivis(
                        self.modifiers,
                        &event.physical_key,
                        event.state,
                    );
                }
                let ecrit = self.la_touche_ecrit(event.text.as_deref());
                if event.state == ElementState::Pressed && !event.repeat && !ecrit {
                    self.un_geste_lit_le_message();
                }
                // GLUCOSE_PERF : le texte se remet en page avant l'image, qui ne le compte pas (🐞 431).
                let debut = std::time::Instant::now();
                self.handle_key(event);
                crate::perf::event("touche", debut);
            }
            // Jamais deux fois : là où le système simule encore leur souris, elle suffit (fiche 212).
            WindowEvent::Touch(doigt) if !self.toucher.souris_simulee => {
                // Le premier doigt appuie comme la souris, et trouve lui-même le message sous lui.
                if doigt.phase == winit::event::TouchPhase::Started && self.un_doigt_est_pose() {
                    self.un_geste_lit_le_message();
                }
                self.toucher(doigt);
            }
            // Un evenement par fichier : on accumule, et `about_to_wait` pose le lot.
            WindowEvent::DroppedFile(chemin) => {
                if !self.refuser_dans_le_passe() {
                    self.depot.fichiers.push(chemin.clone());
                }
            }
            _ => return false,
        }
        self.provenance.noter_la_main();
        true
    }

    fn la_fenetre_a_le_focus(&mut self, actif: bool) {
        self.clic_de_reveil = actif;
        // On revient peut-être d'avoir changé le réglage du mouvement (GIF-3).
        if actif {
            crate::plateforme::mouvement::relire();
            // Ou d'avoir changé le dossier d'un miroir, dans l'explorateur (DISQUE-2).
            self.relire_le_miroir();
            // Ou d'avoir copié un texte dans une autre application (🐞 445).
            self.voir_si_un_texte_se_colle();
            // Ou d'un moment sans réseau (🐞 490).
            self.lancement.reseau.revenir_devant();
            self.sonder();
        }
        // La fenêtre existe chez le bureau : le mode référence retenu s'y pose devant.
        if actif && std::mem::take(&mut self.fenetre_de_reference.devant_au_focus) {
            self.garder_devant(true);
        }
        // Les modificateurs sont périmés dès qu'on a quitté la fenêtre : personne ne nous a dit que Ctrl avait été relâché
        // pendant qu'un autre logiciel l'avait.
        self.modifiers = winit::keyboard::ModifiersState::empty();
        self.boutons.mac.modificateurs(self.modifiers);
    }

    /// Une touche, un doigt : le message à lire, déjà vu, tombe — avant ce que le geste fait,
    /// qui peut en dire un autre.
    fn un_geste_lit_le_message(&mut self) {
        if self
            .ui
            .un_geste(None, &self.store, &self.renderer.typography)
            .is_some()
        {
            self.sonder();
        }
    }

    /// `Ctrl` et un clic : un clic droit, que `Ctrl` ne modifie plus (MAC-1).
    fn clic_d_un_mac(&mut self, button: MouseButton, state: ElementState) -> MouseButton {
        let (lu, par_ctrl) = self.boutons.mac.bouton(button, state);
        if par_ctrl {
            self.modifiers -= winit::keyboard::ModifiersState::CONTROL;
        }
        lu
    }

    /// Un appui ou un relachement, une fois la garde du reveil passee (REVEIL-1).
    fn clic(&mut self, button: MouseButton, state: ElementState) {
        if !self.ce_clic_agit(state) {
            return;
        }
        let button = if MAC {
            self.clic_d_un_mac(button, state)
        } else {
            button
        };
        let (largeur, hauteur) = self.taille_de_la_fenetre();
        match state {
            ElementState::Pressed => self.handle_mouse_down(button, largeur, hauteur),
            ElementState::Released => self.handle_mouse_up(button),
        }
    }
}

impl ApplicationHandler for GlucoseApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            self.reprendre();
            return;
        }
        let started = std::time::Instant::now();
        if let Err(e) = self.init_window(event_loop) {
            crate::dire_erreur!("[GlucoseDesktop] initialisation de la fenêtre impossible : {e}");
            event_loop.exit();
            return;
        }
        crate::perf::event("resumed", started);
    }

    /// Le système reprend la surface : sous Android, Glucose passe derrière une autre
    /// application (VIE-1). Sur un bureau, `winit` ne le dit jamais.
    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.suspendre();
    }

    /// Le système demande de rendre de la mémoire : sous Android, `onTrimMemory` et
    /// `onLowMemory`, que GameActivity transmet sans leur niveau (MEMOIRE-2, fiche 66). Sur un
    /// bureau, `winit` ne le dit jamais.
    fn memory_warning(&mut self, _event_loop: &ActiveEventLoop) {
        self.rendre_la_memoire();
    }

    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        // **L'image n'est pas un evenement de la main** : l'entracte se ferme a l'interieur
        // du rendu, avec l'instant exact que le rythme emploie (ENTRACTE-1).
        if matches!(event, WindowEvent::RedrawRequested) {
            self.redraw();
            return;
        }
        // Tout le reste est du temps entre deux images, et il nous appartient. Sans cette
        // marque il irait grossir « attendre le systeme », qui porterait alors un gel que
        // Glucose s'infligerait lui-meme -- la forme exacte des quatre marques mal posees de
        // ce depot.
        let entree = std::time::Instant::now();
        self.chronique.entracte.imputer(entree, Poste::Main);
        self.aiguiller(event);
        // Le pas de sélection se note une fois l'événement fini et la main levée (CHOIX-2).
        let main_posee =
            self.boutons.gauche || self.boutons.droit_ou_milieu || self.toucher.doigts.nombre() > 0;
        self.store.noter_les_choix(main_posee);
        self.chronique
            .entracte
            .imputer(std::time::Instant::now(), Poste::Systeme);
    }

    /// Winit appelle ceci quand la boucle se termine, quelle qu'en soit la raison.
    ///
    /// La croix n'est pas la seule facon de fermer une application : `exiting` couvre toute
    /// sortie de boucle -- une mise a jour qui relance, un signal sous Linux, AppKit qui quitte.
    /// Pas l'extinction de Windows, que `winit` ne transmet pas : elle passe par
    /// [`GlucoseApp::finir_avec_la_session`] (FIN-SESSION-1). Ce qui doit etre vrai a la fin
    /// s'ecrit une fois, dans `finir` (FIN-1).
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.finir();
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.fin_de_salve();
        self.entretenir(event_loop);
    }
}

impl GlucoseApp {
    /// **L'aiguillage**, et rien d'autre : chaque famille sait ce qu'elle fait.
    ///
    /// Separe de `window_event` pour que la mesure de l'entracte encadre le traitement sans
    /// avoir a se repeter devant chaque retour anticipe -- une marque oubliee sur un seul
    /// chemin suffirait a fausser toute la section.
    pub(super) fn aiguiller(&mut self, event: WindowEvent) {
        if self.evenement_de_la_main(&event) {
            return;
        }
        match event {
            // Windows finit la session : personne n'est là pour répondre (FIN-SESSION-1).
            WindowEvent::CloseRequested if self.la_session_finit() => {
                self.finir_avec_la_session();
            }
            WindowEvent::CloseRequested => {
                // R-48 — la croix ne jette plus le travail : un document modifié pose la
                // question, et un enregistrement raté annule la fermeture (SAVE-3). La boucle
                // s'arrête quand la fenêtre a le droit de partir, à son prochain tour.
                self.fermer_puis(crate::persist::close::Apres::Quitter);
            }
            WindowEvent::Resized(size) => {
                // Le bouton d'agrandissement dit l'état de la fenêtre, quel que soit qui l'a changé.
                self.ui.fenetre_agrandie = self.window.as_ref().is_some_and(|f| f.is_maximized());
                let width = size.width.max(1);
                let height = size.height.max(1);
                if let Some(presenter) = &mut self.presenter {
                    if let (Some(w), Some(h)) = (NonZeroU32::new(width), NonZeroU32::new(height)) {
                        if let Err(e) = presenter.resize(w, h) {
                            crate::dire_erreur!(
                                "[GlucoseDesktop] redimensionnement de la surface : {e}"
                            );
                        }
                    }
                }
                self.pixmap = Pixmap::new(width, height);
                if let Some(pave) = &mut self.toucher.pave {
                    pave.cadrer(width, height);
                }
                self.replacer_l_accueil((width as f32, height as f32));
                // Le clavier du téléphone vient de sortir, peut-être (CLAVIER-3).
                self.garder_la_ligne_en_vue();
                self.sonder();
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.scale_factor = scale_factor;
                self.poser_l_echelle();
                self.replacer_l_accueil(self.taille_de_la_fenetre());
                self.l_ecran_a_pu_changer();
            }
            WindowEvent::Moved(_) => self.l_ecran_a_pu_changer(),
            _ => {}
        }
    }

    /// **Ce que la boucle fait quand la file de messages est vide** : poser ce qui est arrive,
    /// relever ce que le processus coute, et dire quand revenir.
    ///
    /// Chaque etape porte sa marque d'entracte : c'est ici que sept dixiemes de seconde se
    /// sont caches pendant trois sessions, et aucun poste du rendu ne pouvait les voir.
    fn entretenir(&mut self, event_loop: &ActiveEventLoop) {
        // La fenêtre a le droit de partir : une réponse l'a dit (SAVE-3, POPUP-1) — ou un
        // signal de fin, et `exiting` finira (FIN-SESSION-1).
        if self.ui.fermer_la_fenetre || self.un_signal_demande_la_fin() || self.jouer_le_scenario()
        {
            event_loop.exit();
            return;
        }
        self.suivre_le_disque();
        self.suivre_l_attention();
        // Le système a peut-être changé ce qu'il accorde à la carte : le veilleur a réveillé
        // la boucle pour cela, et ce qui dépasse se rend sans attendre une image (ETAGES-2).
        if let Some(presenter) = self.presenter.as_mut() {
            presenter.suivre_le_budget();
        }
        self.chronique
            .entracte
            .imputer(std::time::Instant::now(), Poste::Depot);
        // Le lot de fichiers deposes est complet : tous les `DroppedFile` d'un meme geste
        // sont pousses par le meme appel systeme, donc ils sont tous arrives.
        if !self.depot.fichiers.is_empty() {
            let lot = std::mem::take(&mut self.depot.fichiers);
            self.drop_files(&lot);
            self.provenance.noter_un_depot();
        }

        // **Ce que le pont natif et les relances ont apporte** (DEPOT-WEB-1, 6).
        self.relever_les_depots();
        // Où en est l'export en image, qui a réveillé la boucle (EXPORT-PNG-1).
        self.suivre_l_export();
        self.suivre_le_fichier();
        // Un détourage dont le fil a rendu une image (DETOURER-1).
        self.poursuivre_le_detourage();
        // Un brouillon qu'un autre Glucose tenait au lancement s'est libéré (LIBERE-1).
        self.suivre_les_brouillons_liberes();
        // Ce que le système dit : ses marges, le clavier du téléphone, le mouvement voulu.
        self.suivre_le_systeme();
        // Ce que la veille des mises à jour a trouvé, ou préparé (fiche 48).
        self.suivre_la_mise_a_jour();
        self.refaire_ce_que_le_reseau_a_manque();
        self.dire_l_effacement_manque();
        // Ce que les sélecteurs de fichiers ont rendu (DIAL-2).
        self.suivre_les_fichiers_choisis();
        self.chronique
            .entracte
            .imputer(std::time::Instant::now(), Poste::Autres);
        self.suivre_les_autres();

        self.chronique
            .entracte
            .imputer(std::time::Instant::now(), Poste::Entretien);

        // **Ce que le processus coute a la machine** (EMPREINTE-1, MEMOIRE-1). Ici, et non
        // dans la boucle d'images : au repos il ne s'en rend aucune, donc un releve accroche
        // aux images ne mesurerait jamais le repos -- precisement le cas qui interesse.
        self.veiller_sur_la_machine();

        // Hors du rendu, et seulement quand il y a du neuf : une session qui finit mal garde
        // alors la trace de son pire moment (CHRONIQUE-1).
        self.sauver_la_chronique_si_besoin();

        // Chaque raison de se reveiller dit le delai qu'elle demande ; la plus pressee decide.
        // Aucune ne s'oublie, parce qu'aucune n'a de comptabilite a tenir (voir `reveil`).
        let reveil = self.prochain_reveil();
        self.chronique
            .entracte
            .imputer(std::time::Instant::now(), Poste::Systeme);
        self.dormir(event_loop, reveil);
    }

    /// La boucle dort jusqu'à ce réveil, ou jusqu'au prochain message.
    fn dormir(&mut self, event_loop: &ActiveEventLoop, reveil: Option<u64>) {
        match reveil {
            Some(ms) => {
                self.image_attendue = true;
                let echeance =
                    std::time::Instant::now() + std::time::Duration::from_millis(ms.max(1));
                event_loop.set_control_flow(ControlFlow::WaitUntil(echeance));
            }
            None => {
                self.image_attendue = false;
                // Un repos n'a pas de tempo : la grille repart de la prochaine soumission.
                self.tempo.oublier();
                event_loop.set_control_flow(ControlFlow::Wait);
            }
        }
    }

    /// **Ce que le fichier attend** : son allègement, sa réparation, leurs copies de secours.
    pub(crate) fn suivre_le_fichier(&mut self) {
        // Un brouillon qui n'a pas pu naître se réessaie, sans attendre une image (🐞 279).
        if self.disque.sans_fichier.attente().is_some() {
            self.consigner();
        }
        // L'allègement du fichier, dont le fil a réveillé la boucle (fiche 331).
        self.suivre_l_allegement();
        self.suivre_la_reparation();
        // Les copies de secours qu'ils ont laissées, à garder ou non (fiche 455).
        self.suivre_les_copies();
        self.suivre_le_canevas_importe();
        self.suivre_les_imports();
        self.suivre_la_sortie();
        self.suivre_le_noeud();
    }

    /// **Ce qui vient des autres, et ce qui va vers eux** : les agents de la machine, les IA du
    /// nuage, le canevas partagé.
    fn suivre_les_autres(&mut self) {
        // Sa dernière sélection, avant qu'une IA la lise ; elle part aux autres (REGARD-1).
        self.suivre_le_regard();
        // Ce qu'il n'a pas lu, avant que d'autres n'écrivent : le document qu'on ouvre est lu (LU-1).
        self.suivre_les_non_lus();
        // Ce que les agents demandent (AGENTS-1, fiche 75), et les IA du nuage (fiche 116).
        self.suivre_les_agents();
        self.suivre_la_porte_publique();
        self.suivre_la_copie_md();
        // Une connexion que seuls les certificats de cet ordinateur ouvriraient (fiche 530 § 5).
        #[cfg(target_os = "linux")]
        self.suivre_les_certificats();
        // Le canevas partagé : ce qui arrive entre, ce qui part s'en va (fiche 117).
        self.suivre_le_canevas_et_sa_porte();
        // Après toutes les autres questions : elle n'a rien de pressé.
        self.proposer_l_interface_neuve();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **DOIGTS-WINDOWS-1 : un doigt n'arrive jamais deux fois** (fiche 212). Là où le système
    /// simule encore sa souris, le toucher l'ignore ; sinon il le prend — sous Windows aussi.
    #[test]
    fn test_doigts_212_le_doigt_ignore_tant_que_sa_souris_est_simulee() {
        let poser = |app: &mut GlucoseApp, simulee| {
            app.toucher.souris_simulee = simulee;
            app.evenement_de_la_main(&WindowEvent::Touch(winit::event::Touch {
                device_id: winit::event::DeviceId::dummy(),
                phase: winit::event::TouchPhase::Started,
                location: winit::dpi::PhysicalPosition::new(50.0, 50.0),
                force: None,
                id: 7,
            }));
            app.toucher.doigts.nombre()
        };
        assert_eq!(poser(&mut GlucoseApp::new(), true), 0, "la souris suffit");
        assert_eq!(poser(&mut GlucoseApp::new(), false), 1, "le doigt est pris");
    }

    /// Un focus rendu, puis un appui sur le vide : la sélection dit si le clic a agi.
    /// `bouger` envoie un mouvement juste avant l'appui, comme macOS dans `mouseDown:`.
    fn reveil_puis_clic(fin_de_salve_entre: bool, bouger: bool) -> usize {
        use glucose_core::types::BoardImage;
        let mut app = GlucoseApp::new();
        let board = app.store.project.active_board_id.clone();
        if let Some(b) = app.store.active_board_mut() {
            b.images.clear();
            b.annotations.clear();
        }
        app.store
            .add_image(&board, BoardImage::new("i0", 0.0, 0.0, 100.0, 100.0));
        app.store.set_selected_image_ids(vec!["i0".to_string()]);
        app.mouse_pos = (900.0, 600.0);
        app.evenement_de_la_main(&WindowEvent::Focused(true));
        if fin_de_salve_entre {
            app.fin_de_salve();
        }
        if bouger {
            app.evenement_de_la_main(&WindowEvent::CursorMoved {
                device_id: winit::event::DeviceId::dummy(),
                position: winit::dpi::PhysicalPosition::new(1280.0, 720.0),
            });
        }
        for etat in [ElementState::Pressed, ElementState::Released] {
            if app.ce_clic_agit(etat) {
                match etat {
                    ElementState::Pressed => {
                        app.handle_mouse_down(winit::event::MouseButton::Left, 1280.0, 720.0)
                    }
                    ElementState::Released => app.handle_mouse_up(winit::event::MouseButton::Left),
                }
            }
        }
        app.store.selected_image_ids.len()
    }

    /// **🐞 130 — le réveil ne vaut que pour le clic qui a causé le focus.** Revenu au clavier
    /// (Alt+Tab, un raccourci de niri, un dialogue fermé), la souris déjà posée sur la fenêtre,
    /// le premier clic sans mouvement était avalé, à n'importe quel moment ensuite (vu au
    /// pilote le 16/12). Le clic d'activation arrive dans la même salve que le focus ; la salve
    /// finie, le drapeau tombe.
    #[test]
    fn bug_130_revenu_au_clavier_le_premier_clic_agit() {
        assert_eq!(
            reveil_puis_clic(true, false),
            0,
            "le clic d'après la salve a agi"
        );
    }

    /// **REVEIL-1 reste gardé** : dans la salve du focus, le clic d'activation n'agit pas.
    #[test]
    fn bug_130_le_clic_qui_rend_le_focus_reste_avale() {
        assert_eq!(
            reveil_puis_clic(false, false),
            1,
            "le clic d'activation a agi"
        );
    }

    /// **🐞 131 — sur macOS, le clic d'activation était un geste.** winit y envoie un mouvement
    /// juste avant l'appui (`mouseDown:` appelle `mouse_motion`, `macos/view.rs`) ; ce mouvement
    /// désarmait le réveil, et REVEIL-1 n'avalait jamais rien. Un mouvement de la salve du
    /// focus ne prouve aucune intention : seule la fin de la salve désarme.
    #[test]
    fn bug_131_un_mouvement_dans_la_salve_du_focus_ne_desarme_pas() {
        assert_eq!(
            reveil_puis_clic(false, true),
            1,
            "le clic d'activation a agi"
        );
    }

    /// Bougé dans une salve suivante, le clic est un geste : le mouvement n'y est pour rien.
    #[test]
    fn bug_131_apres_la_salve_un_mouvement_puis_un_clic_agit() {
        assert_eq!(reveil_puis_clic(true, true), 0, "le clic voulu a été avalé");
    }

    /// **🐞 169 — le glisser au bouton du milieu déplace la vue**, par la vraie boucle des
    /// évènements (focus, salves, appui, mouvements, relâchement), comme le compositeur les donne.
    #[test]
    fn bug_169_le_glisser_du_milieu_deplace_la_vue_par_la_boucle() {
        use winit::event::{DeviceId, MouseButton};
        let mut app = GlucoseApp::new();
        // Une image comme la boucle la joue (`redraw` → `bouger_la_camera`), à 60 Hz.
        let image = |app: &mut GlucoseApp| {
            let periode = std::time::Duration::from_micros(16_667);
            app.horloge.accorder(periode);
            let t = (app.horloge.derniere_presentation()).unwrap_or_else(std::time::Instant::now);
            app.horloge.presentee(t + periode, true);
            app.bouger_la_camera(1440, 900);
        };
        let bouger = |app: &mut GlucoseApp, x: f64, y: f64| {
            app.evenement_de_la_main(&WindowEvent::CursorMoved {
                device_id: DeviceId::dummy(),
                position: winit::dpi::PhysicalPosition::new(x, y),
            });
            app.fin_de_salve();
            // La vue avance à l'image (`elan.placer_pan`) : une image par salve, comme la boucle.
            image(app);
        };
        let bouton = |app: &mut GlucoseApp, state| {
            app.evenement_de_la_main(&WindowEvent::MouseInput {
                device_id: DeviceId::dummy(),
                state,
                button: MouseButton::Middle,
            });
            app.fin_de_salve();
        };
        app.evenement_de_la_main(&WindowEvent::Focused(true));
        app.fin_de_salve();
        bouger(&mut app, 500.0, 400.0);
        let avant = app.store.viewport();
        bouton(&mut app, ElementState::Pressed);
        for pas in 1..=5 {
            bouger(
                &mut app,
                500.0 + 20.0 * f64::from(pas),
                400.0 + 10.0 * f64::from(pas),
            );
        }
        bouton(&mut app, ElementState::Released);
        image(&mut app);
        let apres = app.store.viewport();
        assert_eq!(
            (apres.x - avant.x, apres.y - avant.y),
            (100.0, 50.0),
            "la vue suit la main"
        );
    }
}
