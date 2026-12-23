//! **« Mises à jour… »** : le réglage qui coupe la veille, retenu d'un lancement à l'autre — le
//! même effet que la variable `GLUCOSE_SANS_MISE_A_JOUR` des machines gérées, sans terminal.

use crate::app::GlucoseApp;
use crate::mise_a_jour::cycle;
use crate::ui::question::{Question, Reponse, Suite};

const COUPER: Reponse = Reponse::Choix(0);
const RETABLIR: Reponse = Reponse::Choix(1);

impl GlucoseApp {
    /// Sa fenêtre : où en est la veille, de quoi la couper ou la rétablir.
    pub(crate) fn montrer_les_mises_a_jour(&mut self, note: Option<&str>) {
        if self.coupe_par_l_organisation(crate::plateforme::politique::Sortie::MisesAJour) {
            return;
        }
        let dossier = &self.lancement.reglages;
        let (mut etat, mut choix) = if cycle::retenue_coupee(dossier) {
            (
                "Coupées : Glucose n'interroge aucun serveur de versions à son lancement."
                    .to_string(),
                vec![("Les rétablir".to_string(), RETABLIR)],
            )
        } else {
            (
                "Actives : à son lancement, Glucose demande à GitHub s'il existe une version plus \
                 neuve, et te la propose."
                    .to_string(),
                vec![("Les couper".to_string(), COUPER)],
            )
        };
        if let Some(n) = note {
            etat = format!("{n}\n\n{etat}");
        }
        choix.push(("Fermer".to_string(), Reponse::Annuler));
        let question = Question {
            titre: "Mises à jour".into(),
            texte: etat,
            choix,
            ..Default::default()
        };
        self.demander(question, Suite::MisesAJour);
    }

    /// Sa réponse.
    pub(crate) fn repondre_aux_mises_a_jour(&mut self, reponse: Reponse) {
        let couper = match reponse {
            COUPER => true,
            RETABLIR => false,
            _ => return,
        };
        let note = match cycle::retenir_coupure(&self.lancement.reglages, couper) {
            Ok(()) if couper => {
                self.lancement.mise_a_jour = None;
                "C'est coupé, dès maintenant."
            }
            Ok(()) => "Rétablies : la recherche reprend au prochain lancement.",
            Err(_) => "Le réglage n'a pas pu s'écrire sur le disque : rien n'a changé.",
        };
        self.montrer_les_mises_a_jour(Some(note));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn couper_les_mises_a_jour_se_retient_et_se_defait() {
        let d = std::env::temp_dir().join(format!("glucose-maj-{}", std::process::id()));
        let mut app = GlucoseApp::new();
        app.lancement.reglages = d.clone();
        assert!(!cycle::retenue_coupee(&d));
        app.repondre_aux_mises_a_jour(COUPER);
        assert!(
            cycle::retenue_coupee(&d),
            "retenue pour le lancement suivant"
        );
        app.repondre_aux_mises_a_jour(RETABLIR);
        assert!(!cycle::retenue_coupee(&d));
        let _ = std::fs::remove_dir_all(d);
    }
}
