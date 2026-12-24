//! **🐞 99 : un appareil qui ne lit pas ce qu'on pose, nommé** (fiche 329).
//!
//! Une version plus ancienne saute en silence une lettre d'un schéma qu'elle ne connaît pas, et on
//! ne la corrige plus : c'est l'appareil à jour qui le dit, par le nom de l'autre, une fois. Ce
//! qu'il sait de l'autre vient de ses lettres ([`Lecteur`]) : quand c'est sûr, il le dit sûr ; sinon,
//! il dit seulement ce qui est vrai (« … ne voit peut-être pas ») — jamais un numéro : lu sur le portable, « la bêta 6 »
//! passait pour la sienne (🐞 257). Jamais pour un appareil qui lit.
//!
//! Il le dit quand aucun texte n'est en cours de frappe : un message qui attend le geste suivant
//! tomberait à la lettre tapée juste après.

use super::{CanevasPartage, Pair, SILENCE};
use crate::app::GlucoseApp;
use crate::salle::lien::Ordre;
use glucose_core::persist::DOCUMENT_VERSION;
use glucose_core::salle::lecteur::Lecteur;
use glucose_core::salle::lettre::{Corps, Lettre};
use std::collections::BTreeMap;

/// **Ce qu'on sait de ce qu'un pair lit**, et si on l'a prévenu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Lecture {
    pub lecteur: Lecteur,
    pub prevenu: Prevenu,
    /// Ses lettres disent de quel appareil elles viennent : il connaît la règle des rideaux ouverts (PARTAGE-4).
    pub dit_son_appareil: bool,
}

/// Un pair qui ne lit pas ce qu'on a posé se dit une fois par séance.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Prevenu {
    #[default]
    Non,
    /// À dire au prochain moment sans frappe : `true` quand c'est sûr.
    ADire(bool),
    Dit,
}

/// **Une lettre qui part** : écrite, regardée par ce que chaque présent sait lire — un geste ou
/// une base seulement, ce qui pose quelque chose sur son canevas —, puis confiée au fil.
pub(super) fn envoyer(
    cp: &mut CanevasPartage,
    projet: &glucose_core::types::Project,
    id: String,
    lettre: &Lettre,
) {
    let clair = lettre.ecrire();
    if matches!(lettre.corps, Corps::Base(_) | Corps::Geste(_)) {
        if let Some(schema) = Lettre::schema_de(&clair) {
            marquer_qui_ne_lit_pas(&mut cp.pairs, schema);
        }
    }
    cp.confier(Ordre::Lettre { id, clair }, projet);
}

/// **Jusqu'où je lis**, annoncé juste avant ma sélection, sur le même fil (fiche 329).
pub(super) fn mon_annonce(cp: &CanevasPartage) -> Lettre {
    let corps = Corps::Lecture {
        jusqu_au_schema: DOCUMENT_VERSION,
    };
    (cp.qui).lettre(glucose_core::store::journal::Main::Humain, corps)
}

/// Chaque présent qui ne lit pas — sûrement ou peut-être — une lettre de ce schéma, et qu'on n'a
/// pas encore prévenu, est à dire.
pub(super) fn marquer_qui_ne_lit_pas(pairs: &mut BTreeMap<String, Pair>, schema: u16) {
    for p in pairs.values_mut().filter(|p| p.vu.elapsed() < SILENCE) {
        if p.lecture.prevenu != Prevenu::Non {
            continue;
        }
        match p.lecture.lecteur.lit(schema) {
            Some(true) => {}
            Some(false) => p.lecture.prevenu = Prevenu::ADire(true),
            None => p.lecture.prevenu = Prevenu::ADire(false),
        }
    }
}

/// Les phrases de ce qui est à dire, en le marquant dit.
pub(super) fn ce_qu_il_faut_dire(pairs: &mut BTreeMap<String, Pair>) -> Vec<String> {
    let mut phrases = Vec::new();
    for p in pairs.values_mut() {
        if let Prevenu::ADire(sur) = p.lecture.prevenu {
            p.lecture.prevenu = Prevenu::Dit;
            phrases.push(phrase(&p.nom, sur));
        }
    }
    phrases
}

/// En français simple (il ne code pas), par son nom — et jamais plus que
/// ce qu'on sait.
fn phrase(nom: &str, sur: bool) -> String {
    if sur {
        format!(
            "« {nom} » a une version de Glucose trop ancienne : il ne voit pas ce que tu viens de \
             poser. Mets Glucose à jour sur cet appareil."
        )
    } else {
        format!(
            "« {nom} » ne voit peut-être pas ce que tu viens de poser : si son Glucose est ancien, \
             c'est lui qu'il faut mettre à jour, pas celui-ci."
        )
    }
}

impl GlucoseApp {
    /// **Qui, parmi les présents, a un Glucose qui ne connaît pas la règle des rideaux ouverts** (PARTAGE-4). Le noyau n'en
    /// ouvre aucun tant qu'il y en a un.
    pub(crate) fn compter_les_glucose_anciens(&mut self) -> Vec<String> {
        let presents = (self.lancement.agents.partage.iter()).flat_map(CanevasPartage::presents);
        let anciens: Vec<String> = presents
            .filter(|p| !p.lecture.dit_son_appareil)
            .map(|p| format!("« {} »", p.nom))
            .collect();
        if let Some(p) = self.store.partage.as_mut() {
            p.sans_la_regle = !anciens.is_empty();
        }
        anciens
    }

    /// Ce qu'il faut dire des pairs qui ne lisent pas, quand aucun texte n'est en cours de frappe.
    pub(super) fn dire_qui_ne_lit_pas(&mut self) {
        if self.editing_session.is_some() {
            return;
        }
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        let phrases = ce_qu_il_faut_dire(&mut cp.pairs);
        if !phrases.is_empty() {
            self.ui.show_toast_a_lire(phrases.join(" "));
            self.sonder();
        }
    }
}

#[cfg(test)]
#[path = "lecture/tests.rs"]
mod tests;
