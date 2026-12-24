//! **`Ctrl+N` : un nouveau document vierge** (fiche 51 § 4).
//!
//! Glucose Rust n'avait aucun moyen d'en commencer un : ni raccourci, ni entrée. Il fallait
//! fermer et relancer — et le lancement rouvrait le dernier travail.
//!
//! # Rien ne se perd
//!
//! Le document qu'on quitte passe par la même porte qu'avant d'en ouvrir un autre
//! ([`GlucoseApp::laisser_puis`]) : un document nommé s'écrit déjà geste après geste et
//! se quitte sans un mot ; du travail **sans nom** pose la question habituelle (BROUILLON-1),
//! et « Annuler » ne change rien.
//!
//! # Vierge
//!
//! Un tableau vide, sans carte d'accueil : l'accueil est pour le premier lancement, pas pour
//! un document qu'on vient de demander. Il n'a pas de fichier tant qu'on n'y a rien fait ; son
//! premier geste fera naître son brouillon, comme pour le document du lancement.

use crate::app::GlucoseApp;

impl GlucoseApp {
    /// `Ctrl+N`, et l'entrée « Nouveau document » du menu.
    ///
    /// # NOUVEAU-1 — `Ctrl+N` demande toujours
    ///
    /// Un document nommé se quittait sans un mot : chaque geste y est déjà écrit. Juste, mais son
    /// essai du 07/10 l'a lu comme un travail perdu, et un message après coup ne suffisait pas :
    /// *« si on fait Ctrl+N accidentellement, que ça ne swappe pas instantanément, mais qu'on
    /// voie une popup : voulez-vous créer un nouveau document ? »*. Un raccourci se tape par
    /// erreur ; la question rattrape l'erreur avant qu'elle ait lieu.
    ///
    /// Un travail sans nom à enregistrer pose déjà la sienne (BROUILLON-1) — enregistrer, ne pas
    /// enregistrer, annuler —, qui vaut confirmation : deux boîtes de suite seraient de trop.
    pub fn nouveau_document(&mut self) {
        self.terminer_les_gestes_en_cours();
        self.consigner();
        if self.is_dirty() || self.refus_du_disque().is_some() {
            self.laisser_puis(crate::persist::close::Ensuite::Vierge);
            return;
        }
        let question = self.question_du_nouveau_document();
        self.demander(question, crate::ui::question::Suite::NouveauDocument);
    }

    /// La question de NOUVEAU-1 : « Créer » d'abord, ou rien ne change.
    fn question_du_nouveau_document(&self) -> crate::ui::question::Question {
        use crate::ui::question::{Question, Reponse};
        let texte = match self.project_path {
            Some(_) => format!(
                "« {} » est enregistré : il reste où il est, et se rouvre par Ouvrir.",
                self.document_label()
            ),
            None => String::new(),
        };
        Question {
            titre: "Créer un nouveau document ?".into(),
            texte,
            choix: vec![
                ("Créer".into(), Reponse::Oui),
                ("Annuler".into(), Reponse::Annuler),
            ],
            ..Default::default()
        }
    }

    /// Fait d'un document vierge le document courant. Séparée de la question pour se
    /// vérifier sans dialogue.
    pub(crate) fn adopter_un_document_vierge(&mut self) {
        let vierge = glucose_core::types::Project::new(crate::chemins::NOM_D_UN_DOCUMENT_NEUF);
        self.adopter_ce_projet(vierge);
    }

    /// **Fait de ce projet le document courant**, sans fichier tant qu'on n'y a rien fait : un
    /// document vierge, ou la base d'un canevas partagé qu'on rejoint (CLIENT-1, fiche 117).
    pub(crate) fn adopter_ce_projet(&mut self, projet: glucose_core::types::Project) {
        self.quitter_le_document();
        self.adopter_le_projet(projet, super::adopter::Memoire::default());
        self.disque.depart = Some(self.store.project.clone());
        self.disque.a_sceller.clear();
        self.project_path = None;
        self.saved_version = self.store.version;
        self.suivre_le_document();
        self.sync_window_title();
        self.sonder();
    }
}

#[cfg(test)]
mod tests;
