//! **Collaborer › Les accès à ce document** (🐞 4, demande du 22/11) : tout ce qui peut entrer
//! dans ce document, réuni sur une page, chaque accès avec son bouton pour le retirer — le
//! partage (ses codes, changés d'un geste), les IA de la porte (une à une), les programmes de
//! cette machine (l'accord « Toujours »). Chaque retrait existait déjà, éparpillé : cette page
//! n'en invente aucun, elle les rassemble.

use super::{appareils, changer, donner, limiter, COPIER_ADMIN};
use crate::app::porte_publique::liste::sous_la_note;
use crate::app::GlucoseApp;
use crate::persist::documents::MONTRES;
use crate::ui::question::{Question, Reponse, Suite};

pub(super) const ACCES: Reponse = Reponse::Choix(23);
/// Les IA qui tiennent leur accès du canevas : un étage à elles.
pub(super) const LA_PORTE_DU_CANEVAS: Reponse = Reponse::Choix(33);
const RETOUR: Reponse = Reponse::Choix(15);
const LES_PROGRAMMES: Reponse = Reponse::Choix(17);

/// Ce qu'une part de la page dit, et ses boutons.
type Part = (String, Vec<(String, Reponse)>);

impl GlucoseApp {
    /// La page : ce qui a accès, et de quoi le retirer.
    pub(super) fn montrer_les_acces(&mut self) {
        self.lancement.agents.ia_montrees.au_debut();
        self.redire_les_acces("");
    }

    /// La même page, relue, sous ce qui vient d'avoir lieu.
    fn redire_les_acces(&mut self, note: &str) {
        let (partage, mut choix) = self.les_acces_du_partage();
        let (programmes, mut apres) = self.les_acces_des_programmes();
        apres.push(("Retour".into(), RETOUR));
        apres.push(("Fermer".into(), Reponse::Annuler));
        // La page garde la hauteur d'une liste : ses autres boutons prennent sur la place des IA.
        let place = MONTRES.saturating_sub(choix.len() + apres.len());
        let mut liste = self.lister_les_ia(place);
        let ia = match (liste.texte.as_str(), liste.precisions.is_empty()) {
            ("", _) => "Les IA qui ont un accès : aucune.".to_string(),
            (refusees, _) if liste.personne => {
                format!("Les IA qui ont un accès : aucune.\n{refusees}")
            }
            (pourquoi, true) => format!("Les IA qui ont un accès :\n{pourquoi}"),
            (permis, false) => {
                format!("Les IA qui ont un accès, la visite la plus ancienne d'abord :\n{permis}")
            }
        };
        choix.append(&mut liste.choix);
        choix.append(&mut apres);
        liste.choix = choix;
        let question = Question {
            titre: "Collaborer › Les accès à ce document".into(),
            texte: sous_la_note(note, format!("{partage}\n\n{ia}\n\n{programmes}")),
            focus: liste.evidence(),
            choix: liste.choix,
            precisions: liste.precisions,
            ..Default::default()
        };
        self.demander(question, Suite::Collaborer);
    }

    /// Le partage : ce que le code d'ici permet, et de quoi changer qui entre.
    fn les_acces_du_partage(&self) -> Part {
        let mut texte = String::new();
        let mut liste: Vec<(String, Reponse)> = Vec::new();
        match &self.lancement.agents.partage {
            None => texte.push_str("Le partage : ce document n'est pas partagé ; aucun code."),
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
                     administrer. Le tien {tien}."
                ));
                if cp.code.peut_administrer() && donner::la_salle_existe(cp) {
                    texte.push_str(
                        " Celui de tes autres appareils y peut tout, même arrêter le partage : ne \
                         le donne à personne.",
                    );
                    let copier = "Copier le code de tes autres appareils";
                    liste.push((copier.into(), COPIER_ADMIN));
                }
                if cp.code.peut_ecrire() && appareils::gere_les_codes(cp) {
                    liste.push(("Changer les codes…".into(), changer::CHANGER));
                }
                if cp.code.peut_administrer() {
                    liste.push(("Qui est entré…".into(), appareils::QUI));
                    liste.push(("Limiter le lien…".into(), limiter::LIMITER));
                }
            }
        }
        if self.le_canevas_a_sa_porte() {
            liste.push(("L'accès des IA à ce document…".into(), LA_PORTE_DU_CANEVAS));
        }
        (texte, liste)
    }

    /// Les programmes de cette machine ; rien au téléphone, qui n'en a pas.
    fn les_acces_des_programmes(&self) -> Part {
        let mut texte = String::new();
        let mut liste: Vec<(String, Reponse)> = Vec::new();
        if !cfg!(target_os = "android") {
            let noms = self.qui_a_ton_accord();
            if noms.is_empty() {
                texte.push_str("Les programmes de cette machine : aucun n'a ton accord.");
            } else {
                texte.push_str(&format!(
                    "Les programmes de cette machine : ont ton accord {}.",
                    noms.join(", ")
                ));
                liste.push(("Retirer l'accord des programmes…".into(), LES_PROGRAMMES));
            }
        }
        (texte, liste)
    }

    /// Retire l'IA dont le bouton a été pressé, ou déplace la liste, puis rouvre la page : elle dit
    /// ce qui reste.
    pub(super) fn retirer_l_ia_des_acces(&mut self, reponse: Reponse) -> bool {
        let Some(note) = self.repondre_a_la_liste(reponse) else {
            return false;
        };
        self.redire_les_acces(&note);
        true
    }
}
