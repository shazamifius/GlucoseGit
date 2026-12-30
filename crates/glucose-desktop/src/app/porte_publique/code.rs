//! **Le code de sa page se tape** (🐞 530) : avant tout le reste, et Glucose ne le montre pas.
//!
//! # CODE-TAPE-1 — qui n'a rien demandé ne peut pas dire oui
//!
//! L'adresse qu'une IA inscrite toute seule affiche est celle qu'elle déclare : n'importe qui peut demander la porte au nom de
//! « claude.ai ». La question montrait le code, et l'on pouvait autoriser sans le comparer à celui de la page. Il se tape
//! maintenant : sans page sous les yeux, il n'y a rien à taper.
//!
//! Il vient **en premier** : au téléphone on arrive de la page avec trois chiffres en tête, et les listes de membranes les
//! feraient oublier.
//!
//! Faux, il se redit une fois ; faux encore, la demande tombe. L'adresse, elle, ne se tait pas (TUES-1) : se tromper n'est pas
//! refuser.

use super::acces::{presenter, titre, EnCours, Etape, Pour};
use crate::agents::publique::oauth::Issue;
use crate::app::GlucoseApp;
use crate::ui::question::{Champ, Question, Reponse};

/// Ce que montre la page (`agents/publique/oauth.rs`).
pub(super) const CHIFFRES: usize = 3;

/// La question du code ; `faux`, celui qu'on vient de taper ne l'était pas.
pub(super) fn question_du_code(e: &EnCours, faux: bool) -> Question {
    let consigne = "Écris le code que montre la page de ton IA. Tu n'en vois pas ? Refuse.";
    let dit = match faux {
        true => format!(
            "Ce n'est pas ce code-là. Encore un faux, et la demande est refusée.\n\n{consigne}"
        ),
        false => consigne.to_string(),
    };
    Question {
        titre: titre(e),
        texte: format!("{dit}\n\n{}", presenter(&e.client)),
        champ: Some(Champ::default()),
        chiffres: Some(CHIFFRES),
        choix: vec![
            ("Continuer".into(), Reponse::Oui),
            ("Refuser".into(), Reponse::Annuler),
        ],
        eteintes: vec![Reponse::Oui],
        ..Default::default()
    }
}

impl GlucoseApp {
    /// **Sa réponse au code** : le bon mène à la question d'accord, qui ne donne rien encore.
    pub(super) fn repondre_au_code(
        &mut self,
        e: EnCours,
        faux: bool,
        (reponse, ecrit): (Reponse, Option<String>),
    ) {
        let Pour::Demande { demande, code, .. } = &e.pour else {
            return;
        };
        if reponse != Reponse::Oui {
            return self.refuser_la_demande(&e, demande);
        }
        if ecrit.as_ref() == Some(code) {
            let etape = Etape::Accord;
            return self.montrer_l_acces(EnCours { etape, ..e }, None);
        }
        if !faux {
            let etape = Etape::Code { faux: true };
            return self.montrer_l_acces(EnCours { etape, ..e }, None);
        }
        self.donner(demande, Issue::Refusee);
        let dit = "Ce n'était pas le code de cette page : la demande est refusée. Recommence depuis ton IA.";
        self.ui.show_toast_a_lire(dit);
    }

    /// « Refuser », et cette adresse se tait (TUES-1).
    pub(super) fn refuser_la_demande(&mut self, e: &EnCours, demande: &str) {
        self.donner(demande, Issue::Refusee);
        self.lancement.agents.acces.tues.taire(&e.client.hote);
    }
}
