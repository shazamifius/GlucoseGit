//! **🐞 170 — une seule porte par laquelle un projet devient le document courant** (fiche 404).
//!
//! Trois chemins en recopiaient la suite : l'ouverture d'un fichier (`disque.rs`), l'import d'un
//! document Tauri (`import.rs`), le document neuf ou la base d'un canevas partagé qu'on rejoint
//! (`nouveau.rs`). Les copies avaient divergé : la troisième n'ajustait pas les textes, et un
//! canevas rejoint pouvait montrer des textes qui débordent de leur membrane. Chacun garde ici ce
//! qui lui est propre (son fichier, son écriture, son titre) ; ce qui fait d'un projet le document
//! courant ne s'écrit qu'une fois.

use crate::app::GlucoseApp;
use glucose_core::store::journal::Provenances;
use glucose_core::types::Project;
use std::collections::HashSet;

/// **Ce que l'histoire d'un document sait de lui** au-delà de son état : ce que les agents y ont
/// posé (MAIN-1) et qui a écrit quoi (MCP-AUTEUR). Vide pour un import, un document neuf ou
/// une base reçue : rien ne l'a lu.
#[derive(Default)]
pub(crate) struct Memoire {
    pub des_agents: HashSet<String>,
    pub provenances: Provenances,
}

/// **Ce que l'adoption a remis d'aplomb.** `change` : l'état affiché n'est plus celui qu'on a lu, et l'histoire devra l'apprendre
/// (🐞 239). Chacun de ceux qui changent le document le dit ; le comparer à l'original demandait d'en garder une copie entière.
pub(crate) struct Remis {
    /// Les sujets disparus, ou d'un poids aberrant.
    pub repares: usize,
    pub change: bool,
}

impl GlucoseApp {
    /// **Le document qu'on quitte** s'écrit une dernière fois ; s'il n'a pas pu, son écriture
    /// s'abandonne ici — le toast l'a dit — plutôt que de retenir le suivant. Ses objets (images,
    /// vidéos) ne sont plus à personne.
    pub(crate) fn quitter_le_document(&mut self) {
        // Avant que son fichier se ferme : c'est sous lui qu'on la retrouve.
        self.laisser_la_discussion();
        if std::mem::take(&mut self.disque.sans_le_garder) {
            // Ce qui n'est pas encore confié l'est d'abord : resté dans la file, il ferait naître un brouillon.
            self.terminer_les_gestes_en_cours();
            self.consigner();
            self.lacher_le_document();
        }
        if !self.fermer_le_document() {
            self.disque.ecriture = None;
        }
        self.le_partage_s_arrete_avec_son_document();
        self.disque.sans_fichier.oublier();
        self.disque.arrivee_a_dire = false;
        self.lancement.agents.absences.clear();
        self.disque.intouchable = None;
        self.disque.poussees_du_passe = None;
        // Sa vignette se refait sur un autre fil, du fichier qu'il vient de laisser (RECENTS-3).
        let document = self.project_path.as_deref();
        self.disque.recents.vignettes.quitter(document);
        // Ses pixels s'en vont avec lui (🐞 223) : le suivant peut nommer un même chemin.
        for cle in self.disque.objets.vider() {
            self.renderer.magasin.quitter(&cle);
        }
        self.oublier_ce_qui_attendait();
    }

    /// **Fait de `projet` le document courant**, et rend ce que le chargement y a changé.
    ///
    /// Le chargement vide l'annulation (JRN-2) ; ce qu'il a mis dans la file de sortie
    /// n'appartient à personne. Puis chaque texte prend la hauteur de son texte, et pousse sa
    /// membrane s'il grandit (TEXT-FIT-1 et 2) : une normalisation hors du journal, la même pour
    /// les trois chemins. Pour un canevas rejoint, elle ne change rien quand celui qui partage
    /// l'a déjà faite (la même mesure, la même police).
    pub(crate) fn adopter_le_projet(&mut self, projet: Project, memoire: Memoire) -> Remis {
        if let Some(s) = self.editing_session.take() {
            self.noter_une_saisie_perdue(&s);
        }
        self.historique_du_texte.oublier();
        self.selection_box = None;
        self.dock_manager.domains.reset();
        let repares = self.store.load_project(projet);
        self.store.journal.des_agents = memoire.des_agents;
        self.store.journal.provenances = memoire.provenances;
        self.store.journal.prendre_les_ecrits();
        self.store.retenir_les_noms_donnes();
        self.reconnaitre_ce_qui_est_d_ici();
        let change = self.fit_all_text_cards() || self.store.remis_d_aplomb;
        self.store.bump_version();
        Remis { repares, change }
    }
}

#[cfg(test)]
mod change_740_tests;
#[cfg(test)]
mod tests;
