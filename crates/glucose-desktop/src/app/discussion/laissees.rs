//! **DISCUSSION-3 — la conversation reste à son document** (🐞 522, fiche 693).
//!
//! Chaque message renvoie à Google toute l'histoire, avec tout ce que l'IA a lu. Un seul tiroir pour tous les documents
//! envoyait donc le premier avec le second. Ici, ce qui s'est dit, ce qu'on écrivait et la question en route restent au
//! document qu'on quitte ; l'autre s'ouvre sur un tiroir neuf, et revenir retrouve tout. Rien ne va sur le disque :
//! fermer Glucose les efface.
//!
//! # ARRÊTER-1 — arrêter veut dire que plus rien ne s'écrit, à l'instant (🐞 524)
//!
//! Le fil peut attendre Google deux minutes encore : on ne l'attend pas. Son canal se ferme, ce qu'il dirait n'est plus lu,
//! l'appel qu'il avait déposé ne se fait pas, et il ne redemande rien. La conversation repart du dernier tour fini
//! ([`Evenement::Tour`](crate::ia::discussion::Evenement::Tour)), où l'IA lit que sa demande est retirée. Quitter le document
//! arrête de la même façon.

use crate::app::GlucoseApp;
use crate::dock::discussion::{DiscussionUi, Message};
use crate::ia::discussion::{ajouter_la_question, Conversation};
use std::collections::HashMap;
use std::sync::atomic::Ordering;

/// Ce que l'IA lit d'une demande arrêtée : sans cela, elle la reprendrait avec la question suivante.
const RETIREE: &str = "(J'ai arrêté cette demande avant la fin : ne la reprends pas.)";

/// La discussion d'un document qu'on a quitté.
struct Laissee {
    ui: DiscussionUi,
    conversation: Option<Conversation>,
}

/// Celles des documents quittés, sous le fichier de chacun.
#[derive(Default)]
pub(crate) struct Laissees {
    par_document: HashMap<String, Laissee>,
    /// Un document vient de s'ouvrir : sa discussion est à reprendre, une fois qu'il sait quel est son fichier.
    arrivee: bool,
}

impl GlucoseApp {
    /// **Arrête la question en route**, à l'instant ; rend vrai s'il y en avait une.
    fn arreter_la_question(&mut self) -> bool {
        // Ce que le fil a déjà rapporté s'est fait : il se lit d'abord.
        self.suivre_la_discussion();
        let agents = &mut self.lancement.agents;
        let Some(en_route) = agents.discussion.take() else {
            return false;
        };
        en_route.arret.store(true, Ordering::SeqCst);
        if let Some(c) = agents.conversation.as_mut() {
            if !c.histoire.is_empty() {
                ajouter_la_question(&mut c.histoire, RETIREE);
            }
        }
        self.dock_manager.discussion.en_cours = None;
        true
    }

    /// **« Arrêter »**.
    pub(super) fn arreter_et_le_dire(&mut self) {
        if self.arreter_la_question() {
            let annuler = self.dire_annuler();
            self.dire_dans_la_discussion(Message::Note(format!(
                "Arrêté : plus rien ne s'écrit. Ce qui est déjà fait s'annule par {annuler}."
            )));
        }
    }

    /// **Le document se quitte** : sa discussion reste avec lui. Ce que la clé ouvre comme modèles suit, sans une ligne de
    /// ce qui s'est dit.
    pub(crate) fn laisser_la_discussion(&mut self) {
        if self.arreter_la_question() {
            self.dire_dans_la_discussion(Message::Note(
                "Arrêté : ce document s'est fermé avant la fin de la réponse.".into(),
            ));
        }
        let document = self.fichier_de_ce_document();
        let ui = self.dock_manager.discussion.laisser();
        let agents = &mut self.lancement.agents;
        let conversation = agents.conversation.take();
        agents.conversation = conversation.as_ref().map(Conversation::sans_histoire);
        agents.laissees.arrivee = true;
        if !(ui.messages.is_empty() && ui.entree.texte.is_empty()) {
            let laissee = Laissee { ui, conversation };
            agents.laissees.par_document.insert(document, laissee);
        }
    }

    /// **Le document qui vient de s'ouvrir retrouve la sienne**, s'il en avait une.
    pub(super) fn reprendre_la_discussion(&mut self) {
        if !std::mem::take(&mut self.lancement.agents.laissees.arrivee) {
            return;
        }
        let document = self.fichier_de_ce_document();
        let agents = &mut self.lancement.agents;
        let Some(laissee) = agents.laissees.par_document.remove(&document) else {
            return;
        };
        if laissee.conversation.is_some() {
            agents.conversation = laissee.conversation;
        }
        self.dock_manager.discussion.reprendre(laissee.ui);
        self.descendre_la_discussion();
    }

    /// **« Nouvelle conversation »** : l'IA oublie, le fil se vide ; ce qu'on écrivait reste.
    pub(super) fn recommencer_la_discussion(&mut self) {
        self.arreter_la_question();
        let agents = &mut self.lancement.agents;
        agents.conversation = (agents.conversation.take()).map(|c| c.sans_histoire());
        let ui = &mut self.dock_manager.discussion;
        let entree = ui.laisser().entree;
        ui.entree = entree;
        self.descendre_la_discussion();
    }
}

#[cfg(test)]
mod tests;
