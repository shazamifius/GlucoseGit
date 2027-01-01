//! **REJOINDRE-1 — rejoindre un canevas par le code qu'on écrit** (demande du 23/11,
//! sa capture du téléphone : *« ce serait cool d'avoir juste un emplacement texte pour pouvoir
//! écrire à la main »*).
//!
//! « Rejoindre » ne lisait que le presse-papiers. Sous Android, Glucose n'a que le sien
//! ([`crate::interactions::presse_papiers`], fiche 54) : un code copié d'un message n'y arrivait
//! jamais, et Glucose répondait « aucun code » — le co-working du téléphone était fermé. La
//! question porte désormais un champ, que le clavier du téléphone remplit (sa suggestion du
//! presse-papiers passe par la saisie, pas par Glucose) ; **déjà rempli du code copié** quand le
//! presse-papiers en porte un : au bureau, rien n'est perdu.

use super::Entree;
use crate::app::GlucoseApp;
use crate::interactions::clipboard::collage::Cible;
use crate::persist::close::Ensuite;
use crate::ui::question::{Champ, Question, Reponse, Suite};
use glucose_core::salle::code::Code;
use glucose_core::text::Selection;

/// Ce que la question dit quand le presse-papiers portait un code.
pub(crate) const DEJA_COPIE: &str = "Le code copié est déjà là.";
/// Ce qu'elle dit du code que cet appareil avait gardé.
pub(super) const CODE_GARDE: &str = "Le code du document qui portait ce nom est déjà là.";
/// Ce qu'elle dit d'un texte qui n'est pas un code — gardé dans le champ, pour le corriger.
pub(crate) const PAS_UN_CODE: &str = "Ce n'est pas un code de Glucose.";
/// Ce qu'elle dit d'un canevas trop grand pour la mémoire libre d'ici (🐞 540).
pub(super) const PAS_LA_PLACE: &str =
    "Ce document prendrait plus de mémoire que cet appareil n'en a de libre. Ferme d'autres \
    applications et recommence, ou rejoins-le sur un appareil qui a plus de mémoire.";

impl GlucoseApp {
    /// **Le canevas qu'on attendait n'entre pas** : on n'y est pas, et le document vierge d'ici reste à soi.
    pub(super) fn renoncer_a_entrer(&mut self) {
        let partage = self.lancement.agents.partage.as_ref();
        if partage.is_some_and(|cp| cp.entree == Entree::AttendLaBase) {
            self.quitter_le_canevas_partage();
            self.dire_dans_collaborer(PAS_LA_PLACE);
            self.sonder();
        }
    }

    /// **La question du code** : un champ, déjà rempli du code copié s'il y en a un — et seulement
    /// d'un code : ce que le presse-papiers porte d'autre ne s'affiche pas.
    ///
    /// L'appareil a connu la salle du document qui portait ce nom : son code est déjà là.
    pub(super) fn demander_le_code(&mut self) {
        if let Some(s) = self.salle_de_cote() {
            return self.poser_la_question_du_code(s.code, Some(CODE_GARDE));
        }
        self.poser_la_question_du_code(String::new(), None);
        self.coller_le_texte_dans(Cible::Code);
    }

    /// **Le code copié remplit le champ**, si la question du code est là et que rien n'y est encore écrit.
    pub(crate) fn proposer_le_code_copie(&mut self, texte: &str) {
        let vide = matches!(&self.ui.question, Some((q, Suite::Rejoindre))
            if q.champ.as_ref().is_some_and(|c| c.texte.is_empty()));
        // Un `Ctrl+V` fait depuis dans le champ passe devant ce que Glucose propose de lui-même (COLLER-5).
        if vide && !self.un_collage_va_a_la_question() && Code::lire_le_texte(texte).is_some() {
            self.poser_la_question_du_code(texte.trim().to_string(), Some(DEJA_COPIE));
        }
    }

    /// La question, son champ portant `texte`, tout choisi : ce qu'on tape le remplace.
    fn poser_la_question_du_code(&mut self, texte: String, entete: Option<&str>) {
        let explication = "Colle ici le code qu'on t'a donné, ou tape-le. Il commence par \
                           glucose-ecrire- (pour y travailler) ou glucose-lire- (pour regarder).";
        let question = Question {
            titre: "Rejoindre un document partagé".into(),
            texte: entete.map_or_else(
                || explication.to_string(),
                |e| format!("{e}\n\n{explication}"),
            ),
            choix: vec![
                ("Rejoindre".into(), Reponse::Oui),
                ("Annuler".into(), Reponse::Annuler),
            ],
            champ: Some(Champ {
                selection: Selection::all(&texte),
                texte,
            }),
            ..Default::default()
        };
        self.demander(question, Suite::Rejoindre);
    }

    /// **La réponse** : un code lisible rejoint sa salle — le document qu'on quitte passe par la
    /// porte habituelle (BROUILLON-1) ; un texte qui n'en est pas un se redemande, tel qu'on l'a
    /// écrit ; « Annuler » revient à Collaborer.
    pub(crate) fn rejoindre_par_le_code(&mut self, reponse: Reponse, texte: Option<String>) {
        if reponse != Reponse::Oui {
            return self.montrer_collaborer_avec(None);
        }
        let texte = texte.unwrap_or_default();
        match Code::lire_le_texte(&texte) {
            Some(code) if self.proposer_d_y_revenir(&code) => {}
            Some(code) => self.laisser_puis(Ensuite::Rejoindre(code)),
            None => self.poser_la_question_du_code(texte, Some(PAS_UN_CODE)),
        }
    }
}

#[cfg(test)]
mod tests;
