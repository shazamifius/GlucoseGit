//! La session d'édition d'une annotation : ouvrir, écrire, valider.
//!
//! Le **clavier** vit dans [`keys`], la **souris** dans [`super::text_mouse`], et le modèle de
//! sélection — mouvements, frontières de mots, écriture — dans [`glucose_core::text::selection`],
//! où il se teste sans écran.
//!
//! # EDIT-1 — une session ne connaît que sa sélection
//!
//! Il n'y a pas un curseur *et* une sélection : une sélection vide **est** le curseur (SEL-1).
//! Tant que les deux existaient séparément, chaque geste devait penser à mettre les deux à
//! jour, et le premier oubli laissait un surlignage fantôme derrière le curseur.

pub mod approcher;
mod code;
mod delogee;
pub mod geometry;
pub mod historique;
pub(crate) mod keys;
#[cfg(test)]
#[path = "text_edit/lecteur_tests.rs"]
mod lecteur_tests;
pub mod miroir;
mod montrer;
#[cfg(test)]
#[path = "text_edit/naissance_605_tests.rs"]
mod naissance_605_tests;
pub mod poussee;
#[cfg(test)]
#[path = "text_edit/titre_tests.rs"]
mod titre_tests;
#[cfg(test)]
#[path = "text_edit/une_a_la_fois_tests.rs"]
mod une_a_la_fois_tests;

use crate::app::GlucoseApp;
use crate::renderer::TextEditSession;
use glucose_core::text::Selection;
use glucose_core::types::Annotation;

impl GlucoseApp {
    /// Initialise une session d'édition in-place pour une annotation, curseur à la fin.
    pub fn start_text_edit(&mut self, ann_id: String, initial_text: String) {
        let fin = initial_text.len();
        self.start_text_edit_at(ann_id, initial_text, Selection::at(fin));
    }

    /// La même, avec une sélection choisie — ce qu'un clic ou un double-clic vient de désigner.
    pub fn start_text_edit_at(
        &mut self,
        ann_id: String,
        initial_text: String,
        selection: Selection,
    ) {
        // Un lecteur ouvre la saisie d'un nœud qui existe pour y choisir et copier, sans écrire
        // (LECTEUR-1, `apply_text_command`) ; celui qu'il voulait poser a été refusé.
        let tableau = &self.store.project.active_board_id;
        if self.store.lecteur_de(tableau)
            && self.store.project.annotation(tableau, &ann_id).is_none()
        {
            return;
        }
        // **Une saisie ouverte se valide avant qu'une autre s'ouvre** (🐞 364) : un texte posé pendant qu'on tapait dans un
        // autre prenait sa place, et cinq minutes de frappe partaient sans un mot. La même se garde telle quelle :
        // `initial_text` vient du document, qui n'a pas encore ce qui est tapé.
        if let Some(ouverte) = &self.editing_session {
            if ouverte.ann_id == ann_id {
                return;
            }
            let tableau = tableau.clone();
            self.commit_editing();
            // Vidée, la carte qu'on quitte s'en va, et ses flèches avec elle : rien ne s'ouvre dans le vide.
            if self.store.project.annotation(&tableau, &ann_id).is_none() {
                return;
            }
        }
        self.finir_de_choisir();
        // Un nom que Glucose a donné se remplace d'un mot, par où qu'on l'ouvre : on lisait « GroupePersonnages » (🐞 605).
        let selection = match super::tools::DE_NAISSANCE.contains(&initial_text.as_str()) {
            true => Selection::all(&initial_text),
            false => selection.clamped(&initial_text),
        };
        // **Le passe d'une saisie ne se prolonge pas dans une autre** (TEXTE-UNDO-1). Sans
        // cet oubli, annuler dans une carte y reposerait le texte d'une carte precedente --
        // et c'est la sorte de defaut qu'on ne comprend qu'apres avoir perdu du travail.
        self.historique_du_texte.oublier();
        self.ouvrir_la_poussee(&ann_id);
        self.montrer_ce_qu_on_ecrit(&ann_id, &initial_text);
        self.editing_session = Some(TextEditSession {
            ann_id,
            buffer: initial_text,
            selection,
            goal_x: None,
            blink_timer: std::time::Instant::now(),
            // Un curseur qui vient de naître est allumé : la phase zéro est la phase
            // visible, et la boucle de réveil prendra le relais à la demi-seconde.
            curseur_visible: true,
        });
        self.sonder();
    }

    /// **Autre chose va se poser au milieu de la frappe** (🐞 250) — un partage, un agent : ce qui est
    /// déjà écrit entre d'abord au document. Sans cela, sa hauteur seule faisait un geste à part, et un
    /// `Ctrl+Z` ne changeait qu'une taille. La saisie, elle, continue.
    pub(crate) fn poser_ce_qui_est_ecrit(&mut self) {
        let Some(s) = self.editing_session.as_ref() else {
            return;
        };
        let ferme = self.store.lecteur_de(&self.tableau_de_la_saisie());
        if s.buffer.trim().is_empty() || ferme || self.store.in_live_edit() {
            return;
        }
        let (id, texte) = (s.ann_id.clone(), s.buffer.clone());
        self.de_sa_main(|app| {
            app.store.begin_live_edit();
            app.ecrire_la_saisie(&id, &texte);
            app.store
                .end_live_edit_etiquete(app.etiquette_de_la_saisie());
        });
    }

    /// Le noyau écrit le texte **et** fait suivre les ancres des flèches qui y désignent un passage,
    /// dans ce même geste (FLECHE-4). Une membrane et une flèche vidées perdent leur texte, qui est
    /// optionnel ; une carte garde sa chaîne.
    fn ecrire_la_saisie(&mut self, id: &str, texte: &str) {
        let board = self.tableau_de_la_saisie();
        self.poussee.a_ecrit |= texte != self.poussee.depart;
        self.store.ecrire_le_texte(&board, id, texte);
        self.poussee.laisse = self.texte_au_document(&board, id);
        self.pas_de_la_saisie(id);
    }

    /// Cette saisie a changé quelque chose à ce que le document disait à son ouverture.
    pub(crate) fn la_saisie_a_ecrit(&self) -> bool {
        self.poussee.a_ecrit
    }

    /// Valide et persiste le texte édité dans le store.
    ///
    /// La saisie entière est **une** entrée d'undo (fiche 09 § 2.2) : `begin_live_edit`
    /// ouvre le geste, le texte puis la hauteur de la carte (TEXT-FIT-1) s'y écrivent, et il se
    /// referme sous le numéro de la saisie, qui le fond avec les pas écrits pendant qu'on tapait
    /// (POUSSER-145, [`poussee`]). Chaque écriture passe par le store, jamais par le board
    /// directement : tant que l'ouverture prenait un cliché du document, une écriture
    /// directe était couverte ; avec le journal d'éditions, elle est invisible — et c'est
    /// ainsi que la saisie de texte a cessé d'être annulable sans qu'aucun test ne le voie.
    pub fn commit_editing(&mut self) {
        self.text_drag = None;
        self.recueillir_le_clavier();
        if let Some(dit) = self.mots_d_un_autre() {
            self.prendre_les_mots_d_un_autre(dit);
        }
        let Some(session) = self.editing_session.take() else {
            return;
        };
        // Un lecteur n'a rien écrit (LECTEUR-1) : la saisie se ferme, rien ne s'enregistre — pas
        // même la hauteur que sa machine mesurerait autrement.
        let board = self.tableau_de_la_saisie();
        if self.store.lecteur_de(&board) {
            return self.noter_une_saisie_perdue(&session);
        }
        let is_empty = session.buffer.trim().is_empty();
        let is_text_card = self
            .store
            .project
            .annotation(&board, &session.ann_id)
            .is_some_and(|a| matches!(a, Annotation::Text { .. }));

        self.store.begin_live_edit();
        if is_empty && is_text_card {
            // Une carte de texte vidée disparaît — une suppression comme une autre.
            self.store.remove_annotations(&board, &[&session.ann_id]);
        } else {
            self.ecrire_la_saisie(&session.ann_id, &session.buffer);
            self.laisser_la_place(&board, &session);
        }
        self.store
            .end_live_edit_etiquete(self.etiquette_de_la_saisie());
    }
}
