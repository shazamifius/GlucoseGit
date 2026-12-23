//! **« Effacer ce canevas du relais… »** (fiche 503) : celui qui a créé la salle fait effacer tout ce
//! que le relais en garde. Chacun garde son fichier ; seule la copie du serveur part, et ses codes ne
//! mènent plus nulle part.
//!
//! Glucose ne dit « effacé » qu'une fois que **le relais l'a dit** ([`Nouvelle::Effacee`]) : jusque-là,
//! il est dans la salle comme avant. Chez tous, le document sort alors du partage et oublie son code.
//!
//! [`Nouvelle::Effacee`]: crate::salle::lien::Nouvelle::Effacee

use super::{CanevasPartage, Entree};
use crate::agents::publique::lien::EtatDuLien;
use crate::app::GlucoseApp;
use crate::salle::lien::Ordre;
use crate::ui::question::{Question, Reponse, Suite};

/// « Effacer ce canevas du relais… », dans la fenêtre de Collaborer.
pub(super) const EFFACER: Reponse = Reponse::Choix(29);
/// Sa confirmation.
const EFFACER_VRAIMENT: Reponse = Reponse::Choix(30);
const RETOUR: Reponse = Reponse::Choix(15);

const CE_QUE_CA_FAIT: &str =
    "Le relais efface tout ce qu'il garde de ce canevas, et ses codes ne mènent plus nulle part.\n\n\
     Ton fichier et ceux des autres ne changent pas : chacun garde le canevas tel qu'il l'a. Ce que \
     quelqu'un a fait hors ligne reste chez lui.\n\nOn ne peut pas revenir en arrière.";
const PAS_RELIE: &str = "Pas relié au relais : rien n'est effacé. Réessaie une fois relié.";
const ARRIVE_ENCORE: &str =
    "Le canevas arrive encore du relais : rien n'est effacé. Réessaie quand il est là en entier.";
const EN_ROUTE: &str = "Le relais efface ce canevas…";
const NE_SAIT_PAS: &str =
    "Ce relais ne sait pas effacer un canevas : il est d'une version d'avant. Rien n'a changé.";

/// **Où en est l'effacement**, vu d'ici.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Effacement {
    #[default]
    Non,
    /// Demandé d'ici, par l'administrateur : le relais n'a pas encore répondu.
    Demande,
    /// La salle n'existe plus ; `d_ici` : c'est cette fenêtre qui l'a demandé.
    Fait { d_ici: bool },
}

/// **Le bouton se montre-t-il ?** À l'administrateur seul, et si son relais a dit savoir le faire : un
/// bouton n'apparaît que s'il marche, quel que soit le serveur en service.
pub(super) fn peut_effacer(cp: &CanevasPartage) -> bool {
    cp.code.peut_administrer() && cp.qui_entre.sait_effacer
}

/// **Ce qu'on en dit**, selon qui l'a demandé, et si l'on attendait encore le canevas.
fn ce_qui_s_est_passe(d_ici: bool, entree: Entree) -> &'static str {
    match (d_ici, entree) {
        (true, _) => "Effacé du relais. Ton fichier n'a pas changé.",
        (false, Entree::AttendLaBase) => {
            "Ce canevas a été effacé du relais : ce code ne mène plus nulle part."
        }
        (false, _) => {
            "Celui qui a créé ce partage l'a effacé du relais : ce canevas n'est plus partagé. Ton \
             fichier garde tout ce que tu y vois."
        }
    }
}

impl GlucoseApp {
    /// Ce que l'effacement fera, avant de le faire.
    pub(super) fn demander_d_effacer_du_relais(&mut self) {
        let question = Question {
            titre: "Collaborer › Effacer ce canevas du relais".into(),
            texte: CE_QUE_CA_FAIT.into(),
            choix: vec![
                ("Effacer du relais".into(), EFFACER_VRAIMENT),
                ("Retour".into(), RETOUR),
            ],
            // Entrée ne détruit pas : l'évidence est à « Retour ».
            focus: 1,
            ..Default::default()
        };
        self.demander(question, Suite::Collaborer);
    }

    /// La réponse à « Effacer » ; rend `false` si elle n'est pas pour lui.
    pub(super) fn effacer_du_relais(&mut self, reponse: Reponse) -> bool {
        match reponse {
            EFFACER => self.demander_d_effacer_du_relais(),
            EFFACER_VRAIMENT => {
                let note = self.ordonner_l_effacement();
                self.montrer_collaborer_avec(note.map(Into::into));
            }
            _ => return false,
        }
        true
    }

    /// L'ordre part si tout ce que la salle garde est déjà ici, et si l'on est relié : le relais
    /// répond à l'instant, ou rien ne s'est fait. Rend ce qu'il faut en dire.
    fn ordonner_l_effacement(&mut self) -> Option<&'static str> {
        let cp = self.lancement.agents.partage.as_mut()?;
        if !peut_effacer(cp) {
            return None;
        }
        if cp.lien.etat() != EtatDuLien::Relie {
            return Some(PAS_RELIE);
        }
        if cp.entree.attend() {
            return Some(ARRIVE_ENCORE);
        }
        cp.effacement = Effacement::Demande;
        cp.lien
            .envoyer(Ordre::Admin("{\"t\":\"effacer\"}".to_string()));
        Some(EN_ROUTE)
    }

    /// La salle refuse un message pendant qu'on lui demande d'effacer : un relais d'avant.
    pub(super) fn le_relais_n_efface_pas(&mut self) {
        let cp = self.lancement.agents.partage.as_mut();
        if let Some(cp) = cp.filter(|cp| cp.effacement == Effacement::Demande) {
            cp.effacement = Effacement::Non;
            self.dire_dans_collaborer(NE_SAIT_PAS);
        }
    }

    /// Le relais l'a dit : la sortie attend [`GlucoseApp::sortir_du_canevas_efface`].
    pub(super) fn la_salle_est_effacee(&mut self) {
        if let Some(cp) = self.lancement.agents.partage.as_mut() {
            let d_ici = cp.effacement == Effacement::Demande;
            cp.effacement = Effacement::Fait { d_ici };
        }
    }

    /// **Sortir d'une salle effacée**, une fois posé tout ce qui en était arrivé : un geste ouvert
    /// (une frappe, un nœud qu'on tient) retient les gestes des autres, et le relais ne les redira
    /// plus. Le document s'écrit, oublie son code, et reste ici.
    pub(super) fn sortir_du_canevas_efface(&mut self) {
        let Some(cp) = self.lancement.agents.partage.as_ref() else {
            return;
        };
        let (Effacement::Fait { d_ici }, entree) = (cp.effacement, cp.entree) else {
            return;
        };
        if self.store.des_arrivees_attendent() {
            return;
        }
        self.consigner();
        if let Some(document) = self.disque.objets.document() {
            let document = document.display().to_string();
            if let Err(e) = super::reprise::retenir(&self.disque.canevas, &document, None) {
                crate::dire_erreur!("[Glucose] canevas effacé du relais : code pas oublié ({e})");
            }
        }
        self.quitter_le_canevas_partage();
        self.dire_dans_collaborer(ce_qui_s_est_passe(d_ici, entree));
        self.sonder();
    }

    /// Dit cela dans la fenêtre de Collaborer si elle est ouverte, sinon en bas de l'écran.
    fn dire_dans_collaborer(&mut self, phrase: &str) {
        if matches!(self.ui.question, Some((_, Suite::Collaborer))) {
            self.montrer_collaborer_avec(Some(phrase.into()));
        } else {
            self.ui.show_toast_a_lire(phrase);
        }
    }
}

#[cfg(test)]
mod tests;
