//! **Limiter le lien** (fiche 255) : l'administrateur fixe l'heure où la salle n'accepte plus
//! personne de nouveau — ceux qui y sont restent. La salle compare l'heure à son horloge à l'entrée ;
//! elle ne garde que cette heure, jamais un nom. Seul l'administrateur le peut : le serveur refuse
//! tout autre, et le bouton n'est montré qu'à lui.

use crate::app::GlucoseApp;
use crate::salle::lien::Ordre;
use crate::ui::question::{Question, Reponse, Suite};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub(super) const LIMITER: Reponse = Reponse::Choix(19);
const UNE_HEURE: Reponse = Reponse::Choix(20);
const UN_JOUR: Reponse = Reponse::Choix(21);
const UNE_SEMAINE: Reponse = Reponse::Choix(22);
const RETOUR: Reponse = Reponse::Choix(15);

/// **L'heure de fin, en millisecondes Unix**, `duree` après `maintenant`.
pub(super) fn heure_de_fin(maintenant: SystemTime, duree: Duration) -> u64 {
    let depuis = (maintenant + duree).duration_since(UNIX_EPOCH);
    depuis.map_or(0, |d| d.as_millis() as u64)
}

/// Le message que la salle attend de son administrateur.
pub(super) fn dire_expire(fin: u64) -> String {
    format!("{{\"t\":\"expire\",\"a\":{fin}}}")
}

/// Le message qui ferme la salle à qui n'y est pas encore.
pub(super) fn dire_fermer() -> String {
    "{\"t\":\"fermer\"}".to_string()
}

impl GlucoseApp {
    /// Les durées qu'on propose, avant de rien faire.
    pub(super) fn demander_de_limiter_le_lien(&mut self) {
        let question = Question {
            titre: "Collaborer › Limiter le lien".into(),
            texte: "Passé ce délai, plus personne de nouveau n'entre dans cette salle avec \
                    aucun des codes ; ceux qui y sont restent. Pour rouvrir, change les codes."
                .into(),
            choix: vec![
                ("Une heure".into(), UNE_HEURE),
                ("Un jour".into(), UN_JOUR),
                ("Une semaine".into(), UNE_SEMAINE),
                ("Retour".into(), RETOUR),
            ],
            ..Default::default()
        };
        self.demander(question, Suite::Collaborer);
    }

    /// La réponse à « Limiter le lien » ; rend `false` si elle n'est pas pour lui.
    pub(super) fn limiter_le_lien(&mut self, reponse: Reponse) -> bool {
        let heures = match reponse {
            UNE_HEURE => 1,
            UN_JOUR => 24,
            UNE_SEMAINE => 24 * 7,
            _ => return false,
        };
        let fin = heure_de_fin(SystemTime::now(), Duration::from_secs(heures * 3600));
        let envoye = self
            .lancement
            .agents
            .partage
            .as_ref()
            .filter(|cp| cp.code.peut_administrer());
        let note = match envoye {
            Some(cp) => {
                cp.lien.envoyer(Ordre::Admin(dire_expire(fin)));
                "Le lien est limité : plus personne de nouveau n'entre passé ce délai."
            }
            None => "Seul l'administrateur limite le lien.",
        };
        self.montrer_collaborer_avec(Some(note.into()));
        true
    }
}

#[cfg(test)]
mod tests;
