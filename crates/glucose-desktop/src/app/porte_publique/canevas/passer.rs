//! **Faire passer une IA de la porte de cet appareil à celle du canevas** (fiche 637 § 5) : la même membrane, à une adresse que
//! chacun des appareils de l'utilisateur peut servir.
//!
//! # PASSER-1 — l'ancien accès ne part qu'après le neuf
//!
//! Son adresse change, donc l'IA redemande une fois. L'ancien accès marche jusqu'à ce qu'elle ait vraiment travaillé avec le neuf :
//! mal rebranchée, elle perdrait les deux. Le clic nomme l'IA, et la clé donnée à sa demande est la seule qui compte : une autre, du
//! même nom, que branche un autre administrateur, ne retire rien ici.

use crate::agents::publique::accords::{Accord, Chez, Droits};
use crate::app::porte_publique::acces::{EnCours, Ou};
use crate::app::GlucoseApp;
use crate::ui::question::{Question, Reponse};
use std::sync::PoisonError;

/// Une IA qui passe : son identité, et la demande que l'utilisateur a acceptée pour elle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Passage {
    client_id: String,
    demande: Option<String>,
}

impl GlucoseApp {
    /// Les IA de cet appareil qui ont une membrane de ce document, et peuvent passer au canevas.
    pub(super) fn celles_qui_peuvent_passer(&self) -> Vec<Accord> {
        let ici = self.document_tenu();
        let accords = self.etat_de_la_porte().map_or(Vec::new(), |e| e.accords);
        (accords.into_iter())
            .filter(|a| sa_membrane(a).is_some_and(|c| Some(&c.document) == ici.as_ref()))
            .collect()
    }

    pub(super) fn question_du_passage(&self, client_id: &str) -> Option<Question> {
        let accords = self.celles_qui_peuvent_passer();
        let a = accords.iter().find(|a| a.client_id == client_id)?;
        let qui = a.signature();
        Some(Question {
            titre: format!("Donner à {qui} l'accès par ce canevas ?"),
            texte: "Aujourd'hui, seul cet appareil lui répond. Par le canevas, chacun de tes appareils le pourra, et toute personne \
                    qui a son code d'administrateur. Son adresse change : copie la neuve dans son connecteur, et accepte-la une \
                    fois. L'ancienne marche jusque-là."
                .into(),
            choix: vec![
                ("Copier la nouvelle adresse".into(), Reponse::Oui),
                ("Annuler".into(), Reponse::Annuler),
            ],
            focus: 1,
            ..Default::default()
        })
    }

    /// « Copier la nouvelle adresse » : la porte s'ouvre, et la demande qui viendra saura quelle membrane proposer.
    pub(super) fn faire_passer(&mut self, client_id: String) {
        let copiee = self.copier_l_adresse_du_canevas();
        if let (Ok(_), Some(cp)) = (&copiee, self.lancement.agents.partage.as_mut()) {
            cp.porte.passages.retain(|p| p.client_id != client_id);
            cp.porte.passages.push(Passage {
                client_id,
                demande: None,
            });
        }
        let (Ok(note) | Err(note)) = copiee;
        self.montrer_la_porte_du_canevas(&note);
    }

    /// **Elle redemande, par le canevas** : sa membrane d'aujourd'hui est déjà choisie, il ne reste qu'à accepter.
    pub(in crate::app::porte_publique) fn proposer_la_sienne(&self, e: EnCours) -> EnCours {
        let passe = |porte: &super::SaPorte| {
            let mut passages = porte.passages.iter();
            passages.any(|p| p.client_id == e.client.id)
        };
        let partage = self.lancement.agents.partage.as_ref();
        if !e.du_canevas() || !partage.is_some_and(|cp| passe(&cp.porte)) {
            return e;
        }
        let accords = self.celles_qui_peuvent_passer();
        let elle = accords.iter().find(|a| a.client_id == e.client.id);
        let Some(chez) = elle.and_then(sa_membrane) else {
            return e;
        };
        if !self.est_une_membrane(&chez.tableau, &chez.membrane) {
            return e;
        }
        let lues = chez.lues.iter();
        EnCours {
            ou: Some(Ou::Celle {
                tableau: chez.tableau.clone(),
                membrane: chez.membrane.clone(),
            }),
            lues: lues
                .filter(|m| self.est_une_membrane(&chez.tableau, m))
                .cloned()
                .collect(),
            ..e
        }
    }

    /// L'utilisateur a dit oui à cette demande.
    pub(in crate::app::porte_publique) fn retenir_le_passage(
        &mut self,
        client_id: &str,
        demande: &str,
    ) {
        if let Some(cp) = self.lancement.agents.partage.as_mut() {
            let mut passages = cp.porte.passages.iter_mut();
            if let Some(p) = passages.find(|p| p.client_id == client_id) {
                p.demande = Some(demande.to_string());
            }
        }
    }

    /// **Elle vient de travailler par le canevas**, avec cette clé : son ancien accès a fini de servir (PASSER-1).
    pub(in crate::app::porte_publique) fn finir_le_passage(&mut self, cle: &str) {
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        if cp.porte.passages.is_empty() {
            return;
        }
        let Some(guichet) = cp.porte.guichet() else {
            return;
        };
        let g = guichet.lock().unwrap_or_else(PoisonError::into_inner);
        let demande = g.demande_de(cle).map(str::to_string);
        drop(g);
        let passages = &mut cp.porte.passages;
        let Some(rang) = (passages.iter()).position(|p| demande.is_some() && p.demande == demande)
        else {
            return;
        };
        let passage = passages.remove(rang);
        let dit = self.retirer_l_ia(&passage.client_id);
        self.ui.show_toast_a_lire(format!(
            "Elle travaille maintenant par ce canevas. Sur cet appareil : {dit}"
        ));
        self.sonder();
    }
}

/// La membrane qu'elle tient de cet appareil.
fn sa_membrane(a: &Accord) -> Option<&Chez> {
    match &a.droits {
        Droits::Membrane(chez) => Some(chez),
        Droits::Tout { .. } | Droits::Canevas(_) => None,
    }
}
