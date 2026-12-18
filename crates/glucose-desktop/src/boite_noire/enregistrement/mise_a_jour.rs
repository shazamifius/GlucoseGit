//! **Le cycle de la mise à jour dans la boîte noire** (🐞 189, fiche 423).
//!
//! Le 18/12, son téléphone n'avait pas pris la bêta 15 en sept heures, et rien ne disait pourquoi :
//! ni la vérification, ni la question, ni la réponse, ni ce qu'Android avait fait. Chaque étape
//! écrit désormais une ligne `mise_a_jour`, par des noms fermés : la phrase d'une erreur peut
//! porter une adresse ou un chemin, elle ne va qu'à l'écran.

use super::{Champ, Enregistrement};
use crate::mise_a_jour::cycle::{Cause, Declencheur};
use std::sync::{Mutex, PoisonError};

/// Une étape du cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Etape {
    /// Vérifiée : rien de plus récent.
    AJour,
    /// Une version plus récente est proposée.
    Proposee,
    /// « Plus tard ».
    Reportee,
    /// « Installer ».
    Acceptee,
    /// Téléchargée, signature vérifiée, confiée au système.
    Prete,
    /// Android demande d'autoriser Glucose à installer.
    Autoriser,
    /// Android demande la confirmation.
    Confirmer,
    /// Une étape a échoué : sa cause le dit.
    Echec,
}

impl Etape {
    /// Toutes : une épreuve vérifie que le serveur les connaît.
    pub const TOUTES: [Self; 8] = [
        Self::AJour,
        Self::Proposee,
        Self::Reportee,
        Self::Acceptee,
        Self::Prete,
        Self::Autoriser,
        Self::Confirmer,
        Self::Echec,
    ];

    /// Son nom dans la boîte noire.
    pub fn nom(self) -> &'static str {
        match self {
            Self::AJour => "a_jour",
            Self::Proposee => "proposee",
            Self::Reportee => "reportee",
            Self::Acceptee => "acceptee",
            Self::Prete => "prete",
            Self::Autoriser => "autoriser",
            Self::Confirmer => "confirmer",
            Self::Echec => "echec",
        }
    }
}

/// **Une ligne du cycle** : l'étape, ce qui a déclenché la vérification, la version en jeu, la
/// cause d'un échec.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MiseAJour {
    pub etape: Etape,
    pub declencheur: Option<Declencheur>,
    pub version: Option<&'static str>,
    pub cause: Option<Cause>,
}

impl MiseAJour {
    /// Une étape, sans rien d'autre.
    pub fn etape(etape: Etape) -> Self {
        Self {
            etape,
            declencheur: None,
            version: None,
            cause: None,
        }
    }

    /// La version en jeu, retenue une fois pour toute la session ([`retenir`]).
    pub fn de(self, version: &impl std::fmt::Display) -> Self {
        Self {
            version: Some(retenir(&version.to_string())),
            ..self
        }
    }

    pub(super) fn champs(self, instant_ms: u64) -> Vec<(&'static str, Champ)> {
        let nom = |n: Option<&'static str>| n.map_or(Champ::Rien, Champ::Nom);
        vec![
            ("instant_ms", Champ::Entier(instant_ms)),
            ("etape", Champ::Nom(self.etape.nom())),
            ("declencheur", nom(self.declencheur.map(Declencheur::nom))),
            ("version", nom(self.version)),
            ("cause", nom(self.cause.map(Cause::nom))),
        ]
    }
}

/// **Une version, en texte qui dure** : la ligne de la boîte noire se copie d'un fil à l'autre et
/// ne porte que des noms qui durent. Chaque version vue n'est gardée qu'une fois — une session
/// en voit une ou deux.
fn retenir(version: &str) -> &'static str {
    static VUES: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut vues = VUES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(v) = vues.iter().find(|v| **v == version) {
        return v;
    }
    let v: &'static str = Box::leak(version.to_owned().into_boxed_str());
    vues.push(v);
    v
}

impl crate::chronique::Chronique {
    /// **Une étape du cycle de la mise à jour**, pour la boîte noire si elle est ouverte.
    pub fn noter_la_mise_a_jour(&self, maj: MiseAJour) {
        if let Some(b) = &self.boite {
            b.envoyer(Enregistrement::MiseAJour {
                instant_ms: b.instant_ms(),
                maj,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Chaque nom du cycle est connu du serveur** : un nom qu'il ne connaît pas ferait refuser
    /// la session entière.
    #[test]
    fn bug_189_le_serveur_connait_chaque_nom_du_cycle() {
        let serveur = include_str!("../../../../../outils/telemetrie/src/valider.js");
        assert!(serveur.contains("  mise_a_jour: {"));
        let noms = Etape::TOUTES
            .map(Etape::nom)
            .into_iter()
            .chain(Cause::TOUTES.map(Cause::nom))
            .chain([Declencheur::Lancement, Declencheur::PremierPlan].map(Declencheur::nom));
        for nom in noms {
            assert!(
                serveur.contains(&format!("\"{nom}\"")),
                "le serveur ne connaît pas « {nom} »"
            );
        }
    }

    /// **La ligne dit l'étape, le déclencheur, la version et la cause**, et rien d'autre ; une
    /// version vue deux fois n'est retenue qu'une.
    #[test]
    fn bug_189_la_ligne_du_cycle() {
        let proposee = MiseAJour {
            declencheur: Some(Declencheur::PremierPlan),
            ..MiseAJour::etape(Etape::Proposee).de(&"2.0.4-beta.17")
        };
        let ligne = Enregistrement::MiseAJour {
            instant_ms: 7,
            maj: proposee,
        }
        .ligne();
        assert_eq!(
            ligne,
            "{\"type\":\"mise_a_jour\",\"instant_ms\":7,\"etape\":\"proposee\",\
             \"declencheur\":\"premier_plan\",\"version\":\"2.0.4-beta.17\",\"cause\":null}\n"
        );
        let echec = MiseAJour {
            cause: Some(Cause::Reseau),
            ..MiseAJour::etape(Etape::Echec)
        };
        assert!(Enregistrement::MiseAJour {
            instant_ms: 8,
            maj: echec
        }
        .ligne()
        .contains(
            "\"etape\":\"echec\",\"declencheur\":null,\"version\":null,\"cause\":\"reseau\""
        ));
        let deux = MiseAJour::etape(Etape::Reportee).de(&"2.0.4-beta.17");
        assert!(std::ptr::eq(
            deux.version.unwrap(),
            proposee.version.unwrap()
        ));
    }
}
