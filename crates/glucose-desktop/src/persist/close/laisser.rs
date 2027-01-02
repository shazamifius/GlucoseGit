//! **Quitter garde, et ne demande rien** (fiches 686 et 743) : par où passe tout document qu'on laisse, la fenêtre qui se ferme
//! comme un autre qui s'ouvre.
//!
//! Un travail sans nom a déjà tout dans son brouillon : il prend sa place parmi les documents, sous ses premiers mots. La question
//! d'avant ne protégeait rien, et sa réponse « Ne pas enregistrer » était le seul bouton qui effaçait un travail sans retour.
//! Jeter est un geste à part, qui se défait ([`crate::persist::documents::jeter`]).
//!
//! **Ranger ne se fait jamais à moitié** : rien ne se range tant qu'il manque quelque chose au fichier, et un rangement refusé
//! laisse le brouillon où il est. Le lancement suivant le rouvre.

use crate::app::GlucoseApp;
use crate::persist::ecriture::vide::est_muette;
use crate::ui::question::{Question, Reponse};
use glucose_core::store::est_vierge;

/// « Enregistrer ailleurs… », aux questions d'un travail sans nom.
pub(crate) const AILLEURS: Reponse = Reponse::Choix(0);

/// **Il manque des changements à son brouillon** : lui reste, avec ce qu'il a. `ou` : combien attendent, s'ils sont à l'abri sur un
/// autre disque, et si l'on peut choisir un endroit (au téléphone, non).
pub(super) fn question_du_brouillon(
    label: &str,
    (combien, a_l_abri, ou): (usize, bool, bool),
) -> Question {
    let (quoi, perdre) = match combien {
        0 | 1 => (
            "ton dernier changement n'y est pas".to_string(),
            "le perdre",
        ),
        n => (
            format!("tes {n} derniers changements n'y sont pas"),
            "les perdre",
        ),
    };
    let (sinon, quitter) = match a_l_abri {
        true => (
            "Si tu quittes quand même, Glucose les garde à l'abri et te les rendra",
            "Quitter quand même".to_string(),
        ),
        false => (
            "Si tu fermes, seul ce qui manque est perdu : le reste est gardé",
            format!("Fermer et {perdre}"),
        ),
    };
    Question {
        titre: "Le disque refuse d'enregistrer".into(),
        texte: format!("« {label} » : {quoi}, le disque est plein ou débranché. {sinon}."),
        choix: des_choix(ou, quitter),
        ..Default::default()
    }
}

/// **Aucun fichier n'a jamais pu naître** : la seule où tout se perdrait.
fn question_de_ce_qui_n_est_nulle_part(label: &str, ou: bool) -> Question {
    Question {
        titre: "Ce travail n'est écrit nulle part".into(),
        texte: format!(
            "« {label} » n'est que dans cette fenêtre : le disque refuse, il est plein ou débranché. Si tu fermes, tout est perdu."
        ),
        choix: des_choix(ou, "Fermer et tout perdre".into()),
        ..Default::default()
    }
}

/// Ce qui garde d'abord, ce qui perd ensuite.
fn des_choix(ou: bool, quitter: String) -> Vec<(String, Reponse)> {
    let ailleurs = ou.then(|| ("Enregistrer ailleurs…".into(), AILLEURS));
    let reste = [
        ("Réessayer".into(), Reponse::Oui),
        (quitter, Reponse::Non),
        ("Annuler".into(), Reponse::Annuler),
    ];
    ailleurs.into_iter().chain(reste).collect()
}

impl GlucoseApp {
    /// Y a-t-il un sélecteur où choisir un endroit ?
    pub(super) fn choisit_ou(&self) -> bool {
        !self.ui.documents_ranges
    }

    /// **Un travail que rien ne nomme** : dans un brouillon, ou dans aucun fichier.
    pub(crate) fn sans_nom(&self) -> bool {
        match &self.disque.ecriture {
            Some(e) => e.brouillon,
            None => self.is_dirty(),
        }
    }

    /// **Garde tout ce qui est ici, pour qu'on puisse partir** ; sinon, rend la question qui le dit.
    pub(super) fn garder_ou_demander(&mut self) -> Option<Question> {
        // Une frappe se valide avant que le document ne choisisse son nom : c'est peut-être son premier mot.
        self.terminer_les_gestes_en_cours();
        self.consigner();
        let retient = self.ce_qui_retient();
        if retient.is_some() || !self.sans_nom() {
            return retient;
        }
        if self.rien_n_y_fut_ecrit() {
            self.ne_rien_en_laisser();
            return None;
        }
        if self.ranger_dans_les_documents() {
            return None;
        }
        // Refusé : son brouillon reste, et se rouvrira. Copié là-bas, mais pas jusqu'au bout, la question le dit.
        match self.disque.ecriture {
            Some(_) => self.ce_qui_retient(),
            None => Some(question_de_ce_qui_n_est_nulle_part(
                &self.document_label(),
                self.choisit_ou(),
            )),
        }
    }

    /// Une carte posée sans un mot, refermée ou non, n'est pas un travail. Un canevas partagé en est un : il sait revenir dans sa salle.
    pub(crate) fn rien_n_y_fut_ecrit(&mut self) -> bool {
        est_vierge(&self.store.project, est_muette)
            && self.salle_du_document().is_none()
            && (self.disque.ecriture.as_mut())
                .is_some_and(|e| e.brouillon && e.rien_n_y_fut_ecrit())
    }

    /// Le seul endroit où Glucose efface un brouillon ; ses mots viennent d'être lus, geste par geste ([`est_muette`]).
    fn ne_rien_en_laisser(&mut self) {
        if let Some(e) = self.disque.ecriture.take() {
            e.abandonner();
        }
        self.partir_de_ce_qu_on_voit();
        self.saved_version = self.store.version;
    }
}
