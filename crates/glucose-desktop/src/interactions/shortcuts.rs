//! **Le clavier** : une touche devient un accord, l'accord désigne ses commandes dans le
//! clavier de l'application (P4, fiche 72), et la première qui s'applique l'emporte.
//!
//! # Ce qui a changé, et ce qui n'a pas changé
//!
//! Les raccourcis étaient écrits dans cinq familles de `match` — fichier, édition, outils,
//! prédicats, signets —, essayées dans un ordre fixe, chacune « rendant la main » si la touche
//! ne la concernait pas. Ils sont désormais une **donnée** : la couche des raccourcis de Glucose
//! (`assets/raccourcis/glucose.txt`), lue dans [`crate::commandes`]. L'ordre des familles est
//! devenu l'ordre des commandes d'un accord : `1` désigne `relation.1 | signet.aller.1`.
//!
//! Les gestes, eux, n'ont pas bougé : ils sont ici, et les commandes les appellent.

use crate::app::collaborer::rien_a_reprendre;
use crate::app::GlucoseApp;
use crate::commandes::dire::entre_parentheses;
use crate::commandes::Commande;
use crate::ui::ActiveTool;
use glucose_core::raccourcis::Accord;
use glucose_core::store::StackMove;
use glucose_core::types::ArrowPredicate;
use winit::event::{ElementState, KeyEvent};
use winit::keyboard::{Key, NamedKey};

pub(crate) use touches::touche_de;
use touches::touche_des_raccourcis;

/// Ce que `Maj` fait à un déplacement au clavier : dix pas d'un coup.
///
/// La base décimale, pas une longueur choisie — l'unité fine est celle du monde, et ceci en
/// est la dizaine.
const NUDGE_DECADE: f64 = 10.0;

/// **Une touche, telle que Glucose la lit** : ce que le `KeyEvent` de winit en dit, sans lui
/// — il ne se construit pas hors de la boucle d'événements, et le singe (fiche 230) frappe par
/// ici comme la vraie main.
pub(crate) struct Frappe<'a> {
    /// Telle qu'elle écrit.
    pub logique: &'a Key,
    /// Telle que les raccourcis la lisent : un chiffre par sa touche physique (P4, fiche 74).
    pub raccourci: Key,
    pub appuyee: bool,
    /// Ce que la composition du clavier a produit (un accent de touche morte).
    pub texte: Option<&'a str>,
    /// Une répétition du système, la touche maintenue (KEY-2).
    pub repetee: bool,
}

/// Un pas de la pile qui n'a rien pu faire : dans un canevas partagé, un autre a retiré ce qu'il touchait.
const PLUS_LA: &str = "Ce que ce geste touchait n'est plus là : un autre l'a retiré.";

impl GlucoseApp {
    /// Une touche arrive de la fenêtre : lue une fois en [`Frappe`], puis [`Self::frapper`].
    pub fn handle_key(&mut self, event: &KeyEvent) {
        let logique = crate::app::touches::touche_nommee(&event.logical_key);
        #[cfg(target_os = "macos")]
        let tenus = self.modifiers;
        #[cfg(target_os = "macos")]
        let (logique, lus) = {
            use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
            let sans_rien = event.key_without_modifiers();
            crate::app::touches::mac::frappe(&logique, &sans_rien, tenus, self.on_ecrit())
        };
        #[cfg(target_os = "macos")]
        {
            self.modifiers = lus;
        }
        self.frapper(&Frappe {
            logique: &logique,
            raccourci: touche_des_raccourcis(event.physical_key, &logique),
            appuyee: event.state == ElementState::Pressed,
            texte: event.text.as_ref().map(|t| t.as_str()),
            repetee: event.repeat,
        });
        #[cfg(target_os = "macos")]
        {
            self.modifiers = tenus;
        }
    }

    /// **Une frappe, d'où qu'elle vienne** — la fenêtre, ou le singe (fiche 230), par le même
    /// chemin. Trois preneurs, dans l'ordre : ce qui passe avant tout, l'édition d'une
    /// annotation, puis les raccourcis globaux. Chacun rend `false` quand la touche ne le
    /// concerne pas ; aucun ne contient de logique (§ 1.7).
    pub(crate) fn frapper(&mut self, f: &Frappe<'_>) {
        if f.appuyee {
            // Ce qui s'est écrit avant elle compte d'abord : Entrée vise la rangée d'à présent.
            self.suivre_le_clavier();
            self.suivre_la_palette();
        }
        // `Entrée` ouvre le texte choisi (fiche 654) : gardée enfoncée, elle y ajoutait des lignes vides.
        let ouvre = self.touche_qui_ouvre.as_ref() == Some(&f.raccourci);
        if ouvre && f.repetee {
            return;
        }
        if ouvre || f.appuyee {
            self.touche_qui_ouvre = None;
        }
        if self.prendre_avant_tout((f.logique, &f.raccourci), f.appuyee, f.texte) {
            return;
        }
        if self.saisie_prend(f.logique, f.appuyee, f.texte) {
            return;
        }
        if f.repetee && !self.la_repetition_passe(&f.raccourci) {
            return;
        }
        let etat = if f.appuyee {
            ElementState::Pressed
        } else {
            ElementState::Released
        };
        let ecrivait = self.editing_session.is_some();
        self.handle_shortcut_input(&f.raccourci, etat);
        if f.appuyee && !ecrivait && self.editing_session.is_some() {
            self.touche_qui_ouvre = Some(f.raccourci.clone());
        }
    }

    /// **Ce qui passe avant tout**, sans le `KeyEvent` de winit qui ne se construit pas hors de
    /// la boucle — la touche lue deux fois : telle qu'elle écrit (`logique`), et telle que les
    /// raccourcis la lisent, les chiffres par leur touche physique (`raccourci`). Un raccourci
    /// qu'on change prend la seconde (P4, fiche 74) ; puis [`Self::prendre_la_touche`].
    pub(crate) fn prendre_avant_tout(
        &mut self,
        (logique, raccourci): (&Key, &Key),
        appuyee: bool,
        texte: Option<&str>,
    ) -> bool {
        (appuyee && self.prendre_l_accord(raccourci))
            || self.prendre_la_touche(logique, appuyee, texte)
    }

    /// **Les preneurs qui passent avant tout**, sans le `KeyEvent` de winit qui ne se
    /// construit pas hors de la boucle : une question, puis le champ qu'on tape (LIGNE-1).
    /// `texte` est ce que la composition du clavier a produit (un accent de touche morte).
    pub(crate) fn prendre_la_touche(
        &mut self,
        key: &Key,
        appuyee: bool,
        texte: Option<&str>,
    ) -> bool {
        // Une touche ferme « Coller » ; Échap, et le retour d'Android, ne font que cela.
        let sort = matches!(key, Key::Named(NamedKey::Escape | NamedKey::BrowserBack));
        if appuyee && self.ui.coller.take().is_some() && sort {
            self.sonder();
            return true;
        }
        // Une question posée prend tout le clavier : rien ne passe sous son voile (POPUP-1). Une
        // lecture aussi (fiche 67).
        self.touche_de_la_lecture(key, appuyee)
            || self.touche_de_la_question(key, appuyee, texte)
            || appuyee
                && (self.frapper_dans_un_champ(key, texte)
                    || self.touche_de_la_roue(key)
                    || self.touche_de_l_ancrage(key)
                    || self.touche_du_temps(key))
    }

    /// Les raccourcis d'une frappe ([`GlucoseApp::frapper`]), sans le `KeyEvent` de winit,
    /// qui ne se construit pas hors de la boucle d'événements : tout ce qui décide se teste
    /// ici, sans fenêtre (§ 7.1). La première commande de l'accord qui s'applique l'emporte.
    pub fn handle_shortcut_input(&mut self, logical_key: &Key, state: ElementState) {
        if state != ElementState::Pressed {
            return;
        }
        for commande in self.commandes_de(logical_key) {
            if self.executer(commande) {
                return;
            }
        }
    }

    /// **KEY-2 : la répétition d'une touche maintenue passe-t-elle ?** Seulement vers une
    /// commande qui la demande (`Commande::repetable`).
    ///
    /// # Invariant KEY-2 — une touche maintenue ne crée pas cinquante objets
    ///
    /// Le système répète une touche maintenue une trentaine de fois par seconde, et le dit :
    /// `KeyEvent::repeat` distingue une vraie frappe d'une répétition. Ce code l'ignorait
    /// entièrement, si bien que maintenir `Ctrl+V` collait en boucle — chaque répétition
    /// écrivant un PNG sur le disque et posant une image de plus sur le canevas.
    ///
    /// Mesuré en conditions réelles : **cinquante images créées par seconde**, trois cent
    /// cinquante-huit au total pour un seul geste, six cent cinquante mégaoctets d'images
    /// décodées, et une frame montée à 1,7 seconde. Vu de l'utilisateur, « l'application
    /// lague à l'import » ; en vérité elle dessinait fidèlement trois cent cinquante-huit
    /// images empilées sur cinquante-huit fois la surface de l'écran.
    ///
    /// C'est ce que les compteurs de la trace ont permis de voir : une durée seule disait
    /// « le rendu est lent », et aucune optimisation de rendu n'aurait touché la cause.
    pub(crate) fn la_repetition_passe(&self, key: &Key) -> bool {
        self.commandes_de(key).iter().any(|c| c.repetable())
    }

    /// **Les commandes que cette touche désigne**, avec les modificateurs tenus : l'accord
    /// (ACCORD-1, la loi du clavier français), puis ce que le clavier en dit.
    pub(crate) fn commandes_de(&self, key: &Key) -> Vec<Commande> {
        let Some(touche) = touche_de(key) else {
            return Vec::new();
        };
        let m = self.modifiers;
        let accord = Accord::de(m.control_key(), m.alt_key(), m.shift_key(), touche);
        self.ui
            .clavier
            .commandes(&accord)
            .iter()
            .filter_map(|id| Commande::de_l_id(id))
            .collect()
    }

    /// Rend l'outil Sélection. `false` : c'était déjà lui.
    pub(crate) fn lacher_l_outil(&mut self) -> bool {
        if self.ui.active_tool == ActiveTool::Select {
            return false;
        }
        self.ui.active_tool = ActiveTool::Select;
        self.update_cursor();
        self.sonder();
        true
    }

    /// `Échap` annule le geste en cours, le plus récent d'abord : un glisser, un menu, un tracé,
    /// un rideau, un focus, le mode zen, l'outil, l'opacité, un redimensionnement ; puis, rien
    /// d'autre à renoncer, la sélection (fiche 03 § 19.6).
    pub(crate) fn escape_gesture(&mut self) {
        // Un glisser en cours d'abord : les nœuds reviennent à leur place, et rien d'autre — ni
        // la sélection, ni le tableau (🐞 126 : sans cette branche, Échap remontait au focus de la
        // membrane, les nœuds encore dans la main).
        if self.abandonner_le_glisser() || self.renoncer_au_trace_d_une_fleche() {
            return;
        }
        // Un menu ouvert est ce qu'on annule en premier : c'est le geste le plus récent, et
        // celui qui attend une décision.
        if self.ui.context_menu_at.take().is_some() {
            self.sonder();
            return;
        }
        // La fenêtre des liens, ouverte par un geste choisi (LIEN-3, fiche 102).
        if self.fermer_la_fenetre_des_liens() {
            return;
        }
        // Un rectangle qu'on trace, puis un gabarit ou une grille qui suivent le curseur
        // attendent encore qu'on les pose : Échap y renonce, un à la fois (TRACE-1).
        if self.renoncer_a_poser() {
            return;
        }
        // Puis le rideau, qui ramène au focus de sa membrane (RIDEAU-2) ; puis le focus, où l'on
        // est entré par un geste choisi (FOCUS-1, fiche 95).
        if self.revenir_a_la_membrane() || self.sortir_de_la_membrane() {
            return;
        }
        // Puis le mode zen, où l'on est entré par F11 — comme dans Glucose Tauri (ZEN-1).
        if self.ui.zen {
            self.basculer_le_mode_zen();
            return;
        }
        // Échap rend toujours l'outil Sélection, comme dans Glucose Tauri : c'est la
        // sortie du mode Pan où la barre d'espace fait entrer, et le seul geste qui ramène
        // à un état connu quel que soit l'outil courant.
        if self.lacher_l_outil() {
            return;
        }
        // Sans toast : la boîte reprend sa taille de départ sous les yeux de celui qui
        // vient d'appuyer. Un message qui décrit ce que l'œil enregistre est du bruit — la
        // même règle que pour l'ordre d'empilement.
        if self.annuler_l_opacite() {
            return;
        }
        // Un redimensionnement en cours s'annule avant tout ; puis, rien d'autre à renoncer,
        // Échap lâche ce qui est choisi (CHOIX-2, fiche 294 ; 🐞 64) : la sélection se défait
        // au clavier, et `Ctrl+Z` la rend.
        if self.cancel_resize() {
            return;
        }
        // Un mot allumé s'éteint d'abord : ce qui est choisi reste (fiche 714).
        if self.eteindre_le_mot() {
            return;
        }
        if self.store.compte_de_la_selection() > 0 {
            self.store.clear_selection();
            self.sonder();
        }
    }

    /// `Espace` bascule sur l'outil Pan — et y reste.
    ///
    /// C'est le geste de Glucose Tauri (`App.tsx` : `setActiveTool("pan")` sur la touche,
    /// aucun `keyup` pour le défaire), et c'est un mode, pas un maintien : on en sort par
    /// `V` ou `Échap`. Tenir la barre pendant qu'on déplace une carte de l'autre main est
    /// intenable sur un pavé tactile, où le pan est justement le geste le plus fréquent.
    ///
    /// Le bascule fait disparaître l'état `space_pressed` : le mode Pan était dit deux
    /// fois, par une touche tenue **et** par un outil, et deux vérités pour un seul fait
    /// finissent toujours par diverger.
    pub(crate) fn enter_pan_mode(&mut self) {
        self.ui.active_tool = ActiveTool::Pan;
        // Comme Tauri : entrer en navigation lâche ce qu'on tenait. Un pan n'agit sur
        // rien, garder une sélection sous le curseur n'inviterait qu'à la déplacer par
        // mégarde au retour.
        self.store.clear_selection();
        self.update_cursor();
        self.sonder();
    }
    /// Les chiffres posent le **prédicat sémantique** des flèches sélectionnées (PRED-1).
    ///
    /// `1` à `6` dans l'ordre de [`ArrowPredicate::ALL`], `0` retire. Sans modificateur, et
    /// sur toute la sélection d'un coup : c'est le geste qu'il faut pour annoter un graphe,
    /// où l'on qualifie des dizaines de liens à la suite. Un menu à six entrées, ouvert et
    /// refermé à chaque flèche, coûterait trois gestes là où celui-ci en demande un.
    ///
    /// Rend `false` quand aucune flèche n'est sélectionnée — l'accord passe alors à sa commande
    /// suivante (le signet de vue), au lieu d'avaler la touche pour rien.
    pub(crate) fn qualifier_les_fleches(&mut self, rang: Option<u8>) -> bool {
        // Le rang d'un chiffre **est** le rang du prédicat (`ArrowPredicate::rank`) : la
        // touche, la couleur et le sigle désignent donc tous le même par le même nombre.
        let predicat = rang.and_then(|r| ArrowPredicate::ALL.get(usize::from(r).checked_sub(1)?));
        // Les **flèches** de la sélection, demandées au modèle, et non toute la sélection :
        // sans quoi la transaction s'ouvrirait avant de savoir s'il y a quelque chose à
        // écrire, et un chiffre tapé sur une carte marquerait le document comme modifié
        // alors que rien ne l'est.
        let fleches: Vec<String> = self
            .store
            .selected_arrows()
            .iter()
            .map(|a| a.id().to_string())
            .collect();
        if fleches.is_empty() {
            return false;
        }
        let board = self.store.project.active_board_id.clone();
        self.store.begin_live_edit();
        self.store
            .set_arrow_predicate(&board, &fleches, predicat.copied());
        self.store.end_live_edit();
        // **Sans toast** : le sigle apparaît, change de couleur ou disparaît sous les yeux de
        // celui qui vient d'appuyer. Un message qui décrit ce que l'œil enregistre est du
        // bruit — la même règle que pour `Échap` et pour l'ordre d'empilement.
        self.sonder();
        true
    }

    /// **Annule le dernier geste** — `Ctrl+Z`, ou deux doigts touchés (GESTES-1). Dans le texte
    /// qu'on écrit, la dernière frappe, mot par mot.
    pub(crate) fn annuler(&mut self) {
        if self.editing_session.is_some() {
            self.apply_text_command(super::text_edit::keys::Command::Undo, false);
            self.sonder();
            return;
        }
        // Le geste le plus récent est-il un choix ? Alors `Ctrl+Z` rend la sélection d'avant (CHOIX-2).
        if self.store.annuler_un_choix() || self.defaire_la_reparation() {
            self.sonder();
            return;
        }
        self.annuler_un_geste();
    }

    /// Défait le dernier geste du document, quoi qu'on ait choisi depuis.
    pub(crate) fn annuler_un_geste(&mut self) {
        let rideau = self.rideau_regarde();
        self.compter_les_glucose_anciens();
        let pas = self.store.undo_depth();
        let done = self.defaire_sans_perdre_la_vue();
        self.rendre_le_focus_quitte(rideau);
        self.toast_if(done, "Annuler");
        self.dire_le_pas_perdu(!done && self.store.undo_depth() < pas, "défaire");
        self.dire_la_pile_vide(pas);
        self.sonder();
    }

    /// **Rétablit** ce que l'annulation a défait — `Ctrl+Y`, ou trois doigts touchés.
    pub(crate) fn retablir(&mut self) {
        if self.editing_session.is_some() {
            self.apply_text_command(super::text_edit::keys::Command::Redo, false);
            self.sonder();
            return;
        }
        if self.store.refaire_un_choix() || self.refaire_la_reparation() {
            self.sonder();
            return;
        }
        let rideaux = self.rideaux_du_focus();
        self.compter_les_glucose_anciens();
        let pas = self.store.redo_depth();
        let done = self.store.redo();
        self.rouvrir_le_rideau_rendu(&rideaux);
        self.renderer.glissements.poser_tout();
        self.toast_if(done, "Rétablir");
        self.dire_le_pas_perdu(!done && self.store.redo_depth() < pas, "refaire");
        self.sonder();
    }

    /// Dans un canevas partagé, ma pile part de mon entrée : ce que j'y ai rapporté d'une absence n'y est pas (686).
    fn dire_la_pile_vide(&mut self, pas: usize) {
        if pas == 0 && self.store.partage.is_some() {
            let ou = entre_parentheses(&self.ui.clavier, Commande::TimeMachine);
            let dit = format!("Rien à annuler : ce qui précède est dans la Time Machine{ou}.");
            self.toast_if(true, &dit);
        }
    }

    /// Ce pas est parti sans rien faire : celui qui a supprimé ce qu'il touchait, par son nom s'il se sait.
    fn dire_le_pas_perdu(&mut self, parti: bool, verbe: &str) {
        let perdu = (self.store.partage.as_mut()).and_then(|p| p.pas_perdu.take());
        let dit = perdu.map(|p| rien_a_reprendre(&p, verbe));
        self.toast_if(parti, dit.as_deref().unwrap_or(PLUS_LA));
    }

    pub(crate) fn toast_if(&mut self, happened: bool, message: &str) {
        if happened {
            self.ui.show_toast(message);
        }
    }

    /// Déplace la sélection d'un cran au clavier, pour l'ajustement que la souris ne sait pas
    /// faire.
    ///
    /// Le pas est **l'unité du monde**, et `Maj` le multiplie par dix : deux gestes, aucune
    /// longueur à choisir. Une image verrouillée ne bouge pas — c'est `move_selected` qui le
    /// tient, et le clavier n'a pas à le savoir.
    pub(crate) fn nudge(&mut self, (dx, dy): (f64, f64), dix: bool) {
        let pas = if dix { NUDGE_DECADE } else { 1.0 };
        if self.store.compte_de_la_selection() == 0 {
            return;
        }
        let board = self.store.project.active_board_id.clone();
        // Un cran est un dépôt comme un autre (MEMB-1) : pousser une carte hors de sa membrane
        // la libère, dans le même geste.
        self.store.begin_live_edit();
        self.store.move_selected(&board, dx * pas, dy * pas);
        self.store.rattacher_la_selection(&board);
        self.store.end_live_edit();
        self.sonder();
    }

    /// **Aligne, distribue, normalise ou empile la sélection** (fiches 223 à 226, et EMPILER), en un
    /// seul geste ; la distribution prend l'écart du tiroir Ordonner, que la main y règle.
    pub(crate) fn ordonner(&mut self, commande: Commande) {
        let board = self.store.project.active_board_id.clone();
        let ecart = self.dock_manager.organize.gap;
        // Ce que le geste déplace glisse : la main n'a rien tiré, elle a demandé (🐞 59).
        let bouges = self.en_glissant(&board.clone(), |app| match commande {
            Commande::Aligner(sens) => app.store.aligner_la_selection(&board, sens.bord()),
            Commande::Distribuer(r) => app.store.distribuer_la_selection(&board, r, ecart),
            Commande::Normaliser(mesure) => app.store.normaliser_la_selection(&board, mesure),
            Commande::Empiler => app.store.empiler_la_selection(&board),
            _ => 0,
        });
        if bouges > 0 {
            self.sonder();
        }
    }

    /// Porte la sélection au premier ou au dernier plan de sa couche.
    ///
    /// Sans toast : le nœud passe devant, ou derrière, et cela **se voit**. Un message qui
    /// décrit ce que l'œil vient d'enregistrer est du bruit, pas une confirmation. S'il ne se verrait
    /// pas, rien ne bouge : un `Ctrl+Z` ne déferait rien qu'on ait vu (fiche 706).
    pub(crate) fn restack(&mut self, mv: StackMove) {
        let board = self.store.project.active_board_id.clone();
        if self.store.l_ordre_se_verrait(&board, mv)
            && self.store.move_selection_in_stack(&board, mv) > 0
        {
            self.sonder();
        }
    }

    /// Duplique la sélection entière.
    ///
    /// **Sans toast** : le double apparaît, décalé, sous les yeux de celui qui vient d'appuyer.
    /// Un message qui décrit ce que l'œil enregistre est du bruit — la règle de `Échap`, de
    /// l'ordre d'empilement et des prédicats, appliquée ici aussi. Le site a cédé sa place au
    /// compte-rendu du recadrage, qui dit ce que l'œil ne voit **pas** : une image restée
    /// telle quelle parce qu'elle n'a pas de bordure, ou pas encore de pixels.
    pub(crate) fn duplicate_selection(&mut self) {
        let board = self.store.project.active_board_id.clone();
        self.store.duplicate_selected(&board);
        self.sonder();
    }

    /// Supprime la sélection entière.
    ///
    /// Un geste, un endroit : la touche `Suppr` et le bouton de la barre d'action appellent
    /// la même fonction. Deux chemins vers un même geste finissent toujours par diverger —
    /// l'un oublie le toast, l'autre le `sonder`.
    ///
    /// **Elle se tait** : les nœuds disparaissent, et c'est tout ce qu'un « Supprimé » disait —
    /// comme un collage, qui se voit et se tait (fiche 51 § 2). Sa place est allée à `Ctrl+N`,
    /// qui avait quelque chose à dire (fiche 52).
    pub(crate) fn delete_selection(&mut self) {
        // Une zone de gabarit choisie se retire seule : les nœuds ne sont pas choisis avec elle.
        if self.retirer_la_zone_choisie() || self.retirer_la_case_choisie() {
            return;
        }
        // Ce qu'on y tapait part avec lui, et `Ctrl+Z` le rend.
        self.commit_editing();
        let board = self.store.project.active_board_id.clone();
        if !self.demander_avant_d_emporter(&board) {
            self.store.delete_selected(&board);
        }
        self.sonder();
    }

    /// Bascule le verrou des images sélectionnées (fiche 08 § 1.3).
    pub(crate) fn toggle_lock(&mut self) {
        let board = self.store.project.active_board_id.clone();
        if self.store.toggle_lock_selection(&board).is_none() {
            return;
        }
        // Rien à annoncer : le cadre rouge et le bouton « Verrouillé » le disent (fiche 676).
        self.sonder();
    }

    pub(crate) fn select_all(&mut self) {
        let Some(board) = self.store.active_board() else {
            return;
        };
        let img_ids = board.images.iter().map(|i| i.id.clone()).collect();
        let ann_ids = board
            .annotations
            .iter()
            .map(|a| a.id().to_string())
            .collect();
        self.store.set_selected_image_ids(img_ids);
        self.store.set_selected_annotation_ids(ann_ids);
    }

    /// Recentre la caméra PureRef sur l'origine, à l'échelle 1.
    /// **Cadrer** — `F` la sélection (tout, si rien n'est choisi), `Alt+F` tout (fiche 53 § 8 ;
    /// `Ctrl+F` jusqu'au 13/10, rendu à la recherche, fiche 65).
    ///
    /// Au début, `F` posait [`Viewport::default`], c'est-à-dire l'origine du monde à l'échelle
    /// un. L'utilisateur l'a dit sans détour : « ça ne ramène qu'au point 0 de la map, alors
    /// qu'il NE DEVRAIT PAS Y AVOIR DE POINT 0, c'est un canva infini ». Ce que la touche doit
    /// répondre est « où sont mes affaires » — le cadrage du contenu, atteint par un vol pour
    /// qu'on voie d'où l'on vient. Le 07/10, il a été demandé que `F` regarde **ce qu'on a choisi**,
    /// comme le « cadrer la sélection » de Maya et d'Unity, et que tout cadrer passe à `Ctrl+F` —
    /// puis à `Alt+F` le 13/10, `Ctrl+F` revenant à la recherche.
    ///
    /// La taille est celle de la fenêtre, ou celle de sa naissance quand elle n'existe pas : une
    /// épreuve joue la touche sans fenêtre.
    pub(crate) fn cadrer(&mut self, la_selection: bool) {
        let (largeur, hauteur) = self.taille_de_la_fenetre();
        let ecran = glucose_core::membrane_focus::ScreenSize {
            width: f64::from(largeur),
            height: f64::from(hauteur - crate::ui::neuve::rangee::prise_au_bas(&self.ui)),
        };
        let bandeau = f64::from(self.ui.header_height());
        if la_selection {
            self.cadrer_sur_la_selection(ecran, bandeau);
        } else {
            self.cadrer_sur_le_contenu(ecran, bandeau);
        }
    }

    /// **Regarder l'image suivante, ou la précédente** (fiche 232) : l'image voisine, dans
    /// l'ordre d'ajout, devient la seule choisie et la vue la cadre.
    pub(crate) fn regarder_l_image_voisine(&mut self, vers: glucose_core::store::Voisine) {
        let tableau = self.store.project.active_board_id.clone();
        if let Some(id) = self.store.image_voisine(&tableau, vers) {
            self.store.select_image(id, false);
            self.cadrer(true);
        }
    }
}

mod touches;

#[cfg(test)]
mod choix_tests;
#[cfg(test)]
mod tests;
