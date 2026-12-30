//! Undo/Redo — la sémantique des gestes, par-dessus le journal d'éditions.
//!
//! Le stockage est délégué à [`journal::Journal`]. Ce module ne garde que ce qui relève du
//! store : ce qui fait un geste, et les invariants qu'un pas d'annulation doit tenir.
//!
//! # INVARIANT UNDO-1 — la caméra ne bouge pas
//!
//! Annuler un déplacement ne doit jamais téléporter l'utilisateur ailleurs dans le document.
//!
//! Il n'y a **rien à faire** pour le tenir : une entrée du journal ne touche que les éléments
//! qu'elle a modifiés, et la caméra n'est pas dans son périmètre. Tant que l'undo restaurait
//! un document complet, il fallait au contraire capturer la vue avant chaque pas et la
//! réappliquer après — c'est ce que faisait `preserve_view`, partie avec le dernier snapshot.
//! L'invariant a cessé d'être une réparation pour devenir une propriété.
//!
//! # INVARIANT NAV-1 — la navigation ne pointe pas dans le vide
//!
//! Celui-là, en revanche, demande un geste : voir [`Store::settle_navigation`].

use super::journal::{Edit, Transaction};
use super::{build_folder_stack, Store};
use crate::monde::Ramenes;

/// **SELECTION-1 — ce qu'un geste appliqué retire sort de la sélection** (fiche 117). Un pas
/// d'annulation, ou le geste d'un autre participant, peut retirer le nœud qu'on avait choisi : la
/// sélection ne pointe jamais dans le vide (la règle de NAV-1, pour le choix). Au coût du geste
/// (JRN-1) : on ne regarde que ce qu'il retire, jamais le document.
pub(super) fn oublier_les_retires(store: &mut Store, geste: &Transaction) {
    // Le résultat net : un nœud retiré puis remis (le rebase défait et refait les gestes en
    // attente) reste choisi.
    let mut retires: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for e in &geste.edits {
        let (id, present) = match e {
            Edit::Image { slot, .. } => (
                slot.after
                    .as_deref()
                    .or(slot.before.as_deref())
                    .map(|i| i.id.as_str()),
                slot.after.is_some(),
            ),
            Edit::Annotation { slot, .. } => (
                slot.after
                    .as_deref()
                    .or(slot.before.as_deref())
                    .map(|a| a.id()),
                slot.after.is_some(),
            ),
            Edit::Folder { slot, .. } => (
                slot.after
                    .as_deref()
                    .or(slot.before.as_deref())
                    .map(|f| f.id.as_str()),
                slot.after.is_some(),
            ),
            _ => continue,
        };
        match (id, present) {
            (Some(id), true) => {
                retires.remove(id);
            }
            (Some(id), false) => {
                retires.insert(id);
            }
            (None, _) => {}
        }
    }
    if retires.is_empty() {
        return;
    }
    store
        .selected_image_ids
        .retain(|id| !retires.contains(id.as_str()));
    store
        .selected_annotation_ids
        .retain(|id| !retires.contains(id.as_str()));
    store
        .selected_folder_ids
        .retain(|id| !retires.contains(id.as_str()));
}

impl Store {
    /// Profondeur de la pile d'annulation, en nombre de gestes.
    pub fn undo_depth(&self) -> usize {
        self.profondeurs_partagees()
            .map_or_else(|| self.journal.depth(), |(d, _)| d)
    }

    /// **Le rang du sommet de la pile d'annulation** (fiche 334) : ce qui s'est fait hors de la
    /// pile — réparer le fichier — s'y place à ce rang, et `Ctrl+Z` le défait quand il y revient,
    /// même quand la pile, pleine, garde la même profondeur.
    pub fn rang_d_annulation(&self) -> u64 {
        self.profondeurs_partagees()
            .map_or_else(|| self.journal.rang(), |(d, _)| d as u64)
    }

    /// Nombre de gestes rétablissables.
    pub fn redo_depth(&self) -> usize {
        self.profondeurs_partagees()
            .map_or_else(|| self.journal.redo_depth(), |(_, r)| r)
    }

    /// Vrai pendant un geste continu (glisser, frappe de texte).
    pub fn in_live_edit(&self) -> bool {
        self.journal.is_open()
    }

    /// Ouvre une transaction : tout ce qui suit jusqu'à `end_live_edit` forme un seul geste.
    ///
    /// La version n'avance pas ici : rien n'a encore changé. C'est `end_live_edit` qui la
    /// fait avancer, une fois le geste écrit ; et un geste abandonné (`cancel_live_edit`) ou
    /// resté immobile ne la touche pas — le document n'est pas « modifié » pour un clic.
    ///
    /// **Saisir une carte ne coûte plus rien.** Tant qu'un site savait seulement se décrire
    /// par un état complet, l'ouverture d'un geste posait un filet : un clone du document,
    /// soit 333 ms sur un million de nœuds, payées au moment même où la main se ferme sur
    /// l'objet. Tous les sites décrivant désormais ce qu'ils changent, le filet n'a plus
    /// d'objet et l'ouverture est en temps constant.
    pub fn begin_live_edit(&mut self) {
        self.retenir_les_arretees();
        self.journal.begin();
    }

    /// Ferme le geste, et publie une version **s'il a écrit quelque chose** : un clic qui n'a
    /// rien bougé n'a pas changé le document, et tout ce qui suit la version — l'état
    /// « modifié », l'index, les panneaux, les itinéraires des flèches — n'a rien à refaire.
    pub fn end_live_edit(&mut self) {
        // Les pas d'un glisser deviennent une seule translation, du départ à l'arrivée.
        self.clore_le_glisser();
        self.rendre_les_places();
        self.donner_leur_cle_aux_sorties();
        self.nommer_ce_que_le_geste_deplace();
        if self.journal.end() {
            self.geste_ecrit();
        }
    }

    /// FONDRE-145 : ferme le geste sous une étiquette — les pas d'une même saisie se fondent en un
    /// seul Ctrl+Z (`journal/pas.rs`), dans un canevas partagé aussi (sa pile par main :
    /// `Participation::empiler`).
    pub fn end_live_edit_etiquete(&mut self, etiquette: super::journal::Etiquette) {
        self.clore_le_glisser();
        self.rendre_les_places();
        self.donner_leur_cle_aux_sorties();
        self.nommer_ce_que_le_geste_deplace();
        if self.journal.end_etiquete(etiquette) {
            self.geste_ecrit();
        }
    }

    /// Abandonne la transaction live en cours (`Échap` pendant un geste).
    ///
    /// Le document revient à l'état d'avant `begin_live_edit`, et le geste ne laisse
    /// **aucune** trace dans la pile : rien de nouveau à annuler, et ce qui restait à
    /// rétablir l'est toujours — le document étant exactement celui d'avant, l'histoire
    /// alternative reste valide. La sélection est conservée — les nœuds existent toujours —
    /// et la caméra aussi (UNDO-1). La version ne bouge pas : le document est exactement
    /// celui de la version courante, que les index connaissent déjà. Rend `false` hors
    /// transaction.
    pub fn cancel_live_edit(&mut self) -> bool {
        if !self.journal.is_open() {
            return false;
        }
        // La transaction porte tout ce que le geste a écrit : la défaire suffit, et il n'y a
        // rien d'autre à retirer de la pile puisqu'un geste ouvert n'y a encore rien déposé.
        //
        // Tant qu'un filet était posé à l'ouverture, il fallait aussi le dépiler ici. Le
        // faire aujourd'hui défaireait le geste *précédent* — c'est exactement ce qu'a
        // attrapé test_cancel_live_edit_restores_the_document_and_leaves_no_undo_entry.
        // Un glisser rend d'abord chaque départ exact ; le journal défait le reste.
        self.abandonner_le_glisser();
        let abandonne = self.journal.cancel(&mut self.project);
        self.settle_navigation();
        abandonne
    }

    /// Consigne une édition, et publie la nouvelle version du document — si l'édition change
    /// quelque chose : **la version avance exactement quand le journal publie**.
    ///
    /// **La version n'avance pas pendant un geste continu.** Elle dit à l'extérieur — index
    /// spatiaux, rendu, autosave — que le document a changé ; pendant un glisser, le
    /// changement n'est publié qu'au relâchement, par `end_live_edit`. Un geste abandonné en
    /// route ne doit donc laisser aucune trace, pas même un numéro de version consommé.
    pub(super) fn record_edit(&mut self, edit: crate::store::journal::Edit) {
        if self.refuser_au_lecteur(std::slice::from_ref(&edit)) {
            return;
        }
        if !self.journal.is_open() {
            // Une photo qui sort du disque prend sa clé dans ce même geste.
            // Un tableau, un dossier ou une membrane, le nom de l'endroit où il est.
            if matches!(
                edit,
                Edit::Image { .. }
                    | Edit::Board { .. }
                    | Edit::Folder { .. }
                    | Edit::Annotation { .. }
            ) {
                return self.record_as_one_gesture(vec![edit]);
            }
            self.retenir_les_arretees();
        }
        if self.journal.record(edit) {
            self.geste_ecrit();
        }
    }

    /// Enregistre plusieurs éditions comme **un seul geste** annulable.
    ///
    /// Respecte une transaction déjà ouverte : pendant un glisser, tout reste un geste unique.
    /// Une liste vide ne laisse aucune trace — une suppression qui ne supprime rien n'est pas
    /// un geste.
    pub(super) fn record_as_one_gesture(&mut self, edits: Vec<crate::store::journal::Edit>) {
        if !edits.is_empty() && !self.refuser_au_lecteur(&edits) {
            self.enregistrer_un_geste(edits, true);
        }
    }

    /// Le même, une fois permis ; `revient` : ce que ses nœuds avaient poussé reprend sa place.
    fn enregistrer_un_geste(&mut self, edits: Vec<crate::store::journal::Edit>, revient: bool) {
        let already_open = self.journal.is_open();
        if !already_open {
            self.retenir_les_arretees();
            self.journal.begin();
        }
        for edit in edits {
            self.journal.record(edit);
        }
        if already_open {
            return;
        }
        if revient {
            self.rendre_les_places();
        }
        self.donner_leur_cle_aux_sorties();
        self.nommer_ce_que_le_geste_deplace();
        if self.journal.end() {
            self.geste_ecrit();
        }
    }

    /// Applique une transformation en bloc au board, et consigne ce qu'elle a changé.
    ///
    /// Les algorithmes de mise en page (le panneau ORDONNER) déplacent
    /// des dizaines d'éléments d'un coup sans dire lesquels. Plutôt que de leur demander de
    /// se décrire, on photographie les listes avant, on les laisse travailler, et on compare.
    /// Seuls les éléments réellement modifiés entrent au journal.
    ///
    /// Le coût de la comparaison est en O(n) sur le board — ce qui est conforme à JRN-1,
    /// puisque le geste peut légitimement toucher tout le board.
    ///
    /// Si la transformation change le **nombre** d'éléments, les rangs ne se correspondent
    /// plus : le geste s'enregistre alors comme ce qu'il est, **le tableau entier** avant et
    /// après. C'est conforme à JRN-1 — la modification est de cette taille. Vider le journal,
    /// comme c'était fait, laissait une modification que l'histoire du disque n'aurait jamais
    /// écrite (JRN-5).
    pub fn mutate_board_layout<F: FnOnce(&mut crate::types::Board)>(
        &mut self,
        board_id: &str,
        f: F,
    ) {
        use crate::store::journal::{Edit, Slot};

        let Some(rang) = self.project.boards.iter().position(|b| b.id == board_id) else {
            return;
        };
        let b = &mut self.project.boards[rang];
        let bid = b.id.clone();
        let images_before = b.images.clone();
        let anns_before = b.annotations.clone();
        let avant = (b.images.len(), b.annotations.len());

        f(b);

        if (b.images.len(), b.annotations.len()) != avant {
            let mut ancien = b.clone();
            ancien.images = images_before;
            ancien.annotations = anns_before;
            let nouveau = b.clone();
            self.record_edit(Edit::Board {
                slot: Slot::changed(rang, ancien, nouveau),
            });
            return;
        }

        let mut edits = Vec::new();
        for (i, (was, now)) in images_before.iter().zip(b.images.iter()).enumerate() {
            if was != now {
                edits.push(Edit::Image {
                    board: bid.clone(),
                    slot: Slot::changed(i, was.clone(), now.clone()),
                });
            }
        }
        for (i, (was, now)) in anns_before.iter().zip(b.annotations.iter()).enumerate() {
            if was != now {
                edits.push(Edit::Annotation {
                    board: bid.clone(),
                    slot: Slot::changed(i, was.clone(), now.clone()),
                });
            }
        }
        self.record_as_one_gesture(edits);
    }

    /// **Applique une transaction venue d'ailleurs comme un seul geste** — le retour dans le
    /// temps (HISTOIRE-3) : « restaurer cet état » est un geste comme un autre — annulable, écrit dans l'histoire.
    ///
    /// **Le geste est la différence entre l'avant et l'après, jamais le chemin** (🐞 283) : `t` est la suite des gestes qui
    /// ont suivi, retournés ; ce qu'on a écrit puis effacé en route n'est dans aucun des deux états, et n'a pas à être
    /// dit — dans un canevas partagé, il partait chez les autres.
    ///
    /// Atomique : la transaction s'applique entièrement, sur une copie du document, ou pas du
    /// tout. Rend `false` si une de ses éditions ne s'applique pas, si un lecteur la demande, ou pendant un geste ouvert.
    #[must_use = "un refus se lit : ce qui n'a pas pu s'appliquer serait perdu sans un mot"]
    pub fn appliquer_comme_un_geste(&mut self, t: crate::store::journal::Transaction) -> bool {
        if t.is_empty() || self.journal.is_open() {
            return false;
        }
        let mut essai = self.project.clone();
        if !t.apply(&mut essai) {
            return false;
        }
        let voulu = self.le_passe_au_present(essai.clone());
        let t = match crate::store::journal::difference(&self.project, &voulu) {
            Some(difference) => difference,
            // Un document abîmé : seul le chemin y mène, et il ne part pas chez les autres.
            None if self.partage.is_none() && voulu == essai => t,
            None => return false,
        };
        self.project = voulu;
        self.laisser_a_dire(Ramenes::default());
        // Un nœud revient d'une session passée : son numéro n'est plus à donner (ID-1, 🐞 338).
        self.resync_next_id();
        // Restaurer peut retirer ce qu'on avait choisi : la sélection ne pointe jamais dans le
        // vide, comme après un Ctrl+Z (sinon « 1 sélectionné » reste affiché sur un fantôme).
        oublier_les_retires(self, &t);
        let refuse = self.refuser_au_lecteur(&t.edits);
        if !refuse {
            self.enregistrer_un_geste(t.edits, false);
        }
        self.settle_navigation();
        !refuse
    }

    /// **Applique ces éditions par le nom de ce qu'elles touchent**, en un geste : le retour dans la salle. Leurs rangs sont
    /// ceux d'un document où deux nœuds posés en même temps ont pu se ranger autrement qu'ici ; par le rang, une seule qui
    /// ne trouvait pas son nœud faisait rejeter tout ce qu'on avait écrit loin d'elle (🐞 259).
    pub(super) fn appliquer_par_le_nom(&mut self, edits: Vec<crate::store::journal::Edit>) {
        use crate::store::journal::partage::{EditionPartagee, GestePartage};
        let editions = edits.into_iter().map(EditionPartagee::Telle).collect();
        let faite = GestePartage { editions }
            .appliquer(&mut self.project)
            .realisee;
        self.laisser_a_dire(Ramenes::default());
        oublier_les_retires(self, &faite);
        if !faite.edits.is_empty() && !self.refuser_au_lecteur(&faite.edits) {
            self.enregistrer_un_geste(faite.edits, false);
        }
        self.settle_navigation();
    }

    pub fn can_undo(&self) -> bool {
        self.undo_depth() > 0
    }

    pub fn can_redo(&self) -> bool {
        self.redo_depth() > 0
    }

    pub fn undo(&mut self) -> bool {
        self.step(true)
    }

    pub fn redo(&mut self) -> bool {
        self.step(false)
    }

    /// Un pas d'annulation, dans un sens ou dans l'autre.
    fn step(&mut self, backward: bool) -> bool {
        // Sur un canevas partagé, chacun défait les siens, par le nom.
        let fait = match self.partage {
            Some(_) => self.pas_partage(backward),
            None => self.pas_d_ici(backward),
        };
        if fait {
            self.noter_le_passage_du_pas();
        }
        fait
    }

    fn pas_d_ici(&mut self, backward: bool) -> bool {
        let regarde = self.project.active_board_id.clone();
        let moved = if backward {
            self.journal.undo(&mut self.project)
        } else {
            self.journal.redo(&mut self.project)
        };
        if !moved {
            return false;
        }
        if let Some(geste) = self.journal.dernier_publie().cloned() {
            oublier_les_retires(self, &geste);
            self.garder_le_regard(regarde, &geste);
        }
        self.suivre_les_poussees();
        self.laisser_a_dire(Ramenes::default());
        self.settle_navigation();
        self.bump_version();
        // Défaire une reprise laisse l'étirée comme on l'a voulue : elle n'est plus arrêtée.
        self.retenir_les_arretees();
        true
    }

    /// **Un pas ne déplace le regard que si l'on est encore là où le geste l'avait mis** (🐞 465) : supprimer l'onglet B
    /// mène sur A, et le défaire y ramène ; mais parti voir C entre-temps, on y reste. Aller d'un onglet à l'autre ne
    /// s'écrit pas au journal : lui seul ne peut pas le savoir.
    fn garder_le_regard(&mut self, regarde: String, geste: &Transaction) {
        let depuis = geste.edits.iter().find_map(|e| match e {
            Edit::ActiveBoard { whole } => Some(&whole.before),
            _ => None,
        });
        let la = depuis.is_none_or(|d| *d == regarde);
        if !la && self.project.boards.iter().any(|b| b.id == regarde) {
            self.project.active_board_id = regarde;
        }
    }

    /// INVARIANT NAV-1 — après un pas d'annulation, la navigation ne pointe jamais dans le
    /// vide : le board actif existe, la pile de dossiers décrit le chemin qui y mène, et le
    /// domaine regardé est au catalogue (DOMAINE-1 : une lentille sur un domaine disparu
    /// estomperait tout le document).
    ///
    /// Un snapshot restaurait le document entier, caméra et board actif compris, et tenait
    /// donc cet invariant sans avoir à le nommer. Une entrée journalisée ne touche que les
    /// listes qu'elle a modifiées : annuler la création d'un dossier dans lequel on est
    /// entre-temps descendu supprime le sous-board sans rien dire à la navigation. C'est ce
    /// que ce rétablissement couvre — et c'est un invariant du store, pas une réparation
    /// propre au journal.
    pub(super) fn settle_navigation(&mut self) {
        let active_exists = self
            .project
            .boards
            .iter()
            .any(|b| b.id == self.project.active_board_id);
        if !active_exists {
            // Le tableau d'où l'on était entré, le plus proche qui existe encore — celui de la
            // membrane d'un rideau tout juste annulé (RIDEAU-2), le parent d'un dossier ; sinon
            // le premier.
            let existe = |id: &&String| self.project.boards.iter().any(|b| &b.id == *id);
            let parent = self.folder_stack.iter().rev().map(|(p, _)| p).find(existe);
            if let Some(id) = parent.or(self.project.boards.first().map(|b| &b.id)) {
                self.project.active_board_id = id.clone();
            }
        }
        self.folder_stack = build_folder_stack(&self.project.boards, &self.project.active_board_id);
        let regarde = |d: &str| self.project.domains.iter().any(|x| x.id == d);
        if !self.domaine_regarde.as_deref().is_some_and(regarde) {
            self.domaine_regarde = None;
        }
    }
}

#[cfg(test)]
#[path = "undo_singe_tests.rs"]
mod singe_tests;
