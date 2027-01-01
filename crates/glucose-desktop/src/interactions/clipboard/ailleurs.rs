//! **Coller un fichier rangé sur un autre ordinateur** : un partage du réseau, le disque d'un ami. Windows présente le
//! compte de l'utilisateur à cette machine dès qu'on la touche ; et ce qui est copié, une autre application a pu l'écrire.
//! La première fois, Glucose nomme donc la machine et demande. Un oui vaut pour elle jusqu'à la fermeture.
//!
//! Une lettre (`Z:`) ne demande rien : l'utilisateur l'a branchée lui-même. Un fichier **glissé** non plus : il le voit.

use crate::app::GlucoseApp;
use crate::interactions::endroit::Endroit;
use crate::plateforme::disque_d_ici::{CheminDAutrui, Cote};
use crate::ui::question::{Question, Reponse, Suite};

/// Ce qui attend la réponse : la machine nommée, ce qu'on colle, et où.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnAttente {
    machine: String,
    fichiers: Vec<CheminDAutrui>,
    endroit: Endroit,
}

impl GlucoseApp {
    /// **Pose ces fichiers copiés**, une fois chaque machine qu'ils nomment connue.
    pub(crate) fn coller_des_fichiers(&mut self, fichiers: Vec<CheminDAutrui>, endroit: &Endroit) {
        let connues = &self.depot.machines;
        let inconnue = fichiers.iter().find_map(|f| match f.cote() {
            Cote::Machine(m) if !connues.contains(&m.to_lowercase()) => Some(m),
            _ => None,
        });
        let Some(machine) = inconnue else {
            let voulus: Vec<_> = fichiers.into_iter().map(CheminDAutrui::voulu).collect();
            return self.deposer_les_fichiers(&voulus, endroit);
        };
        let question = Question {
            titre: format!("Coller depuis « {machine} » ?"),
            texte:
                "Ce que tu colles est rangé sur cet autre ordinateur. Pour le lire, Windows lui \
                    présente ton compte.\n\nSi tu ne connais pas ce nom, annule."
                    .into(),
            choix: vec![
                ("Annuler".into(), Reponse::Annuler),
                ("Coller".into(), Reponse::Oui),
            ],
            ..Default::default()
        };
        let attente = EnAttente {
            machine,
            fichiers,
            endroit: endroit.clone(),
        };
        self.demander(question, Suite::Ailleurs(Box::new(attente)));
    }

    /// **La réponse à un chemin écrit par un autre** : une tuile à montrer, des fichiers à coller.
    pub(crate) fn suivre_un_chemin(&mut self, suite: Suite, reponse: Reponse) {
        match suite {
            Suite::OuvrirLaTuile(chemin) => self.repondre_a_la_tuile(&chemin, reponse),
            Suite::Ailleurs(attente) if reponse == Reponse::Oui => {
                let EnAttente {
                    machine,
                    fichiers,
                    endroit,
                } = *attente;
                self.depot.machines.insert(machine.to_lowercase());
                self.coller_des_fichiers(fichiers, &endroit);
            }
            _ => {}
        }
    }
}
