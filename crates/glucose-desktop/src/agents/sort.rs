//! **Le sort d'un appel dont quelqu'un attend la réponse** (🐞 437).
//!
//! Un appel attend parfois longtemps son tour : la main tient un nœud, et rien ne s'écrit dans son geste (AGENT-1). L'IA,
//! elle, finit par partir : son attente a une fin, son réseau se coupe. L'appel restait dans la file, et se faisait au
//! relâcher ; l'IA, à qui l'on avait dit de réessayer, le redemandait. Deux notes au lieu d'une.
//!
//! # SORT-1 — un appel est commencé ou abandonné, jamais les deux
//!
//! La boucle le **commence**, celui qui l'attendait l'**abandonne** : le premier des deux gagne, d'un seul coup. Celui qui
//! abandonne sait donc ce qu'il peut dire. Rien n'avait commencé : rien ne se fera, l'IA peut le redemander. C'était
//! commencé : c'est peut-être fait, et l'IA regarde avant de le refaire.

use super::json::Json;
use super::outils;
use super::protocole::{self, Appel};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Arc;

const ATTEND: u8 = 0;
const COMMENCE: u8 = 1;
const ABANDONNE: u8 = 2;

/// Rien n'a commencé.
const PAS_FAIT: &str = "Glucose est occupé, et n'a pas pu prendre ta demande à temps (l'utilisateur a peut-être un geste \
     en cours, ou l'appareil dort). Elle n'est pas faite, et ne se fera pas toute seule : tu peux la redemander.";
/// Une écriture a commencé.
const PEUT_ETRE_FAIT: &str =
    "Glucose a commencé ta demande, et n'a pas fini à temps : elle est peut-être déjà faite, ou \
     va l'être. Ne la refais pas tout de suite : regarde d'abord avec glucose_lire si c'est fait.";
/// Une lecture a commencé : la refaire ne change rien.
const LECTURE_TROP_LONGUE: &str =
    "Glucose n'a pas fini cette lecture à temps : tu peux la redemander, plus petite si tu le peux.";

/// **Le sort d'un appel**, tenu des deux côtés : par la boucle, et par le fil qui attend la réponse.
#[derive(Clone, Default)]
pub struct Sort {
    etat: Arc<AtomicU8>,
    /// La connexion par où sa réponse devait partir est coupée ; toutes ses demandes la partagent.
    coupee: Arc<AtomicBool>,
    /// Combien de fois il s'est arrêté pour attendre une mesure (🐞 481).
    tours: u8,
    /// Jusqu'à quand il attend du neuf, s'il en attend (MCP-ATTENDRE).
    pub echeance: Option<std::time::Instant>,
}

impl Sort {
    /// Le sort d'un appel venu par cette connexion.
    pub fn par(coupee: &Arc<AtomicBool>) -> Self {
        Self {
            etat: Arc::default(),
            coupee: Arc::clone(coupee),
            tours: 0,
            echeance: None,
        }
    }

    /// **La boucle le prend** ; faux : plus personne ne l'attend, il ne se fait pas.
    pub fn commencer(&self) -> bool {
        self.attendu() && self.passer(COMMENCE)
    }

    /// Combien de fois il s'est déjà arrêté.
    pub fn tours(&self) -> u8 {
        self.tours
    }

    /// **Il s'arrête sans avoir rien fait**, et reprend sa place dans la file : celui qui l'attend peut
    /// de nouveau l'abandonner, et saura que rien n'est fait.
    pub fn s_arreter(&mut self) {
        self.tours += 1;
        self.reprendre_sa_place();
    }

    /// **Il attend de nouveau**, sans avoir rien fait : une lecture qui n'avait rien à dire.
    pub fn reprendre_sa_place(&self) {
        self.etat.store(ATTEND, Ordering::SeqCst);
    }

    /// Quelqu'un attend-il encore sa réponse ?
    pub fn attendu(&self) -> bool {
        !self.coupee.load(Ordering::SeqCst) && self.etat.load(Ordering::SeqCst) != ABANDONNE
    }

    /// **Celui qui l'attendait s'en va** ; rend ce que l'IA doit en lire.
    pub fn abandonner(&self, appel: &Appel) -> String {
        let dit = match (self.passer(ABANDONNE), outils::lit_seulement(&appel.nom)) {
            (true, _) => PAS_FAIT,
            (false, true) => LECTURE_TROP_LONGUE,
            (false, false) => PEUT_ETRE_FAIT,
        };
        protocole::reponse_d_outil(appel, Err(dit.into()))
    }

    /// Le premier qui décide gagne : un appel qui n'attend plus ne change plus de sort.
    fn passer(&self, vers: u8) -> bool {
        self.etat
            .compare_exchange(ATTEND, vers, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }
}

impl Appel {
    /// De quoi écrire sa réponse, sans ses arguments : ils peuvent peser des mégaoctets.
    pub fn sans_arguments(&self) -> Appel {
        Appel {
            id: self.id.clone(),
            nom: self.nom.clone(),
            arguments: Json::Nul,
            client: self.client.clone(),
            moderne: self.moderne,
            portee: self.portee,
        }
    }
}

#[cfg(test)]
mod tests;
