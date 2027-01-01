//! **« Arrêter de partager »** (fiches 503 et 732) : celui qui a créé la salle fait effacer tout ce
//! que le relais en garde, et la porte aux IA se ferme avec. Chacun garde son fichier ; seule la copie du serveur part, et ses codes ne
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
use crate::ui::onglets::MenuDesOnglets;
use crate::ui::question::{Question, Reponse, Suite};

/// « Arrêter de partager », dans « Partager » et dans la fenêtre de Collaborer.
pub(super) const EFFACER: Reponse = Reponse::Choix(29);
/// Sa confirmation.
const EFFACER_VRAIMENT: Reponse = Reponse::Choix(30);
const RETOUR: Reponse = Reponse::Choix(46);
/// Seule la porte aux IA est ouverte : arrêter la ferme.
pub(super) const FERMER_LA_PORTE: Reponse = Reponse::Choix(47);

const CE_QUE_CA_FAIT: &str =
    "Plus personne n'entre : les codes ne mènent plus nulle part, et notre serveur efface ce qu'il \
     gardait.\n\nRien ne disparaît chez les autres : chacun garde le document tel qu'il l'a, et tu \
     gardes le tien. Ce que quelqu'un a écrit sans réseau, et qui n'est pas encore arrivé ici, reste \
     chez lui.";
const LES_IA_AUSSI: &str = "\n\nLes IA d'internet n'entrent plus non plus.";
const SANS_RETOUR: &str =
    "\n\nCe partage ne se reprend pas ; tu pourras en ouvrir un autre, avec des codes neufs.";
const PAS_RELIE: &str = "Pas relié : le partage continue. Réessaie plus tard.";
const ARRIVE_ENCORE: &str = "Le document arrive encore : le partage continue.";
const EN_ROUTE: &str = "Le partage s'arrête…";
const NE_SAIT_PAS: &str =
    "Ce serveur ne sait pas arrêter un partage : il est d'une version d'avant. Rien n'a changé.";
const SANS_REPONSE: &str =
    "Le réseau est tombé avant la réponse : le partage n'est peut-être pas arrêté.";
const IL_CONTINUE: &str = "Le réseau est revenu : le partage n'est pas arrêté, il continue.";
const PORTE_FERMEE: &str = "Les IA d'internet n'y entrent plus.";

/// **Où en est l'effacement**, vu d'ici.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Effacement {
    #[default]
    Non,
    /// Demandé d'ici, par l'administrateur : le relais n'a pas encore répondu.
    Demande,
    /// Demandé, et le réseau est tombé avant la réponse. **Il ne se redemande pas seul** : au retour, quelqu'un a pu écrire.
    SansReponse,
    /// La salle n'existe plus ; `d_ici` : c'est cette fenêtre qui l'a demandé.
    Fait { d_ici: bool },
}

/// **Le bouton se montre-t-il ?** À l'administrateur seul, et si son relais a dit savoir le faire : un
/// bouton n'apparaît que s'il marche, quel que soit le serveur en service.
pub(super) fn peut_effacer(cp: &CanevasPartage) -> bool {
    cp.code.peut_administrer() && cp.qui_entre.sait_effacer
}

/// **L'administrateur le voit aussi hors ligne** : le bouton dit alors ce qui manque. Seul un relais d'avant, qui répond, l'ôte.
pub(super) fn arreter_se_montre(cp: &CanevasPartage) -> bool {
    let muet = cp.lien.etat() != EtatDuLien::Relie;
    peut_effacer(cp) || (muet && cp.code.peut_administrer())
}

/// **Ce qu'on en dit**, selon qui l'a demandé, et si l'on attendait encore le canevas.
fn ce_qui_s_est_passe(d_ici: bool, entree: Entree) -> &'static str {
    match (d_ici, entree) {
        (true, _) => "Le partage est arrêté. Ton document n'a pas changé.",
        (false, Entree::AttendLaBase) => {
            "Ce partage a été arrêté : ce code ne mène plus nulle part."
        }
        (false, _) => {
            "Celui qui partageait ce document a arrêté. Il est à toi seul maintenant, avec tout ce que \
             tu y vois."
        }
    }
}

impl GlucoseApp {
    /// Ce que l'effacement fera, avant de le faire.
    pub(super) fn demander_d_effacer_du_relais(&mut self) {
        let aux_ia = self.lancement.agents.publique.is_some() || self.le_canevas_a_des_ia();
        let les_ia = if aux_ia { LES_IA_AUSSI } else { "" };
        let question = Question {
            titre: "Arrêter de partager".into(),
            texte: format!("{CE_QUE_CA_FAIT}{les_ia}{SANS_RETOUR}"),
            choix: vec![
                ("Arrêter de partager".into(), EFFACER_VRAIMENT),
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
                self.montrer_le_partage(note.map(Into::into));
            }
            RETOUR => self.montrer_le_partage(None),
            FERMER_LA_PORTE => {
                self.fermer_la_porte_publique();
                self.montrer_le_partage(Some(PORTE_FERMEE.into()));
            }
            _ => return false,
        }
        true
    }

    /// L'ordre part si tout ce que la salle garde est déjà ici, et si l'on est relié : le relais
    /// répond à l'instant, ou rien ne s'est fait. Rend ce qu'il faut en dire.
    fn ordonner_l_effacement(&mut self) -> Option<&'static str> {
        let cp = self.lancement.agents.partage.as_mut()?;
        if !cp.code.peut_administrer() {
            return None;
        }
        if cp.lien.etat() != EtatDuLien::Relie {
            // Déjà demandé, et sans réponse : la salle est peut-être effacée, « il continue » mentirait.
            return Some(match cp.effacement {
                Effacement::Demande | Effacement::SansReponse => SANS_REPONSE,
                _ => PAS_RELIE,
            });
        }
        if !cp.qui_entre.sait_effacer {
            return Some(NE_SAIT_PAS);
        }
        if cp.entree.attend() {
            return Some(ARRIVE_ENCORE);
        }
        cp.effacement = Effacement::Demande;
        cp.lien.envoyer(Ordre::Effacer);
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
            let d_ici = matches!(cp.effacement, Effacement::Demande | Effacement::SansReponse);
            cp.effacement = Effacement::Fait { d_ici };
        }
    }

    /// La connexion est tombée avant la réponse : nul ne sait si la salle a effacé, et cela se dit.
    pub(super) fn l_arret_est_sans_reponse(&mut self) {
        let cp = self.lancement.agents.partage.as_mut();
        if let Some(cp) = cp.filter(|cp| cp.effacement == Effacement::Demande) {
            cp.effacement = Effacement::SansReponse;
            self.dire_dans_collaborer(SANS_REPONSE);
        }
    }

    /// La salle répond de nouveau : elle existe encore.
    pub(super) fn l_arret_n_a_pas_eu_lieu(&mut self) {
        let cp = self.lancement.agents.partage.as_mut();
        if let Some(cp) = cp.filter(|cp| cp.effacement == Effacement::SansReponse) {
            cp.effacement = Effacement::Non;
            self.dire_dans_collaborer(IL_CONTINUE);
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
        // Un retour en train de se jouer tient aussi ce que la salle avait donné.
        if self.store.des_arrivees_attendent() || self.un_retour_se_joue() {
            return;
        }
        self.consigner();
        if let Some(document) = self.disque.objets.document() {
            self.oublier_la_salle(&document);
        }
        self.quitter_le_canevas_partage();
        if d_ici {
            self.fermer_la_porte_publique();
        }
        self.dire_dans_collaborer(ce_qui_s_est_passe(d_ici, entree));
        self.sonder();
    }

    /// Dit cela là où l'on regarde le partage — son panneau, la fenêtre de Collaborer —, sinon en bas de l'écran.
    pub(super) fn dire_dans_collaborer(&mut self, phrase: &str) {
        let panneau = matches!(self.ui.onglets.menu, Some(MenuDesOnglets::Partager));
        match self.ui.question {
            Some((_, Suite::Collaborer)) => self.montrer_collaborer_avec(Some(phrase.into())),
            None if panneau => self.montrer_le_partage(Some(phrase.into())),
            _ => self.ui.show_toast_a_lire(phrase),
        }
    }
}

#[cfg(test)]
mod tests;
