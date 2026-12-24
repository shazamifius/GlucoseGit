//! **Croire les certificats de cet ordinateur ?** La question que pose une connexion refusée derrière un mandataire qui
//! ouvre le chiffrement, et sa ligne dans « Réglages » ([`crate::plateforme::certificats`], fiche 530 § 5).

use super::reglages::CERTIFICATS;
use crate::app::GlucoseApp;
use crate::plateforme::certificats::{self, Choix};
use crate::ui::ligne_de_mise_a_jour::Ligne;
use crate::ui::question::{Question, Reponse, Suite};

/// Ce que Glucose en dit : qui lit, et ce qu'il lira. Vrai aussi d'un site interne, que l'entreprise a signé elle-même.
const TEXTE: &str =
    "Cette connexion n'est reconnue que par un certificat ajouté à cet ordinateur, sans doute par \
     ton entreprise ou ton école. C'est ce qu'il faut à une machine pour ouvrir tes connexions et \
     les lire. Si tu acceptes, celui qui l'a ajouté pourra lire ce que Glucose échange : \
     ce que les IA lisent et écrivent dans ton document, et leurs clés. Tes canevas partagés \
     restent chiffrés : il ne les lit pas.";

/// **Sa ligne dans « Réglages »**, et son bouton ; rien là où aucun mandataire n'a rien demandé.
pub(super) fn dans_les_reglages(choix: &mut Vec<(String, Reponse)>) -> &'static str {
    const DEFAIRE: &str = "Ne plus croire les certificats de cet ordinateur";
    let (etat, bouton) = match certificats::etat() {
        Choix::Defaut => return "",
        Choix::Proposes => (
            "\nCertificats : Glucose ne croit que les siens.",
            "Croire les certificats de cet ordinateur…",
        ),
        Choix::Crus => (
            "\nCertificats : Glucose croit ceux de cet ordinateur ; qui les a ajoutés peut lire ce qui passe.",
            DEFAIRE,
        ),
        Choix::Illisibles => (
            "\nCertificats : ceux de cet ordinateur ne se lisent pas, Glucose s'en tient aux siens.",
            DEFAIRE,
        ),
    };
    choix.push((bouton.to_string(), CERTIFICATS));
    etat
}

impl GlucoseApp {
    /// **À chaque tour** : la question se pose, sans jamais en chasser une autre.
    pub(crate) fn suivre_les_certificats(&mut self) {
        if self.ui.question.is_none() && certificats::a_demander() {
            self.demander_les_certificats();
        }
    }

    /// Entrée dit « Non » : une question qui arrive pendant qu'on écrit ne s'accepte pas par mégarde.
    fn demander_les_certificats(&mut self) {
        let question = Question {
            titre: "Croire un certificat ajouté ici ?".into(),
            texte: TEXTE.into(),
            choix: vec![
                (
                    "Croire les certificats de cet ordinateur".into(),
                    Reponse::Oui,
                ),
                ("Non".into(), Reponse::Annuler),
            ],
            focus: 1,
            ..Default::default()
        };
        self.demander(question, Suite::Certificats);
    }

    /// Oui : le choix se retient, et ce qui avait échoué se réessaie.
    pub(crate) fn repondre_aux_certificats(&mut self, reponse: Reponse) {
        if reponse == Reponse::Oui && self.choisir_les_certificats(true) {
            self.reessayer_ce_qui_a_echoue();
        }
    }

    /// Son bouton dans « Réglages » : défaire tout de suite, ou reposer la question, qui dit qui lira.
    pub(super) fn changer_les_certificats(&mut self) {
        if certificats::etat() == Choix::Proposes {
            self.demander_les_certificats();
        } else if self.choisir_les_certificats(false) {
            self.montrer_les_reglages();
        }
    }

    /// Rend `false`, et le dit, si le choix n'a pas pu se retenir : rien n'a changé.
    fn choisir_les_certificats(&mut self, oui: bool) -> bool {
        let retenu = certificats::choisir(&self.lancement.reglages, oui);
        if let Err(e) = &retenu {
            self.ui
                .show_alerte(format!("Ton choix n'a pas pu être retenu : {e}"));
        }
        retenu.is_ok()
    }

    /// La recherche de mise à jour, le canevas partagé et la porte aux IA savent se réessayer ; un lien posé à la place
    /// d'une image se rattrape par son clic droit.
    fn reessayer_ce_qui_a_echoue(&mut self) {
        if matches!(self.ui.mise_a_jour, Some(Ligne::Injoignable(_))) {
            self.toucher_la_ligne_de_mise_a_jour();
        }
        if let Some(cp) = &self.lancement.agents.partage {
            cp.lien.eprouver();
        }
        if let Some(porte) = &self.lancement.agents.publique {
            porte.eprouver();
        }
    }
}

#[cfg(test)]
mod tests;
