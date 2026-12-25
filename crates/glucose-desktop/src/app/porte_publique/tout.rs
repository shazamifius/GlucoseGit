//! **Un document entier à une IA** (🐞 317) : les questions qui le donnent, et la vérification à chaque appel.
//!
//! # ACCES-6 — un accès vaut pour le document qu'on a dit
//!
//! La question nomme le document ouvert, et c'est lui qui s'ouvre. L'utilisateur en ouvre un autre, l'IA y frappe :
//! l'appel est refusé sans rien dire de ce document, et la question se pose pour lui, une fois. « Refuser » vaut
//! pour ce document jusqu'à ce que Glucose se ferme ; la liste de la porte rouvre la question.

use super::acces::{
    en_mots, presenter, reglages, titre, EnCours, Pour, DROITS, DUREE, LE_CODE, OU, PARTOUT,
    RETIRER, TOUT,
};
use crate::agents::publique::accords::{self, Accord, Document, Droits, Duree, Lesquels};
use crate::agents::publique::oauth::Issue;
use crate::app::GlucoseApp;
use crate::ui::question::{Question, Reponse};
use std::sync::PoisonError;

/// **Le document ouvert quand la question s'est posée** : ce qu'elle nomme est ce qui se donne.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ici {
    /// Ce qui le reconnaît ; rien tant qu'il n'a aucun fichier.
    pub tenu: Option<String>,
    pub nom: String,
    /// Sinon, l'accès ne vaut que cette fois : un brouillon n'est encore le document de personne.
    pub enregistre: bool,
}

impl EnCours {
    /// Jusqu'à quand vaut un accès à tout ce document.
    pub(super) fn duree_sur_tout(&self) -> Duree {
        match self.ici.enregistre || self.tous {
            true => self.duree,
            false => Duree::CetteFois,
        }
    }
}

/// Ce que dit une question dont le document n'est pas enregistré.
const PAS_ENREGISTRE: &str =
    "Il n'est pas encore enregistré : cet accès ne vaut que cette fois, même si tu \
     l'enregistres ensuite.";

/// **Tout le document** : ce qu'un accès sans membrane donne, et jusqu'où il va.
pub(super) fn question_tout_le_document(e: &EnCours, annuler: &str) -> Question {
    let (peut, fera, verbe) = match e.ecrire {
        true => ("lire et écrire", "lira et écrira", "lire et écrire"),
        false => ("lire seulement", "lira", "lire"),
    };
    let nom = &e.ici.nom;
    let (dans, ou, jusqu_ou) = match e.tous {
        true => (
            "tous mes documents".to_string(),
            "tous mes documents".to_string(),
            "tous tes documents, y compris ceux que tu ouvriras plus tard".to_string(),
        ),
        false => (
            nom.clone(),
            format!("{nom} seulement"),
            format!("{nom}, et dans aucun autre"),
        ),
    };
    let duree = e.duree_sur_tout();
    let rangees = vec![
        ("Quels documents", PARTOUT, ou),
        ("Ce qu'elle peut", DROITS, peut.to_string()),
        ("Jusqu'à quand", DUREE, en_mots(duree).into()),
    ];
    let suite = vec![
        (format!("Autoriser à {verbe} dans {dans}"), Reponse::Oui),
        ("Revenir".into(), Reponse::Annuler),
    ];
    let (choix, precisions) = reglages(rangees, suite);
    let figee = !e.ici.enregistre && !e.tous;
    let mut texte = format!(
        "{}\n\n{LE_CODE}\n\nElle {fera} dans {jusqu_ou}. Les membranes personnelles et ce qu'on y a écrit partent \
         aussi chez {}, et ne se reprennent pas. Chacun de ses gestes sera signé de son nom et s'annulera par \
         {annuler}.",
        presenter(&e.client),
        e.client.hote
    );
    if figee {
        texte.push_str(&format!("\n\n{PAS_ENREGISTRE}"));
    }
    Question {
        titre: titre(e),
        texte,
        choix,
        precisions,
        eteintes: figee.then_some(DUREE).into_iter().collect(),
        ..Default::default()
    }
}

/// **Un accès d'avant** : Entrée mène au choix d'une membrane, qui ne donne rien encore.
pub(super) fn question_d_avant(e: &EnCours, permis: &str) -> Question {
    let (qui, nom) = (e.signature(), &e.ici.nom);
    let mut texte = format!(
        "{qui} : son accès date d'avant, {permis}. Il valait pour tous les documents que tu ouvrais.\n\nUne IA peut \
         désormais n'avoir qu'une membrane, ou qu'un seul document. Que garde-t-elle ici ? En attendant ta réponse, \
         elle ne lit et n'écrit plus rien."
    );
    if !e.ici.enregistre {
        texte.push_str(&format!("\n\nPour {nom} : {PAS_ENREGISTRE}"));
    }
    Question {
        titre: format!("{} lisait tous tes documents", e.client.hote),
        texte,
        choix: vec![
            ("Lui choisir une membrane…".into(), OU),
            (format!("Lui laisser {nom}, et lui seul"), TOUT),
            ("Lui reprendre son accès".into(), RETIRER),
            ("Plus tard".into(), Reponse::Annuler),
        ],
        ..Default::default()
    }
}

/// **Un document de plus ?** Entrée refuse : rien ne s'ouvre d'un geste distrait.
pub(super) fn question_ici_aussi(e: &EnCours, permis: &str) -> Question {
    let (qui, nom) = (e.signature(), &e.ici.nom);
    let peut = if e.ecrire { "lire et écrire" } else { "lire" };
    let mut texte = format!(
        "{qui} peut déjà {permis}. Elle demande maintenant {nom}, que tu as ouvert, et que tu ne lui as pas \
         donné.\n\nSi tu acceptes, elle pourra y {peut} aussi, membranes personnelles comprises. Ce qu'elle lit part \
         chez {}, et ne se reprend pas. Refuser vaut pour ce document, jusqu'à ce que Glucose se ferme.",
        e.client.hote
    );
    if !e.ici.enregistre {
        texte.push_str(&format!("\n\n{PAS_ENREGISTRE}"));
    }
    Question {
        titre: format!("{} demande aussi {nom}", e.client.hote),
        texte,
        choix: vec![
            (format!("L'autoriser dans {nom} aussi"), Reponse::Oui),
            ("Lui reprendre tout son accès".into(), RETIRER),
            (format!("Refuser pour {nom}"), Reponse::Annuler),
        ],
        focus: 2,
        ..Default::default()
    }
}

impl GlucoseApp {
    /// Le document ouvert, tel qu'une question le nomme.
    pub(super) fn ici(&self) -> Ici {
        let chemin = self.chemin_enregistre();
        Ici {
            tenu: self.document_tenu(),
            nom: accords::nommer(chemin.as_deref()),
            enregistre: chemin.is_some(),
        }
    }

    /// Où le document ouvert est enregistré ; rien pour un brouillon.
    fn chemin_enregistre(&self) -> Option<String> {
        let e = self.disque.ecriture.as_ref().filter(|e| !e.brouillon)?;
        Some(e.chemin.display().to_string())
    }

    /// **Cet accès ouvre-t-il le document d'à présent ?** Sinon, la question se pose. L'IA, elle, n'apprend que
    /// « pas ouvert ».
    pub(super) fn ouvre_ce_document(&mut self, a: &Accord) -> bool {
        let Some(ou) = a.lesquels() else {
            return false;
        };
        let tenu = self.document_tenu();
        if !ou.couvre(tenu.as_deref()) {
            self.demander_pour_ce_document(a);
            return false;
        }
        let ailleurs = |d: &Document| {
            Some(&d.tenu) == tenu.as_ref()
                && d.chemin.as_deref() != self.chemin_enregistre().as_deref()
        };
        if ou.nommes().iter().any(ailleurs) {
            self.noter_l_endroit_du_document();
        }
        true
    }

    /// La liste de la porte le nommera comme il s'appelle maintenant.
    fn noter_l_endroit_du_document(&self) {
        let (Some(tenu), Some(chemin)) = (self.document_tenu(), self.chemin_enregistre()) else {
            return;
        };
        let fait =
            self.sur_l_etat_de_la_porte(|etat| etat.noter_l_endroit(&tenu, &chemin).then_some(()));
        if let Some(((), Err(e))) = fait {
            crate::dire_erreur!("[Glucose] porte publique, le document a changé de place : {e}");
        }
    }

    /// **Un geste sur les accords**, porte ouverte ou fermée, puis ce que le disque en a noté. Rien ne s'écrit si le
    /// geste ne rend rien.
    pub(super) fn sur_l_etat_de_la_porte<R>(
        &self,
        geste: impl FnOnce(&mut accords::Etat) -> Option<R>,
    ) -> Option<(R, Result<(), String>)> {
        let fichier = &self.disque.porte_publique;
        let faire = |etat: &mut accords::Etat| {
            let rendu = geste(etat)?;
            Some((rendu, accords::enregistrer(fichier, etat)))
        };
        match &self.lancement.agents.publique {
            Some(l) => faire(
                &mut l
                    .guichet
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .etat,
            ),
            None => accords::charger(fichier)
                .ok()
                .and_then(|mut e| faire(&mut e)),
        }
    }

    /// **Une IA frappe dans un document qu'elle n'a pas** : la question se pose si l'écran est libre, une seule fois
    /// par adresse et par document.
    pub(super) fn demander_pour_ce_document(&mut self, a: &Accord) {
        let tenu = self.document_tenu();
        let tues = &self.lancement.agents.acces.tues;
        if tues.se_tait_ici(&a.hote, tenu.as_deref())
            || self.ui.question.is_some()
            || self.les_ia_sont_refusees_ici()
        {
            return;
        }
        let maintenant = crate::app::agents::a_present();
        self.montrer_l_acces(EnCours::ici_aussi(a, self.ici(), maintenant), None);
    }

    /// **Le document que la question nommait**, prêt à se donner. Rien ne se donne s'il a changé entre-temps, ou si
    /// l'IA n'attend plus.
    fn celui_de_la_question(&mut self, e: &EnCours) -> Result<Document, String> {
        if !self.attend_encore(e) {
            return Err(e.n_attend_plus());
        }
        if self.document_tenu() != e.ici.tenu {
            return Err("Le document a changé pendant la question : rien n'est donné.".into());
        }
        // Une page neuve n'a de fichier qu'à son premier geste, et c'est par lui qu'elle se reconnaît.
        self.s_assurer_d_un_fichier()?;
        let tenu = self.document_tenu().ok_or(
            "Glucose ne sait pas reconnaître ce document sur ce disque : rien n'est donné.",
        )?;
        Ok(Document {
            tenu,
            chemin: self.chemin_enregistre(),
            cette_fois: !e.ici.enregistre,
        })
    }

    /// **Ce que donne « Autoriser »**, sur tout le document, ou sur tous.
    pub(super) fn issue_sur_tout(&mut self, e: &EnCours) -> Result<Issue, String> {
        let ou = match e.tous {
            true if !self.attend_encore(e) => return Err(e.n_attend_plus()),
            true => Lesquels::Tous,
            false => Lesquels::Ceux(vec![self.celui_de_la_question(e)?]),
        };
        let droits = Droits::Tout {
            ecrire: e.ecrire,
            ou,
        };
        Ok(Issue::Accordee(droits, e.duree_sur_tout()))
    }

    /// « Autoriser », sur tout : l'issue part au guichet, ou la raison se dit et la question revient.
    pub(super) fn autoriser_tout(&mut self, e: &EnCours) {
        let Pour::Demande { demande, .. } = &e.pour else {
            return;
        };
        match self.issue_sur_tout(e) {
            Ok(issue) => self.donner(demande, issue),
            Err(pourquoi) => {
                self.ui.show_toast_a_lire(pourquoi);
                self.reposer_a_l_ia(e);
            }
        }
    }

    /// « Lui laisser celui-ci, et lui seul » : un accès d'avant ne garde que le document ouvert.
    pub(super) fn laisser_ce_document(&mut self, e: &EnCours) {
        match self.celui_de_la_question(e) {
            Ok(document) => {
                let ou = Lesquels::Ceux(vec![document]);
                let droits = Droits::Tout {
                    ecrire: e.ecrire,
                    ou,
                };
                self.regler_l_acces_d_avant(&e.client.id, droits);
            }
            Err(pourquoi) => self.ui.show_toast_a_lire(pourquoi),
        }
    }

    /// « L'autoriser ici aussi » : ce document s'ajoute aux siens.
    pub(super) fn ouvrir_ce_document_aussi(&mut self, e: &EnCours) {
        let dit = match self.celui_de_la_question(e) {
            Err(pourquoi) => pourquoi,
            Ok(document) => {
                let nom = document.nom();
                let fait =
                    self.sur_l_etat_de_la_porte(|etat| etat.ouvrir_aussi(&e.client.id, document));
                match fait {
                    None => e.n_attend_plus(),
                    Some((a, Ok(()))) => format!("{} entre aussi dans {nom}.", a.signature()),
                    Some((a, Err(e))) => format!(
                        "{} entre aussi dans {nom}, mais le disque ne l'a pas noté ({e}) : Glucose le redemandera \
                         au prochain lancement.",
                        a.signature()
                    ),
                }
            }
        };
        self.ui.show_toast_a_lire(dit);
        self.sonder();
    }

    /// « Refuser pour ce document » : l'adresse n'y repose plus la question.
    pub(super) fn refuser_ce_document(&mut self, e: &EnCours) {
        // Une page neuve reçoit son fichier : sans lui, son premier geste en ferait un autre document, et la question
        // reviendrait.
        if e.ici.tenu.is_none() && self.document_tenu().is_none() {
            if let Err(e) = self.s_assurer_d_un_fichier() {
                crate::dire_erreur!(
                    "[Glucose] porte publique, un document refusé sans fichier : {e}"
                );
            }
        }
        let tenu = e.ici.tenu.clone().or_else(|| self.document_tenu());
        let tues = &mut self.lancement.agents.acces.tues;
        tues.taire_ici(&e.client.hote, tenu);
    }
}
