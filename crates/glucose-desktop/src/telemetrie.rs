//! **La boîte noire qui voyage** : avec l'accord de chacun, les sessions closes
//! de la boîte noire partent au lancement suivant vers le serveur de l'utilisateur — un Worker
//! de Cloudflare dans son compte (`outils/telemetrie/`).
//!
//! # Les règles, et où chacune se tient
//!
//! 1. **Éteinte par défaut** : rien ne part sans un « oui » ([`accord`]), demandé une fois, en
//!    français simple ; « non » ne change rien au programme, et le choix se reprend au menu.
//! 2. **Voir ce qui part** : ce sont **exactement** les lignes des fichiers de la boîte noire,
//!    que le menu ouvre.
//! 3. **Aucun mot de l'utilisateur** : vrai par le type des lignes
//!    ([`crate::boite_noire::enregistrement`]), et le serveur refuse toute autre valeur.
//! 4. **À la fin de la session**, par un processus à part, et ce qui n'a pas pu partir **au
//!    retour du réseau ou au lancement suivant**, sur un fil à part : jamais pendant qu'on dessine.
//! 5. **Un identifiant tiré au hasard**, renouvelé quand on efface ce qui est parti — et
//!    l'effacement se refait à chaque lancement et à chaque retour du réseau, jusqu'à la réponse du serveur ([`effacement`]).
//! 6. **Aucune adresse IP gardée**, et une page publique qui dit tout : `TELEMETRIE.md`.

pub mod accord;
pub mod effacement;
pub mod envoi;

use crate::plateforme::politique::{self, Sortie};
use accord::Accord;
use std::path::PathBuf;
use std::time::Instant;

/// **L'adresse du serveur**, dans son compte Cloudflare (déployé le 08/10).
pub const ADRESSE: &str = "https://glucose-boite-noire.telemetrie.workers.dev";

/// **Le serveur du programme** — jamais celui d'une épreuve : aucune épreuve n'atteint le réseau
/// (celles qui envoient se donnent un serveur local, [`Telemetrie::habiter_avec`]).
/// `GLUCOSE_SERVEUR_JOURNAL` : un instrument, pour jouer l'envoi réel contre un serveur à soi.
pub fn serveur() -> Option<String> {
    if cfg!(test) {
        None
    } else {
        Some(std::env::var("GLUCOSE_SERVEUR_JOURNAL").unwrap_or_else(|_| ADRESSE.to_string()))
    }
}

/// L'administrateur du poste l'a-t-il coupé ? Rien ne se demande ni ne part ; une demande d'effacement attend qu'il
/// le rouvre.
fn coupe() -> bool {
    politique::coupe(Sortie::Journal)
}

/// `glucose --envoyer-le-journal <fichier>` : **la session qui vient de finir**, si l'accord tient
/// toujours. Rend le code de sortie du processus.
pub fn envoyer_la_session(dossier: PathBuf, nom: &str) -> i32 {
    let accord = Accord::charger(&dossier);
    if let Some(adresse) = serveur() {
        envoi::envoyer_une(&adresse, &dossier, &accord, nom);
    }
    0
}

/// Ce que la télémétrie sait de cette machine.
#[derive(Debug, Default)]
pub struct Telemetrie {
    /// Le dossier de l'application — `None` dans les épreuves, qui n'en ont pas : rien ne s'y
    /// lit, rien n'en part.
    dossier: Option<PathBuf>,
    accord: Option<Accord>,
    /// La session en cours, qui ne part qu'au lancement suivant.
    courante: Option<PathBuf>,
    /// Où tout part — sans serveur, rien ne se demande ni ne part.
    serveur: Option<String>,
    /// L'envoi que le réseau a fait remettre, et le dernier retour du réseau dont on a tenu compte (🐞 490).
    remis: envoi::Remis,
    retour: Option<Instant>,
    /// Ce que le « non » n'a pas pu effacer, et de quoi réveiller la boucle pour le dire (🐞 521).
    manque: effacement::Manque,
    pub reveil: Option<crate::app::lancement::Mandataire>,
}

impl Telemetrie {
    /// **Au lancement** : le dossier de l'application et la session qui commence. L'accord se
    /// relit ; un accord donné fait partir les sessions closes, sur un fil à part.
    pub fn habiter(dossier: PathBuf, courante: Option<PathBuf>) -> Self {
        Self::habiter_avec(dossier, courante, serveur())
    }

    /// [`Self::habiter`], vers ce serveur.
    pub fn habiter_avec(
        dossier: PathBuf,
        courante: Option<PathBuf>,
        serveur: Option<String>,
    ) -> Self {
        let accord = Accord::charger(&dossier);
        let t = Self {
            dossier: Some(dossier),
            accord: Some(accord),
            courante,
            serveur,
            ..Self::default()
        };
        t.effacer_si_attend(false);
        t.envoyer_si_accorde();
        t
    }

    /// Faut-il poser la question ? Une fois, s'il y a un serveur et que personne n'a répondu.
    pub fn a_demander(&self) -> bool {
        self.serveur.is_some()
            && !coupe()
            && self.accord.as_ref().is_some_and(|a| a.envoyer.is_none())
    }

    /// L'accord en cours : `Some(true)` si les sessions partent.
    pub fn accorde(&self) -> Option<bool> {
        self.accord.as_ref().and_then(|a| a.envoyer)
    }

    /// **La réponse de l'utilisateur**, retenue sur la machine. « Oui » vaut pour la session en cours et les suivantes, jamais
    /// pour celles d'avant (🐞 513) ; redit, il ne change rien. « Non » après un « oui » efface ce qui est parti, et tire un nouvel
    /// identifiant — ce qui partira un jour ne se reliera plus à ce qui a été effacé, et ce qui
    /// est déjà parti ne repartira pas ([`envoi::ENVOYEES`] reste). L'identifiant d'avant se
    /// retient d'abord, jusqu'à ce que le serveur ait répondu (🐞 155).
    ///
    /// Une réponse qui ne s'écrit pas ne change rien, et se dit (🐞 521) ; après un « non », la session en cours ne part pas.
    pub fn repondre(&mut self, oui: bool) -> std::io::Result<()> {
        if let Err(e) = self.ecrire_la_reponse(oui) {
            self.courante.take_if(|_| !oui);
            return Err(e);
        }
        self.effacer_si_attend(!oui);
        self.envoyer_si_accorde();
        Ok(())
    }

    fn ecrire_la_reponse(&mut self, oui: bool) -> std::io::Result<()> {
        let (Some(dossier), Some(accord)) = (&self.dossier, &mut self.accord) else {
            return Ok(());
        };
        let mut neuf = accord.clone();
        if !oui && accord.envoyer == Some(true) {
            effacement::retenir(dossier, &accord.installation)?;
            neuf.installation = accord::nouvel_identifiant();
        }
        if oui && accord.envoyer != Some(true) {
            let ici = self.courante.as_deref();
            neuf.depuis = ici
                .and_then(crate::boite_noire::fichiers::debut_du_fichier)
                .unwrap_or_else(|| u64::try_from(crate::persist::now_millis()).unwrap_or(0));
        }
        neuf.envoyer = Some(oui);
        neuf.retenir(dossier)?;
        *accord = neuf;
        Ok(())
    }

    /// Demande au serveur, sur un fil à part, d'effacer ce qui attend de l'être. `le_dire` : la main vient de le demander,
    /// un échec se dit à l'écran.
    fn effacer_si_attend(&self, le_dire: bool) {
        if let (Some(adresse), Some(dossier), false) = (&self.serveur, &self.dossier, coupe()) {
            let (manque, reveil) = (self.manque.clone(), self.reveil.clone());
            effacement::effacer_en_fond(adresse.clone(), dossier.clone(), move || {
                if le_dire {
                    manque.noter();
                    let _ = reveil.map(|r| r.send_event(()));
                }
            });
        }
    }

    /// Reste-t-il sur le serveur quelque chose qu'un « non » lui a demandé d'effacer ?
    pub fn reste_a_effacer(&self) -> bool {
        (self.dossier.as_ref()).is_some_and(|d| !effacement::en_attente(d).is_empty())
    }

    /// **La session qui vient de finir, si elle doit partir** (JOURNAL-1) : le nom de son fichier,
    /// une fois. Finir deux fois ne l'envoie pas deux fois.
    pub fn a_envoyer_en_partant(&mut self) -> Option<String> {
        let accorde = self
            .accord
            .as_ref()
            .is_some_and(|a| a.envoyer == Some(true));
        if !accorde || self.serveur.is_none() || coupe() {
            return None;
        }
        let courante = self.courante.take()?;
        Some(courante.file_name()?.to_string_lossy().into_owned())
    }

    /// Le dossier de la boîte noire, que « voir ce qui part » ouvre.
    pub fn dossier_de_la_boite_noire(&self) -> Option<PathBuf> {
        self.dossier
            .as_ref()
            .map(|d| d.join(crate::boite_noire::DOSSIER))
    }

    fn envoyer_si_accorde(&self) {
        let (Some(adresse), Some(dossier), Some(accord)) =
            (&self.serveur, &self.dossier, &self.accord)
        else {
            return;
        };
        if accord.envoyer == Some(true) && !coupe() {
            envoi::envoyer_en_fond(
                adresse.clone(),
                dossier.clone(),
                accord.clone(),
                self.courante.clone(),
                self.remis.clone(),
            );
        }
    }

    /// **Le réseau a pu revenir à cet instant** (🐞 490) : ce qui attendait de partir part, ce qui attendait d'être effacé
    /// se redemande. Le journal d'un appareil rallumé sans réseau attendait sinon le lancement suivant.
    pub fn refaire(&mut self, retour: Instant) {
        if self.retour.replace(retour) != Some(retour) {
            self.effacer_si_attend(false);
        }
        if self.remis.reprendre(retour) {
            self.envoyer_si_accorde();
        }
    }
}

/// Le texte de la question, autour du geste qui y revient.
macro_rules! la_question {
    ($geste:expr) => {
        concat!(
            "Aider à améliorer Glucose ?\n\n",
            "À la fin de chaque session, Glucose peut envoyer son journal technique : des ",
            "mesures, surtout de sa vitesse et de ton appareil. Jamais le contenu de tes ",
            "documents, ni un nom, ni un fichier, ni ton adresse.\n\n",
            "La liste complète : TELEMETRIE.md, sur la page GitHub de Glucose.\n\n",
            "Tu peux changer d'avis à tout moment (",
            $geste,
            ", puis Journal technique) : ce qui est parti s'efface."
        )
    };
}

/// Le geste qui ouvre le menu du canevas, là où l'on est : la main n'a pas de clic droit.
#[cfg(target_os = "android")]
macro_rules! revenir {
    () => {
        "deux touchers sur le vide"
    };
}
#[cfg(not(target_os = "android"))]
macro_rules! revenir {
    () => {
        "clic droit sur le canevas"
    };
}

/// **La question**, telle qu'elle s'affiche : ce qui part, pourquoi, et ce qui n'en part jamais.
///
/// Un paragraphe par ligne : le dialogue du système et la question dessinée (QUESTION-1) coupent
/// eux-mêmes à leur largeur. Le geste qui y revient est celui de la main qu'on a : le clic
/// droit, ou deux touchers sur le vide.
pub const QUESTION: &str = la_question!(revenir!());

/// **La question, quand on y revient par le menu** et que le journal part déjà.
pub const ARRETER: &str = concat!(
    "Glucose envoie le journal technique de chaque session.\n\n",
    "Continuer à l'envoyer ? « Non » l'arrête, et efface ce qui est déjà parti."
);

/// **Ce que la question ajoute** tant qu'un effacement n'est pas fait (🐞 521).
pub const PAS_ENCORE_EFFACE: &str = concat!(
    "Ce qui était parti n'est pas encore effacé : le serveur ne l'a pas confirmé. ",
    "Glucose le redemande à chaque lancement et au retour du réseau."
);

/// La question du journal technique : « Oui » d'abord, la réponse qu'on lit en premier.
fn question(texte: &str) -> crate::ui::question::Question {
    use crate::ui::question::{Question, Reponse};
    Question {
        titre: "Journal technique".into(),
        texte: texte.into(),
        choix: vec![("Oui".into(), Reponse::Oui), ("Non".into(), Reponse::Non)],
        ..Default::default()
    }
}

impl crate::app::GlucoseApp {
    /// **La question, une seule fois** : à l'ouverture de la fenêtre, s'il y a un serveur et que
    /// personne n'a encore répondu. **Jamais à la première** (fiche 681) : on ne sait pas encore de quoi on parle.
    pub(crate) fn demander_la_telemetrie(&mut self) {
        if !self.lancement.deja_ouvert {
            return;
        }
        // Une autre question est déjà là : celle-ci se posera à la prochaine ouverture.
        if !self.lancement.telemetrie.a_demander() || self.ui.question.is_some() {
            return;
        }
        self.demander(question(QUESTION), crate::ui::question::Suite::Telemetrie);
    }

    /// **Y revenir par le menu** : la question entière si rien ne part, « continuer ? » sinon.
    pub(crate) fn revoir_la_telemetrie(&mut self) {
        if self.coupe_par_l_organisation(Sortie::Journal) {
            return;
        }
        let texte = if self.lancement.telemetrie.accorde() == Some(true) {
            ARRETER
        } else {
            QUESTION
        };
        let texte = match self.lancement.telemetrie.reste_a_effacer() {
            true => format!("{texte}\n\n{PAS_ENCORE_EFFACE}"),
            false => texte.to_string(),
        };
        self.demander_sur_un_geste(question(&texte), crate::ui::question::Suite::Telemetrie);
    }

    /// **Voir ce qui part** : le dossier de la boîte noire, dans l'explorateur du système.
    pub(crate) fn voir_ce_qui_part(&mut self) {
        if let Some(dossier) = self.lancement.telemetrie.dossier_de_la_boite_noire() {
            crate::interactions::links::ouvrir_un_dossier(&dossier);
        }
    }

    /// **La session qui vient de finir part tout de suite** (JOURNAL-1) : une session unique sur
    /// un PC prêté n'avait pas de « lancement suivant », et n'arrivait jamais. Un processus à part :
    /// la fenêtre n'attend pas le réseau, et sa mort n'est qu'un report au lancement suivant.
    /// Android n'a pas d'exécutable à relancer, et y revient toujours : il attend le lancement.
    pub(crate) fn envoyer_le_journal_en_partant(&mut self) {
        let Some(nom) = self.lancement.telemetrie.a_envoyer_en_partant() else {
            return;
        };
        if cfg!(target_os = "android") {
            return;
        }
        if let Ok(moi) = std::env::current_exe() {
            let lance = std::process::Command::new(moi)
                .args(["--envoyer-le-journal", &nom])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
            if let Err(e) = lance {
                crate::dire!("[Glucose] journal technique : envoi remis ({e})");
            }
        }
    }

    /// À chaque tour de la boucle : un « non » que le serveur n'a pas pu suivre se dit, une fois.
    pub(crate) fn dire_l_effacement_manque(&mut self) {
        if self.lancement.telemetrie.manque.prendre() {
            (self.ui).show_toast_a_lire(format!("Journal technique : {PAS_ENCORE_EFFACE}"));
        }
    }

    pub(crate) fn repondre_a_la_telemetrie(&mut self, oui: bool) {
        self.lancement.telemetrie.reveil = self.lancement.reveil.clone();
        if let Err(e) = self.lancement.telemetrie.repondre(oui) {
            crate::dire_erreur!(
                "[Glucose] journal technique : la reponse n'a pas pu s'ecrire ({e})"
            );
            self.ui.show_toast_a_lire(
                "Ta réponse n'a pas pu s'écrire sur le disque : le journal technique reste réglé comme avant. Réessaie.",
            );
        }
    }
}

#[cfg(test)]
#[path = "telemetrie/efface_521_tests.rs"]
mod efface_521_tests;
#[cfg(test)]
#[path = "telemetrie/suite_513_tests.rs"]
mod suite_513_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
#[path = "telemetrie/vivante_487_tests.rs"]
mod vivante_487_tests;
