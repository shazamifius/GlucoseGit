//! **Le travail abîmé, compté** (fiche 593). Le journal mesurait la vitesse ; il n'a rien dit d'un texte perdu, ni d'un téléphone
//! sorti vingt minutes de son canevas partagé. Ces lignes disent qu'une chose est arrivée, et quand : aucun mot de
//! l'utilisateur, aucun nom, aucun code.

use super::Enregistrement;

/// Ce qui est arrivé, par un nom d'une liste fermée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Travail {
    /// Un document partagé s'est rouvert, et veut revenir dans sa salle. **Sans la ligne suivante, il ne l'a pas retrouvée.**
    SalleAttendue,
    /// Il y est, avec tout ce qu'elle gardait.
    SalleRetrouvee,
    /// Ce document n'est pas celui de cette salle : il n'y est pas entré.
    SalleDUnAutre,
    /// Une saisie s'est fermée, et le document ne porte pas ce qu'on y tapait.
    SaisieNonEcrite,
    /// Un autre et moi, après le même geste de la salle, voyons la même chose.
    CanevasPareils,
    /// Après le même geste, nous ne voyons pas la même chose.
    CanevasDifferents,
}

impl Travail {
    #[cfg(test)]
    pub const TOUS: [Self; 6] = [
        Self::SalleAttendue,
        Self::SalleRetrouvee,
        Self::SalleDUnAutre,
        Self::SaisieNonEcrite,
        Self::CanevasPareils,
        Self::CanevasDifferents,
    ];

    pub fn nom(self) -> &'static str {
        match self {
            Self::SalleAttendue => "salle_attendue",
            Self::SalleRetrouvee => "salle_retrouvee",
            Self::SalleDUnAutre => "salle_d_un_autre",
            Self::SaisieNonEcrite => "saisie_non_ecrite",
            Self::CanevasPareils => "canevas_pareils",
            Self::CanevasDifferents => "canevas_differents",
        }
    }
}

impl crate::chronique::Chronique {
    /// **Ce qui arrive au travail de l'utilisateur**, pour la boîte noire si elle est ouverte.
    pub fn noter_le_travail(&self, quoi: Travail) {
        if let Some(b) = &self.boite {
            b.envoyer(Enregistrement::Travail {
                instant_ms: b.instant_ms(),
                quoi,
            });
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::app::GlucoseApp;

    /// Les lignes « travail » de cette session.
    pub(crate) fn travail_note(app: &GlucoseApp) -> Vec<String> {
        let boite = app.chronique.boite_noire().expect("ouverte");
        boite.synchroniser();
        (std::fs::read_to_string(boite.chemin())
            .expect("lisible")
            .lines())
        .filter(|l| l.contains("\"type\":\"travail\""))
        .map(|l| {
            l.split("\"quoi\":")
                .nth(1)
                .expect("quoi")
                .replace(['"', '}'], "")
        })
        .collect()
    }

    /// **Le serveur connaît la ligne et chaque nom** : un seul inconnu ferait refuser la session entière.
    #[test]
    fn travail_593_le_serveur_connait_chaque_nom() {
        let serveur = include_str!("../../../../../outils/telemetrie/src/valider.js");
        assert!(serveur.contains("travail: { instant_ms: \"entier\", quoi: \"travail\" }"));
        assert!(serveur.contains("    case \"travail\":\n"));
        let liste = serveur.split("  travail: [").nth(1).expect("sa liste");
        let liste = liste.split(']').next().expect("fermée");
        for t in Travail::TOUS {
            assert!(liste.contains(&format!("\"{}\"", t.nom())), "{t:?}");
        }
    }
}
