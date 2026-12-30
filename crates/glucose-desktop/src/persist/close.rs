//! Fermer la fenêtre sans perdre le travail (R-48, INVARIANT SAVE-3).
//!
//! Un document propre se ferme sans un mot. Un document modifié pose la question, et la
//! réponse passe par [`GlucoseApp::close_with`], qui relit l'état « modifié » **après**
//! l'enregistrement : tant que le document l'est encore, rien n'a été écrit, donc la
//! fenêtre reste ouverte. Fermer après un échec d'écriture serait une version pire du
//! défaut qu'on répare.
//!
//! L'état « modifié » n'est pas réinventé ici : c'est `store.version != saved_version`,
//! lu par `is_dirty()` (SAVE-2). Deux mécanismes finiraient par diverger.
//!
//! # La réponse arrive plus tard (POPUP-1, fiche 58)
//!
//! La question se dessine dans Glucose, qui continue de se dessiner pendant qu'elle attend :
//! la fermeture ne tient plus la boucle jusqu'à une réponse, elle a une **suite** — quitter
//! ([`Apres`]), ouvrir un autre document ([`Ensuite`]) — qui part quand la réponse arrive.
//! « Annuler », ou un enregistrement raté, ne fait rien partir. Et chaque réponse dit ce
//! qu'elle fait : les boîtes du système ne savaient pas nommer leurs boutons, il fallait
//! écrire « Oui — enregistrer puis fermer » dans le texte.

use crate::app::GlucoseApp;
use crate::ui::question::{Question, Reponse, Suite};
use std::path::PathBuf;

/// Ce que l'utilisateur répond quand on ferme une fenêtre au document modifié.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseChoice {
    /// Enregistrer, puis fermer — et **ne pas** fermer si l'enregistrement échoue.
    Save,
    /// Fermer en abandonnant les modifications.
    Discard,
    /// Ne pas fermer.
    Cancel,
}

impl CloseChoice {
    /// La réponse à la question, traduite : « Annuler », comme tout ce qui n'est pas un oui
    /// ou un non, ne ferme rien.
    fn de(reponse: Reponse) -> Self {
        match reponse {
            Reponse::Oui => Self::Save,
            Reponse::Non => Self::Discard,
            _ => Self::Cancel,
        }
    }
}

/// **Ce qui suit la fermeture du document.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Apres {
    /// La croix : la fenêtre part, et la boucle s'arrête.
    Quitter,
    /// La mise à jour prête : ce qui relance — l'installeur posé ici, ou Glucose déjà
    /// remplacé — démarre, puis Glucose se ferme (fiche 48).
    Installer(PathBuf),
}

/// **Ce qui suit un enregistrement** qu'une question a demandé : rien (`Ctrl+S`), fermer, ou
/// laisser le document pour un autre. Un travail sans nom choisit d'abord où s'écrire — un
/// sélecteur qui ne tient plus la boucle (DIAL-2) : la suite attend son choix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Puis {
    Rien,
    Fermer(Apres),
    Laisser(Ensuite),
}

/// **Ce qu'on ouvre à la place du document qu'on quitte** (BROUILLON-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ensuite {
    /// Ce document-ci.
    Ouvrir(PathBuf),
    /// Un document vierge (`Ctrl+N`).
    Vierge,
    /// **Rejoindre un canevas partagé** par ce code (CLIENT-1, fiche 117) : la base de la salle
    /// prendra la place du document.
    Rejoindre(glucose_core::salle::code::Code),
}

/// **La question du travail non enregistré** : « Enregistrer » d'abord, la réponse qui ne
/// perd rien, et que donne Entrée.
fn question_du_travail(label: &str, seul_ici: Option<String>) -> Question {
    let seul_ici = seul_ici.map_or_else(String::new, |s| format!("\n\n{s}"));
    Question {
        titre: "Modifications non enregistrées".into(),
        texte: format!("« {label} » contient des modifications non enregistrées.{seul_ici}"),
        choix: vec![
            ("Enregistrer".into(), Reponse::Oui),
            ("Ne pas enregistrer".into(), Reponse::Non),
            ("Annuler".into(), Reponse::Annuler),
        ],
        ..Default::default()
    }
}

/// **La question du disque qui refuse** (🐞 280) : le quitter perdrait ce qui n'est pas écrit — sauf si un autre disque le
/// garde. « Réessayer » d'abord : la seule réponse qui ne perde rien.
fn question_du_disque(label: &str, combien: usize, a_l_abri: bool, ailleurs: &str) -> Question {
    let quoi = match combien {
        0 | 1 => "un changement n'est pas écrit".to_string(),
        n => format!("{n} changements ne sont pas écrits"),
    };
    let sinon = match a_l_abri {
        true => "Si tu quittes quand même, Glucose les garde à l'abri, et te les rendra quand tu le rouvriras",
        false => "Si tu quittes quand même, ils seront perdus",
    };
    Question {
        titre: "Le disque refuse d'enregistrer".into(),
        texte: format!(
            "« {label} » : {quoi}, le disque est plein ou débranché. Libère de la place, puis réessaie ; ou annule, et \
             enregistre-le ailleurs ({ailleurs}). {sinon}."
        ),
        choix: vec![
            ("Réessayer".into(), Reponse::Oui),
            ("Quitter quand même".into(), Reponse::Non),
            ("Annuler".into(), Reponse::Annuler),
        ],
        ..Default::default()
    }
}

/// **La question du disque qui se tait** (🐞 492) : personne ne sait ce qu'il a écrit, et rien ne s'est mis à l'abri.
fn question_du_silence(label: &str) -> Question {
    Question {
        titre: "Le disque ne répond pas".into(),
        texte: format!(
            "« {label} » : Glucose attend le disque, et il ne dit plus rien. Vérifie qu'il est bien branché, puis réessaie. Si \
             tu quittes quand même, tes derniers changements seront peut-être perdus."
        ),
        choix: vec![
            ("Réessayer".into(), Reponse::Oui),
            ("Quitter quand même".into(), Reponse::Non),
            ("Annuler".into(), Reponse::Annuler),
        ],
        ..Default::default()
    }
}

/// **Un changement ne s'écrit pas, et le disque n'y est pour rien** (🐞 286) : dans un autre fichier, ce qu'on voit s'écrit d'un
/// bloc.
fn question_du_changement(label: &str, a_l_abri: bool) -> Question {
    let sinon = match a_l_abri {
        true => "Si tu quittes sans la garder, Glucose réessaiera quand tu le rouvriras",
        false => "Si tu quittes sans la garder, ce que tu as fait depuis sera perdu",
    };
    Question {
        titre: "Un changement ne s'enregistre pas".into(),
        texte: format!(
            "« {label} » : Glucose n'arrive pas à écrire un de tes derniers changements dans ce fichier. Enregistre une copie \
             sous un autre nom : elle aura tout ce que tu vois. {sinon}."
        ),
        choix: vec![
            ("Enregistrer sous…".into(), Reponse::Oui),
            ("Quitter sans garder".into(), Reponse::Non),
            ("Annuler".into(), Reponse::Annuler),
        ],
        ..Default::default()
    }
}

/// **Un autre programme a remplacé ou effacé le fichier** (🐞 281) : ce qu'on y écrit n'est plus sous ce nom, ni nulle part une
/// fois la fenêtre fermée. `reste` : un fichier, le leur, porte encore ce nom.
fn question_du_nom_pris(label: &str, reste: bool) -> Question {
    let (fait, perdu) = match reste {
        true => (
            "remplacé",
            "ce que tu y as écrit, et que l'autre version n'a pas, sera perdu",
        ),
        false => ("effacé", "le document entier sera perdu"),
    };
    Question {
        titre: "Ce fichier n'est plus le tien".into(),
        texte: format!(
            "Un autre programme a {fait} « {label} » pendant que tu y travaillais, une synchronisation peut-être. Ta version \
             n'est plus que dans cette fenêtre. Si tu quittes sans la garder, {perdu}."
        ),
        choix: vec![
            ("Enregistrer sous…".into(), Reponse::Oui),
            ("Quitter sans garder".into(), Reponse::Non),
            ("Annuler".into(), Reponse::Annuler),
        ],
        ..Default::default()
    }
}

/// **Le document est à la corbeille, ou déplacé là où on ne le suit pas** (🐞 512) : il y est entier, et la vider perdrait
/// tout. `dossier` : celui où il était est encore là, on peut l'y remettre.
fn question_du_parti(label: &str, dossier: bool) -> Question {
    let remettre = match dossier {
        true => "Remettre à sa place",
        false => "Enregistrer sous…",
    };
    Question {
        titre: "Ce document n'est plus à sa place".into(),
        texte: format!(
            "« {label} » a été déplacé, ou mis à la corbeille. Tout ce que tu as fait y est écrit. Mais si la corbeille se \
             vide, tout est perdu."
        ),
        choix: vec![
            (remettre.into(), Reponse::Oui),
            ("Quitter quand même".into(), Reponse::Non),
            ("Annuler".into(), Reponse::Annuler),
        ],
        ..Default::default()
    }
}

impl GlucoseApp {
    /// Un autre programme a-t-il pris le nom du document ouvert ? (🐞 281)
    pub(crate) fn son_nom_est_pris(&self) -> bool {
        (self.disque.ecriture.as_ref()).is_some_and(|e| e.son_nom_est_pris())
    }

    /// **Un changement ne s'écrit-il pas, quoi qu'on fasse ?** (🐞 286) Le scribe a d'abord fini ce qu'on lui a confié.
    pub(crate) fn un_changement_ne_s_ecrit_pas(&self) -> bool {
        let Some(e) = self.disque.ecriture.as_ref() else {
            return false;
        };
        let _ = e.synchroniser();
        e.un_changement_ne_s_ecrit_pas()
    }

    /// Enregistrer là où il est ne servirait à rien : il lui faut un autre fichier.
    pub(crate) fn il_lui_faut_un_autre_nom(&self) -> bool {
        self.son_nom_est_pris()
            || (self.disque.ecriture.as_ref()).is_some_and(|e| e.un_changement_ne_s_ecrit_pas())
            || self.son_dossier_est_parti()
    }

    /// Jeté avec son dossier : rien où le remettre (🐞 512). Un disque débranché, lui, refuse, et a sa question.
    fn son_dossier_est_parti(&self) -> bool {
        let ecriture = self.disque.ecriture.as_ref();
        let e = ecriture.filter(|e| e.en_attente() == 0);
        self.il_est_parti() && e.is_some_and(|e| e.chemin.parent().is_some_and(|d| !d.exists()))
    }

    /// Hors de sa place, mais entier là où il est : le disque a tout pris.
    fn entier_ailleurs(&self) -> bool {
        self.il_est_parti() && self.refus_du_disque().is_none()
    }

    /// **Ce qui se demande avant de quitter ce document** : ce que le disque refuse (🐞 280), puis ce que la corbeille
    /// emporterait (🐞 512). Le message ne l'a dit qu'une fois, des heures plus tôt peut-être.
    fn ce_qui_retient(&self) -> Option<Question> {
        self.refus_du_disque().or_else(|| {
            let dossier = !self.son_dossier_est_parti();
            (self.il_est_parti()).then(|| question_du_parti(&self.document_label(), dossier))
        })
    }

    /// **Le disque refuse-t-il ce document ?** (🐞 280) Un document nommé se dit enregistré dès que ses gestes sont confiés :
    /// ici, on attend sa réponse. Rend alors la question.
    pub(super) fn refus_du_disque(&self) -> Option<Question> {
        // Un travail sans nom a déjà sa question, qui l'enregistre ailleurs ; un canevas partagé où l'on n'a rien écrit n'en a
        // pas, et la croix ne le fermait plus.
        let ecriture = self.disque.ecriture.as_ref();
        let e = ecriture.filter(|e| !e.brouillon || !self.is_dirty())?;
        let reponse = e.repond_a_temps();
        let label = self.document_label();
        let Some(ecrit) = reponse else {
            return Some(question_du_silence(&label));
        };
        ecrit.err()?;
        if e.son_nom_est_pris() {
            return Some(question_du_nom_pris(&label, e.chemin.exists()));
        }
        if e.un_changement_ne_s_ecrit_pas() {
            return Some(question_du_changement(&label, e.a_l_abri()));
        }
        let ailleurs = self.dire_enregistrer_ailleurs();
        Some(question_du_disque(
            &label,
            e.en_attente(),
            e.a_l_abri(),
            &ailleurs,
        ))
    }

    /// **Enregistrer attendrait un disque muet** (🐞 492) : la question revient à la place, et le message dit pourquoi.
    fn le_disque_se_tait(&mut self) -> bool {
        let ecriture = self.disque.ecriture.as_ref();
        let muet = ecriture.is_some_and(|e| e.repond_a_temps().is_none());
        if muet {
            (self.ui).show_toast_a_lire(
                "Le disque ne répond pas : rien ne peut s'y écrire pour l'instant",
            );
        }
        muet
    }

    /// **La croix, ou la mise à jour prête** : le document se ferme, puis `apres`.
    ///
    /// INVARIANT SAVE-3 — la fermeture ne perd jamais de travail (R-48). Un document propre
    /// se ferme sans un mot ; un document modifié pose la question, et la réponse est
    /// traitée par [`GlucoseApp::close_with`], qui refuse de fermer sur un échec.
    pub fn fermer_puis(&mut self, apres: Apres) {
        // Ce que le dernier geste a changé s'écrit d'abord — la carte en édition comprise : un
        // document qui a un nom est alors enregistré, et se ferme sans question (HISTOIRE-1).
        self.terminer_les_gestes_en_cours();
        self.consigner();
        if self.is_dirty() {
            let seul_ici = self.ce_que_la_salle_n_a_pas();
            let question = question_du_travail(&self.document_label(), seul_ici);
            self.demander(question, Suite::Fermer(apres));
            return;
        }
        if let Some(question) = self.ce_qui_retient() {
            self.demander(question, Suite::Fermer(apres));
            return;
        }
        let ferme = self.fermer_le_document();
        self.apres_la_fermeture(ferme, apres);
    }

    /// La réponse à la question de la fermeture. « Enregistrer » sur un travail sans nom
    /// choisit d'abord où : la fermeture attend ce choix ([`Self::apres_l_enregistrement`]).
    pub(crate) fn repondre_a_la_fermeture(&mut self, reponse: Reponse, apres: Apres) {
        if reponse == Reponse::Oui && self.le_disque_se_tait() {
            return self.fermer_puis(apres);
        }
        let pris = self.il_lui_faut_un_autre_nom();
        if reponse == Reponse::Oui && (pris || self.project_path.is_none()) {
            // Rien à soi dedans, et le disque refusait : « Réessayer », pas lui donner un nom.
            match pris || self.is_dirty() {
                true => self.enregistrer_puis(Puis::Fermer(apres)),
                false => self.fermer_puis(apres),
            }
            return;
        }
        let ferme = self.close_with(CloseChoice::de(reponse));
        if let (false, Some(question)) = (ferme, self.refuse_encore(reponse)) {
            self.demander(question, Suite::Fermer(apres));
            return;
        }
        self.apres_la_fermeture(ferme, apres);
    }

    /// **« Réessayer », et le disque refuse encore** : la question revient, avec ses trois réponses. Un message seul laissait
    /// chercher comment quitter (🐞 298).
    fn refuse_encore(&self, reponse: Reponse) -> Option<Question> {
        (reponse == Reponse::Oui)
            .then(|| self.ce_qui_retient())
            .flatten()
    }

    /// **L'enregistrement fait, ce qui suit** — si le document est écrit. Sinon, rien ne part :
    /// l'échec s'est dit, et le travail reste où il est (SAVE-3) ; une mise à jour qui
    /// attendait est reportée.
    pub(crate) fn apres_l_enregistrement(&mut self, puis: Puis) {
        let ecrit = !self.is_dirty() && !self.il_est_parti();
        match puis {
            Puis::Rien => {}
            Puis::Fermer(apres) => {
                let ferme = ecrit && self.fermer_le_document();
                self.apres_la_fermeture(ferme, apres);
            }
            Puis::Laisser(ensuite) if ecrit && self.refus_du_disque().is_none() => {
                self.poursuivre(ensuite)
            }
            Puis::Laisser(_) => {}
        }
    }

    /// Le document fermé — ou non : rien ne part, et une mise à jour le dit.
    fn apres_la_fermeture(&mut self, ferme: bool, apres: Apres) {
        match (ferme, apres) {
            (true, Apres::Quitter) => self.ui.fermer_la_fenetre = true,
            (true, Apres::Installer(installeur)) => self.relancer_pour_installer(&installeur),
            (false, Apres::Installer(_)) => self.reporter_la_mise_a_jour(),
            (false, Apres::Quitter) => self.sonder(),
        }
    }

    /// Applique une réponse à la question des modifications non enregistrées : `true` si le
    /// document est fermé.
    ///
    /// Séparée de la question pour que la règle — et surtout le refus de fermer après un
    /// enregistrement raté — soit vérifiable sans elle.
    pub fn close_with(&mut self, choice: CloseChoice) -> bool {
        match choice {
            CloseChoice::Cancel => false,
            // Il se ferme comme un autre : sa vue confirme son dernier geste, et sa salle se retient.
            CloseChoice::Discard if self.entier_ailleurs() => self.fermer_le_document(),
            CloseChoice::Discard => {
                // Le document sans nom qu'on ne garde pas : son brouillon s'efface, et le
                // prochain lancement ne le rouvrira pas.
                self.abandonner_le_brouillon();
                true
            }
            CloseChoice::Save => {
                self.save_project();
                // `save_project` a déjà dit pourquoi si l'écriture a échoué (toast). La
                // seule question qui reste est celle du document lui-même : tant qu'il est
                // modifié, rien n'a été écrit, et fermer perdrait exactement ce que R-48
                // décrit. On relit donc l'état « modifié », jamais la réponse.
                !self.is_dirty() && !self.il_est_parti() && self.fermer_le_document()
            }
        }
    }

    /// **Du travail sans nom ne se quitte pas en silence** (BROUILLON-1) : avant d'ouvrir un
    /// autre document, celui qu'on quitte pose la question de la fermeture s'il a du travail
    /// sans nom ; `ensuite` part quand il est laissé. Sans elle, son brouillon restait sur le
    /// disque sans que rien ne le dise, et le lancement suivant ne rouvrait que le plus récent
    /// de ce qui attend : ce travail pouvait ne jamais reparaître.
    ///
    /// Un document nommé s'écrit geste après geste (HISTOIRE-1) : il n'est pas « modifié » ici,
    /// et se quitte sans un mot.
    pub(crate) fn laisser_puis(&mut self, ensuite: Ensuite) {
        // Un canevas entre dans un onglet neuf : le document ouvert ne se quitte pas.
        if let Ensuite::Ouvrir(chemin) = &ensuite {
            if super::canevas::est_un_canevas(chemin) {
                return self.importer_un_canevas(chemin);
            }
        }
        self.terminer_les_gestes_en_cours();
        self.consigner();
        if let Some(question) = self.ce_qui_retient() {
            self.demander(question, Suite::Laisser(ensuite));
            return;
        }
        let sans_nom = (self.disque.ecriture.as_ref()).is_some_and(|e| e.brouillon);
        let laisse = if !self.is_dirty() && !sans_nom {
            true
        } else if !self.is_dirty() || self.ui.documents_ranges {
            // Au téléphone, rien ne se demande : le travail sans nom se range dans les
            // documents, sous un nom libre (DOCUMENTS-1). **Partout pour un canevas partagé où
            // l'on n'a rien écrit** (fiche 530) : on ne demande rien à qui n'a rien fait, et sa
            // salle se retrouve parmi ses documents.
            self.ranger_dans_les_documents()
        } else {
            let seul_ici = self.ce_que_la_salle_n_a_pas();
            let question = question_du_travail(&self.document_label(), seul_ici);
            self.demander(question, Suite::Laisser(ensuite));
            return;
        };
        if laisse {
            self.poursuivre(ensuite);
        }
    }

    /// La réponse à la question du départ : le document laissé, `ensuite` part — après le
    /// choix de l'endroit, pour un travail sans nom qu'on enregistre.
    pub(crate) fn repondre_au_depart(&mut self, reponse: Reponse, ensuite: Ensuite) {
        if reponse == Reponse::Oui && self.le_disque_se_tait() {
            return self.laisser_puis(ensuite);
        }
        let pris = self.il_lui_faut_un_autre_nom();
        if reponse == Reponse::Oui && (pris || self.project_path.is_none()) {
            match pris || self.is_dirty() {
                true => self.enregistrer_puis(Puis::Laisser(ensuite)),
                false => self.laisser_puis(ensuite),
            }
            return;
        }
        if self.laisser_avec(CloseChoice::de(reponse)) {
            self.poursuivre(ensuite);
        } else if let Some(question) = self.refuse_encore(reponse) {
            self.demander(question, Suite::Laisser(ensuite));
        }
    }

    fn poursuivre(&mut self, ensuite: Ensuite) {
        match ensuite {
            Ensuite::Ouvrir(chemin) => self.open_from(chemin),
            Ensuite::Vierge => self.adopter_un_document_vierge(),
            Ensuite::Rejoindre(code) => self.commencer_a_rejoindre(code),
        }
        // Rien n'a pris sa place : il reste, et se garde comme avant la question.
        self.disque.sans_le_garder = false;
    }

    /// La réponse appliquée avant d'ouvrir l'autre document — séparée de la question pour se
    /// vérifier sans elle. **Rien n'est fermé ni lâché ici**, « Quitter quand même » compris : si
    /// l'ouverture échoue ensuite, le document reste celui qu'on regarde, et continue de s'écrire.
    /// C'est l'autre document, une fois lu, qui prend sa place ([`Self::quitter_le_document`]).
    pub(crate) fn laisser_avec(&mut self, choix: CloseChoice) -> bool {
        match choix {
            CloseChoice::Cancel => false,
            CloseChoice::Discard => {
                self.disque.sans_le_garder = !self.entier_ailleurs();
                true
            }
            CloseChoice::Save => {
                self.save_project();
                !self.is_dirty() && self.ce_qui_retient().is_none()
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
