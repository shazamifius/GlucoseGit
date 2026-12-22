//! **Collaborer › Les accès à ce document** (🐞 4, sa demande du 22/11) : tout ce qui peut entrer
//! dans ce document, réuni sur une page, chaque accès avec son bouton pour le retirer — le
//! partage (ses codes, changés d'un geste), les IA de la porte (une à une), les programmes de
//! cette machine (l'accord « Toujours »). Chaque retrait existait déjà, éparpillé : cette page
//! n'en invente aucun, elle les rassemble.

use super::{appareils, changer, limiter};
use crate::app::GlucoseApp;
use crate::ui::question::{Question, Reponse, Suite};

pub(super) const ACCES: Reponse = Reponse::Choix(23);
const RETOUR: Reponse = Reponse::Choix(15);
const PROGRAMMES: Reponse = Reponse::Choix(17);
/// « Retirer cette IA de la porte » : `RETIRER_IA + rang`.
const RETIRER_IA: usize = 100;
/// Au-delà, les réponses sont à « Qui est entré ».
const APRES_LES_IA: usize = 200;

impl GlucoseApp {
    /// La page : ce qui a accès, et de quoi le retirer.
    pub(super) fn montrer_les_acces(&mut self, note: Option<String>) {
        let mut texte = String::new();
        let mut liste: Vec<(String, Reponse)> = Vec::new();
        match &self.lancement.agents.partage {
            None => texte.push_str("Le partage : ce document n'est pas partagé ; aucun code.\n\n"),
            Some(cp) => {
                let tien = if cp.code.peut_administrer() {
                    "permet d'administrer"
                } else if cp.code.peut_ecrire() {
                    "permet d'y travailler"
                } else {
                    "ne permet que de regarder"
                };
                texte.push_str(&format!(
                    "Le partage : un code pour regarder, un pour y travailler, un pour \
                     administrer. Le tien {tien}.\n\n"
                ));
                if cp.code.peut_ecrire() && appareils::gere_les_codes(cp) {
                    liste.push(("Changer les codes…".into(), changer::CHANGER));
                }
                if cp.code.peut_administrer() {
                    liste.push(("Qui est entré…".into(), appareils::QUI));
                    liste.push(("Limiter le lien…".into(), limiter::LIMITER));
                }
            }
        }
        let ia = self
            .etat_de_la_porte()
            .map(|e| e.accords)
            .unwrap_or_default();
        if ia.is_empty() {
            texte.push_str("Les IA de la porte : aucune.\n\n");
        } else {
            texte.push_str(&format!(
                "Les IA de la porte :\n{}\n\n",
                crate::app::porte_publique::une_ligne_par_ia(&ia)
            ));
            for (i, a) in ia.iter().enumerate() {
                let reponse = Reponse::Choix(RETIRER_IA + i);
                liste.push((format!("Retirer {}", a.signature()), reponse));
            }
        }
        if !cfg!(target_os = "android") {
            let noms = self.qui_a_ton_accord();
            if noms.is_empty() {
                texte.push_str("Les programmes de cette machine : aucun n'a ton accord.");
            } else {
                texte.push_str(&format!(
                    "Les programmes de cette machine : ont ton accord {}.",
                    noms.join(", ")
                ));
                liste.push(("Retirer l'accord des programmes…".into(), PROGRAMMES));
            }
        }
        liste.push(("Retour".into(), RETOUR));
        liste.push(("Fermer".into(), Reponse::Annuler));
        if let Some(n) = note {
            texte = format!("{n}\n\n{texte}");
        }
        let question = Question {
            titre: "Collaborer › Les accès à ce document".into(),
            texte,
            choix: liste,
            ..Default::default()
        };
        self.demander(question, Suite::Collaborer);
    }

    /// Retire l'IA dont le bouton a été pressé, puis rouvre la page : la liste dit ce qui reste.
    pub(super) fn retirer_l_ia_des_acces(&mut self, reponse: Reponse) -> bool {
        let Reponse::Choix(n) = reponse else {
            return false;
        };
        if !(RETIRER_IA..APRES_LES_IA).contains(&n) {
            return false;
        }
        self.retirer_une_ia(Reponse::Choix(n - RETIRER_IA));
        self.montrer_les_acces(Some("Cette IA n'a plus ta porte.".into()));
        true
    }
}
