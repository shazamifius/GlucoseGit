//! **Ce que seul le vrai lancement donne à l'application** : de quoi réveiller la boucle depuis
//! un autre fil, et la veille des mises à jour. `main.rs` les pose ; une application d'épreuve
//! n'en a aucun — elle ne cherche jamais de mise à jour et ne réveille personne.
//!
//! # La mise à jour, vue de l'application (fiche 48)
//!
//! Au lancement, un fil lit le fichier des versions ; s'il propose plus récent, Glucose le
//! demande par la question qu'il dessine (POPUP-1) — le « popup habituel » de Glucose Tauri.
//! Oui : un autre fil télécharge l'installeur et vérifie sa signature. Prêt : le document
//! s'écrit une dernière fois — la question de la fermeture s'il porte du travail sans nom —,
//! l'installeur démarre, et Glucose se ferme pour qu'il prenne sa place. Rien de cela n'attend
//! sur la boucle.
//!
//! **Après une session qui a mal fini**, la recherche se fait **avant tout** — avant la carte
//! graphique, avant le document ([`mettre_a_jour_avant_tout`]) : une version qui tombe au
//! démarrage doit pouvoir recevoir sa correction. C'est la façon la plus courante de perdre un
//! utilisateur pour toujours (fiche 44 § 4). Un lancement ordinaire, lui, n'attend personne.

use crate::app::GlucoseApp;
use crate::boite_noire::enregistrement::mise_a_jour::{Etape, MiseAJour};
use crate::mise_a_jour::cycle::{self, Nouvelle, Veille};
use crate::mise_a_jour::installation::{Ailleurs, Installation};
use crate::mise_a_jour::Proposition;
use crate::persist::close::Apres;
use crate::ui::ligne_de_mise_a_jour::Ligne;
use crate::ui::question::{Question, Reponse, Suite};
use std::path::Path;

/// **De quoi réveiller la boucle : un seul mandataire, partagé.** Sous Wayland, en abandonner un
/// réveille la boucle (le `Drop` du canal de `calloop` 0.13). Copié puis lâché à chaque tour, il
/// la faisait tourner sans fin dès qu'une échéance l'attendait : un curseur qui clignote occupait
/// un cœur entier.
pub type Mandataire = std::sync::Arc<winit::event_loop::EventLoopProxy<()>>;

/// Ce que `main` donne à l'application, et rien d'autre.
#[derive(Default)]
pub struct Lancement {
    /// Le tour de ce lancement, rendu dès que sa porte est ouverte (🐞 493).
    pub tour: Option<crate::persist::reprise::tour::Tour>,
    /// Le dernier relevé de la charge, et combien d'images étaient rendues alors (CHARGE-1).
    pub charge: Option<(crate::plateforme::charge::Compteurs, u64)>,
    /// Le scénario minuté demandé par `GLUCOSE_SCENARIO`, s'il y en a un (fiche 86).
    pub scenario: Option<super::scenario::Scenario>,
    /// **Rien à rouvrir** : à la naissance de la fenêtre, quand l'échelle de l'écran est connue,
    /// la vue montrera le nœud de bienvenue (ACCUEIL-2).
    pub accueil_a_montrer: bool,
    /// La vue qui montre l'accueil, et la version du document alors : tant qu'on n'a touché ni à l'une ni à l'autre, il se replace
    /// quand la fenêtre change ([`GlucoseApp::replacer_l_accueil`]).
    pub accueil_montre: Option<(glucose_core::types::Viewport, u64)>,
    /// De quoi réveiller la boucle depuis un autre fil : le veilleur du budget de la carte
    /// (ETAGES-2). `main` seul tient la boucle avant qu'elle tourne.
    pub reveil: Option<Mandataire>,
    /// Ce qui s'ouvrait quand Glucose s'est arrêté (🐞 590).
    pub tombes: crate::persist::reprise::tombe::Tombes,
    /// La carte graphique s'est perdue : le processeur dessine jusqu'à la fermeture.
    pub sans_carte: bool,
    /// La carte a refusé de la place, et une présentation neuve recommence : au second refus avant une vue entière, le processeur.
    pub place_refaite: bool,
    /// Le dossier de ses réglages (vide dans les épreuves, qui posent le leur).
    pub reglages: std::path::PathBuf,
    /// Ses textes sont-ils nus (fiche 670) ? Chaque thème composé le lit.
    pub texte_nu: bool,
    /// Éclairent-ils de loin (fiche 675) ? Lu de même.
    pub lumiere_de_loin: bool,
    /// Qui met ce Glucose à jour, quand ce n'est pas lui (🐞 257).
    pub mis_a_jour_ailleurs: Option<Ailleurs>,
    /// La veille des mises à jour.
    pub mise_a_jour: Option<Veille>,
    /// La copie de secours en `.md` (conformité NASA) : éteinte tant qu'il ne l'a pas allumée.
    pub copie_md: crate::app::copie_md::CopieMd,
    /// La version qu'il reste à proposer, dès qu'aucune autre question n'est posée (🐞 433).
    pub a_proposer: Option<Proposition>,
    /// Le dernier moment où le réseau a pu revenir (🐞 490).
    pub reseau: super::reseau::Reseau,
    /// **Glucose s'est déjà ouvert sur cette machine** : la première fois, aucune question avant la feuille (fiche 681).
    pub deja_ouvert: bool,
    /// Personne n'a encore choisi son interface sur cet appareil : la neuve se propose, une fois (🐞 589).
    pub interface_a_proposer: bool,
    /// La boîte noire qui voyage, et l'accord de cette machine (fiche 54).
    pub telemetrie: crate::telemetrie::Telemetrie,
    /// La porte des agents, et ce que l'utilisateur a accordé à chacun (fiche 75).
    pub agents: crate::app::agents::Agents,
    /// Le clavier du système, miroir de la saisie en cours (CLAVIER-1) — sous Android.
    pub clavier: crate::interactions::text_edit::miroir::Miroir,
    /// La fenêtre dont Windows annonce la fin de session (FIN-SESSION-1).
    pub session: Option<crate::plateforme::fin::Session>,
    /// Ce que les signaux de fin ont demandé — sous Linux (FIN-SESSION-1).
    pub signaux: Option<crate::plateforme::fin::Demande>,
}

impl GlucoseApp {
    /// **Ce que la veille a dit depuis la dernière fois**, traité ici — là où le document
    /// n'est lu par personne.
    pub(crate) fn suivre_la_mise_a_jour(&mut self) {
        let nouvelles = self
            .lancement
            .mise_a_jour
            .as_ref()
            .map(Veille::recolter)
            .unwrap_or_default();
        // La ligne changée se redessine : sans demande d'image, l'écran gardait l'ancienne (vu
        // au pilote : « vérification… » restait après l'échec).
        let avant = (!nouvelles.is_empty()).then(|| self.ui.mise_a_jour.clone());
        for nouvelle in nouvelles {
            self.chronique.noter_la_mise_a_jour(ligne(&nouvelle));
            match nouvelle {
                Nouvelle::Proposee(p, _) => self.proposer_si_neuve(p),
                Nouvelle::Prete(installeur) => {
                    self.revenir_a_la_proposition();
                    self.installer(&installeur);
                }
                Nouvelle::Echec(r) => {
                    self.revenir_a_la_proposition();
                    self.dire_la_mise_a_jour(format!("impossible : {}", r.texte));
                }
                Nouvelle::AJour(_) => self.ui.mise_a_jour = None,
                Nouvelle::Injoignable(d, r) => self.dire_l_echec_de_la_verification(d, r.cause),
            }
        }
        if avant.is_some_and(|a| a != self.ui.mise_a_jour) {
            self.sonder();
        }
        self.proposer_la_mise_a_jour();
        // Ce qu'Android dit de l'APK qu'on lui a confié (MAJ-ANDROID-1).
        for etat in crate::plateforme::installation::relever() {
            self.chronique.noter_la_mise_a_jour(ligne_d_android(&etat));
            self.dire_la_mise_a_jour(etat.dire());
        }
    }

    /// **Glucose revient au premier plan** : la veille vérifie de nouveau, au plus une fois par
    /// heure (🐞 189, `cycle::ENTRE_DEUX_RETOURS`) — sauf si une mise à jour est déjà proposée.
    pub(crate) fn reverifier_la_mise_a_jour(&mut self) {
        let proposee = matches!(self.ui.question, Some((_, Suite::MiseAJour(_))));
        if let (Some(veille), false) = (&self.lancement.mise_a_jour, proposee) {
            veille.revenir();
        }
    }

    /// **Il touche la ligne de la mise à jour** (🐞 189) : elle fait ce qu'elle dit — rouvrir la
    /// question d'une version à installer, ou réessayer une vérification qui a échoué.
    pub(crate) fn toucher_la_ligne_de_mise_a_jour(&mut self) {
        match self.ui.mise_a_jour.clone() {
            Some(Ligne::Proposee(p)) => {
                self.demander_sur_un_geste(self.la_mise_a_jour(&p), Suite::MiseAJour(p));
            }
            Some(Ligne::Injoignable(_)) => {
                if let Some(veille) = &self.lancement.mise_a_jour {
                    veille.reessayer();
                    self.ui.mise_a_jour = Some(Ligne::Verifie);
                }
            }
            Some(Ligne::EnCours(_) | Ligne::Verifie) | None => {}
        }
    }

    /// Une version proposée : la ligne la garde ; la question ne passe qu'une fois par version —
    /// un retour au premier plan qui la retrouve ne la repose pas.
    fn proposer_si_neuve(&mut self, p: Proposition) {
        let deja = self.ui.mise_a_jour.as_ref().and_then(Ligne::proposition);
        if deja.is_some_and(|d| d.version == p.version) {
            return;
        }
        self.ui.mise_a_jour = Some(Ligne::Proposee(p.clone()));
        self.lancement.a_proposer = Some(p);
    }

    /// Une vérification a échoué : la ligne dit pourquoi — sauf si une version est déjà connue,
    /// qui reste à installer, ou si le réseau manque à une vérification qu'il n'a pas demandée : elle se
    /// refera seule (🐞 490).
    fn dire_l_echec_de_la_verification(&mut self, d: cycle::Declencheur, cause: cycle::Cause) {
        if cause == cycle::Cause::Reseau && d != cycle::Declencheur::Toucher {
            return;
        }
        let connue = self.ui.mise_a_jour.as_ref().and_then(Ligne::proposition);
        if connue.is_none() {
            self.ui.mise_a_jour = Some(Ligne::Injoignable(cause));
        }
    }

    /// Le téléchargement a fini, bien ou mal : la ligne propose de nouveau la version, jusqu'à ce
    /// que l'installation remplace ce Glucose.
    fn revenir_a_la_proposition(&mut self) {
        if let Some(Ligne::EnCours(p)) = self.ui.mise_a_jour.take() {
            self.ui.mise_a_jour = Some(Ligne::Proposee(p));
        }
    }

    /// « Plus tard » : la boîte noire le garde (🐞 189).
    pub(crate) fn reporter_la_proposition(&mut self, p: &Proposition) {
        let maj = MiseAJour::etape(Etape::Reportee).de(&p.version);
        self.chronique.noter_la_mise_a_jour(maj);
    }

    /// **Une version plus récente existe : on la propose**, sans jamais chasser une autre question (🐞 433). « Plus tard » : la
    /// ligne la garde.
    fn proposer_la_mise_a_jour(&mut self) {
        if self.ui.question.is_some() {
            return;
        }
        if let Some(p) = self.lancement.a_proposer.take() {
            self.demander(self.la_mise_a_jour(&p), Suite::MiseAJour(p));
        }
    }

    fn la_mise_a_jour(&self, p: &Proposition) -> Question {
        let veille = self.lancement.mise_a_jour.as_ref();
        let seul = veille.is_none_or(|v| v.installation().se_remplace());
        let (texte, choix) = match seul {
            true => (
                question(p),
                vec![
                    ("Installer".into(), Reponse::Oui),
                    ("Plus tard".into(), Reponse::Annuler),
                ],
            ),
            false => (par_nix(p), vec![("Compris".into(), Reponse::Annuler)]),
        };
        Question {
            titre: TITRE.into(),
            texte,
            choix,
            ..Default::default()
        }
    }

    /// Oui : un autre fil la télécharge et vérifie sa signature.
    pub(crate) fn preparer_la_mise_a_jour(&mut self, p: Proposition) {
        let version = p.version.to_string();
        self.ui.mise_a_jour = Some(Ligne::EnCours(p.clone()));
        let maj = MiseAJour::etape(Etape::Acceptee).de(&version);
        self.chronique.noter_la_mise_a_jour(maj);
        if let Some(veille) = &self.lancement.mise_a_jour {
            veille.preparer(p);
        }
        self.dire_la_mise_a_jour(format!("téléchargement de Glucose {version}…"));
    }

    /// L'installeur est vérifié et posé : le document se ferme — la question du travail non
    /// enregistré, s'il en porte —, puis ce qui relance démarre. Sous Android, l'APK est déjà
    /// chez le système, qui remplacera Glucose : rien ne se ferme — le document s'écrit geste
    /// après geste, et ce qu'il tient part sur le disque tout de suite (MAJ-ANDROID-1).
    fn installer(&mut self, installeur: &Path) {
        let Some(veille) = &self.lancement.mise_a_jour else {
            return;
        };
        if veille.installation().relance(installeur).is_some() {
            self.fermer_puis(Apres::Installer(installeur.to_path_buf()));
            return;
        }
        self.terminer_les_gestes_en_cours();
        self.consigner();
        let ecrit = (self.disque.ecriture.as_ref()).is_none_or(|e| e.synchroniser().is_ok());
        // L'installateur est déjà chez Android : on ne peut plus que prévenir.
        if !ecrit || self.disque.sans_fichier.combien() > 0 {
            return self.ui.show_alerte(
                "Tout n'est pas enregistré : le disque refuse. Avant d'accepter la mise à jour, libère de la place, et \
                 attends que « pas enregistré » s'efface."
                    .to_string(),
            );
        }
        self.dire_la_mise_a_jour("Android l'installe à la place de ce Glucose".into());
    }

    /// Le document est fermé : la relance démarre — l'installeur, ou Glucose déjà remplacé —,
    /// et Glucose se ferme quand même si elle échoue : un document fermé ne s'écrirait plus,
    /// et le travail, lui, est sur le disque.
    pub(crate) fn relancer_pour_installer(&mut self, installeur: &Path) {
        // Sa porte d'abord : le Glucose qu'elle lance ne doit pas rendre la main à celui qui finit.
        self.disque.attention.tenir(None, || {});
        let relance = self
            .lancement
            .mise_a_jour
            .as_ref()
            .and_then(|v| v.installation().relance(installeur));
        if let Some((programme, arguments)) = relance {
            if let Err(e) = cycle::lancer(&programme, arguments) {
                crate::dire_erreur!("[Glucose] mise à jour : {e}");
            }
        }
        self.ui.fermer_la_fenetre = true;
    }

    /// Le document n'a pas été fermé — « Annuler », ou un enregistrement raté : l'installeur
    /// attend le prochain lancement.
    pub(crate) fn reporter_la_mise_a_jour(&mut self) {
        self.revenir_a_la_proposition();
        self.dire_la_mise_a_jour("reportée : la ligne du haut la garde".into());
    }

    /// **L'installeur a renoncé, et ce Glucose repart tel qu'il était** : il dit pourquoi, et garde
    /// dans son journal qui tenait son programme.
    pub(crate) fn dire_une_mise_a_jour_reportee(&mut self, installeurs: &std::path::Path) {
        let Some(qui) = cycle::reportee(installeurs) else {
            return;
        };
        crate::dire_erreur!("[Glucose] mise à jour reportée : {qui} tenait glucose.exe");
        self.ui.ajouter_au_toast(format!(
            "La mise à jour n'a pas pu se poser : {qui} tenait encore Glucose. Rien n'a changé ; elle \
             te sera proposée de nouveau."
        ));
    }

    /// **Sur un Mac, ouverte sans avoir été rangée**, elle ne pourra pas se remplacer : elle le dit en s'ouvrant.
    pub(crate) fn dire_de_la_ranger(&mut self) {
        if self.lancement.mis_a_jour_ailleurs == Some(Ailleurs::PasRangee) {
            self.ui.ajouter_au_toast(Ailleurs::PasRangee.quoi_faire());
        }
    }

    /// **La seule voix de la mise à jour** : un toast, pour tout ce qu'elle a à dire.
    fn dire_la_mise_a_jour(&mut self, message: String) {
        self.ui.show_toast(format!("Mise à jour : {message}"));
    }
}

/// **La ligne de la boîte noire** de ce que la veille a dit (🐞 189).
fn ligne(nouvelle: &Nouvelle) -> MiseAJour {
    match nouvelle {
        Nouvelle::AJour(d) => MiseAJour {
            declencheur: Some(*d),
            ..MiseAJour::etape(Etape::AJour)
        },
        Nouvelle::Proposee(p, d) => MiseAJour {
            declencheur: Some(*d),
            ..MiseAJour::etape(Etape::Proposee).de(&p.version)
        },
        Nouvelle::Injoignable(d, r) => MiseAJour {
            declencheur: Some(*d),
            cause: Some(r.cause),
            ..MiseAJour::etape(Etape::Echec)
        },
        Nouvelle::Prete(_) => MiseAJour::etape(Etape::Prete),
        Nouvelle::Echec(r) => MiseAJour {
            cause: Some(r.cause),
            ..MiseAJour::etape(Etape::Echec)
        },
    }
}

/// **La ligne de ce qu'Android dit** de l'APK confié.
fn ligne_d_android(etat: &crate::plateforme::installation::Etat) -> MiseAJour {
    use crate::plateforme::installation::Etat;
    match etat {
        Etat::Autoriser => MiseAJour::etape(Etape::Autoriser),
        Etat::Confirmer => MiseAJour::etape(Etape::Confirmer),
        Etat::Echec(_) => MiseAJour {
            cause: Some(crate::mise_a_jour::cycle::Cause::Android),
            ..MiseAJour::etape(Etape::Echec)
        },
    }
}

/// Ce qu'on demande : la version, ce qu'elle apporte, et ce qui va se passer.
fn question(p: &Proposition) -> String {
    annonce(p, ce_qui_va_se_passer(cfg!(target_os = "android")))
}

/// Android ferme l'application qu'il remplace, et ne la laisse pas se rouvrir elle-même (🐞 312).
fn ce_qui_va_se_passer(au_telephone: bool) -> &'static str {
    match au_telephone {
        true => {
            "L'installer maintenant ? Ton travail s'enregistre, puis Android ferme Glucose et l'installe. \
             Rouvre-le ensuite toi-même."
        }
        false => {
            "L'installer maintenant ? Ton travail s'enregistre, Glucose se ferme, s'installe, \
             puis se rouvre."
        }
    }
}

/// **Sous Nix, quoi taper** (fiche 530) : Glucose n'y installe rien.
fn par_nix(p: &Proposition) -> String {
    let suite = "C'est Nix qui met ce Glucose à jour. Ferme Glucose, puis relance-le ainsi :\n\n\
                 nix --extra-experimental-features 'nix-command flakes' run --refresh github:shazamifius/GlucoseGit\n\n\
                 Installé dans ta configuration NixOS, il suit « nix flake update ».";
    annonce(p, suite)
}

/// La version, ses notes, et ce qu'on peut en faire.
fn annonce(p: &Proposition, suite: &str) -> String {
    let notes = match p.notes.trim() {
        "" => String::new(),
        notes => format!("\n\n{notes}"),
    };
    format!("Glucose {} est disponible.{notes}\n\n{suite}", p.version)
}

/// Le titre de la question.
const TITRE: &str = "Mise à jour de Glucose";

impl GlucoseApp {
    /// **La recherche avant tout**, après une session qui a mal fini : avant la carte
    /// graphique et avant le document. Rend `true` si la relance a démarré : Glucose doit
    /// alors se fermer sans rien ouvrir. Tout échec laisse le lancement continuer : une mise à
    /// jour qui ne se fait pas n'empêche jamais d'ouvrir Glucose.
    ///
    /// # La seule boîte du système qui reste (POPUP-1, DIAL-5)
    ///
    /// La fenêtre n'existe pas encore, et c'est voulu : ce qui tombe au démarrage — la carte
    /// graphique, le document — ne doit pas empêcher de recevoir la correction. Glucose n'a
    /// donc rien où dessiner la question, et la pose par le système. Aucune fenêtre de Glucose
    /// n'existe à noircir ni à geler : le défaut de POPUP-1 ne peut pas s'y produire.
    pub fn mettre_a_jour_avant_tout(
        &mut self,
        installeurs: &Path,
        installation: &Installation,
    ) -> bool {
        if cycle::coupee() {
            return false;
        }
        let courante = crate::mise_a_jour::version::Version::courante();
        let Ok(Some(p)) = cycle::chercher(cycle::ADRESSE, &courante, installation) else {
            return false;
        };
        let question = format!(
            "La session précédente s'est arrêtée brutalement.\n\n{}",
            question(&p)
        );
        let Some(sans_fenetre) = self.sans_fenetre() else {
            return false;
        };
        if !crate::dialogue::oui_ou_non(sans_fenetre, TITRE, &question) {
            return false;
        }
        let relance = cycle::preparer(&p, cycle::CLE, installeurs, installation)
            .map_err(String::from)
            .and_then(|f| {
                installation
                    .poser(&f, &p.signature)
                    .map(|()| installation.relance(&f))
            })
            .and_then(|relance| relance.ok_or_else(|| "rien à relancer".to_string()))
            .and_then(|(programme, arguments)| cycle::lancer(&programme, arguments));
        if let Err(e) = &relance {
            crate::dire_erreur!("[Glucose] mise à jour avant tout : {e}");
        }
        relance.is_ok()
    }
}

#[cfg(test)]
#[path = "lancement/ligne_tests.rs"]
mod ligne_tests;
#[cfg(test)]
pub(crate) mod tests;
