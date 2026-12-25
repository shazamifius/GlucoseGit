//! **Les agents, vus de la boucle** : la porte ouverte au lancement, l'accord de
//! l'utilisateur (AGENTS-1), et les appels qui attendent leur tour.
//!
//! Un appel attend tant que :
//!
//! * l'utilisateur n'a pas répondu à la question pour cet agent — elle se pose dès qu'aucune
//!   autre ne l'est ; on ne chasse jamais la sienne ;
//! * il **écrit** et l'utilisateur est au milieu d'un geste : ce que l'agent écrirait entrerait
//!   dans son geste à lui (AGENT-1). Son relâchement réveille la boucle, et l'appel passe. Une
//!   **lecture**, elle, passe toujours : elle ne peut rien écrire dans ce geste (LECTURE-1).
//!
//! **Aucun appel n'attend derrière un autre**. La boucle n'a aucun ordre
//! à garder entre deux appels : chaque connexion attend la réponse avant d'envoyer sa demande
//! suivante (`porte::servir`, la discussion), et deux requêtes envoyées sans attendre ne se
//! promettent aucun ordre (JSON-RPC) — un agent lit donc toujours ce qu'il vient d'écrire (*Read
//! Your Writes*, Terry et al. 1994). Un ordre par nom d'agent ferait attendre l'une derrière
//! l'autre deux connexions sans lien qui portent le même nom (« le terminal ») — ou derrière une
//! demande que son client a déjà abandonnée.
//!
//! Le 22/11/2026, de 23 h 12 à 23 h 25, le Glucose installé n'a répondu à aucun agent : la file entière
//! attendait derrière sa tête — un geste resté ouvert, ou la question d'accord d'un autre agent.

use crate::agents::json::Json;
use crate::agents::outils;
use crate::agents::porte::{self, Porte};
use crate::agents::{protocole, Boite, Demande};
use crate::app::GlucoseApp;
use crate::plateforme::politique::{self, Sortie};
use crate::plateforme::Reveil;
use crate::ui::question::{Question, Reponse, Suite};
use std::collections::{HashMap, VecDeque};

/// Ce que la boucle sait des agents.
#[derive(Default)]
pub struct Agents {
    pub(crate) boite: Option<Boite>,
    /// Tenue pour que la prise Unix vive autant que Glucose ; sous Windows, le tuyau vit avec
    /// son fil.
    _porte: Option<Porte>,
    /// Le nom de cette porte quand un autre Glucose la tenait au lancement : la porte publique, si
    /// elle est ouverte, l'est chez lui.
    pub(crate) porte_d_un_autre: Option<String>,
    /// L'accord de l'utilisateur, par agent, jusqu'à la fermeture de Glucose.
    accords: HashMap<String, bool>,
    /// Le dernier appel servi à un programme de cette machine : son nom, et quand (secondes depuis
    /// 1970). Depuis l'ouverture de Glucose seulement, comme ces accords.
    servis: HashMap<String, u64>,
    /// **« Toujours, dans ce document »** : les documents où tout
    /// programme de la machine travaille sans question — lus au vrai lancement seulement ; une
    /// épreuve qui n'en pose pas ne lit ni n'écrit jamais le dossier de l'utilisateur.
    pub(crate) toujours: crate::agents::toujours::Toujours,
    attente: VecDeque<Demande>,
    /// **La discussion avec une IA gratuite** : la question en route, s'il y en a une…
    pub(crate) discussion: Option<crate::ia::discussion::EnRoute>,
    /// … ou la conversation au repos, qui garde son histoire et ce que la bascule a appris.
    pub(crate) conversation: Option<crate::ia::discussion::Conversation>,
    /// **Le fichier de la clé des IA gratuites** : celui du dossier de Glucose, posé au vrai
    /// lancement seulement. Une épreuve n'en a aucun : elle ne lit jamais la clé de l'utilisateur,
    /// ne parle jamais à Google, n'écrit jamais dans son dossier.
    pub(crate) cles: Option<std::path::PathBuf>,
    /// **La porte aux IA publiques**, quand elle est ouverte.
    pub(crate) publique: Option<crate::agents::publique::lien::Lien>,
    /// Les IA que la liste de la porte montre, et ce que chaque bouton retire.
    pub(crate) ia_montrees: crate::app::porte_publique::liste::Montrees,
    /// **Le canevas partagé**, s'il l'est : le fil vers sa salle, son code, les autres
    /// — Collaborer reçoit les humains comme les IA du nuage, par le même relais.
    pub(crate) partage: Option<crate::app::collaborer::CanevasPartage>,
    /// Les reprises de rideaux en route, et ce qui s'en est dit.
    pub(crate) reprises: Vec<crate::app::rideaux::reprendre::Attendue>,
    /// Ce que le disque retient des rideaux ouverts d'ici.
    pub(crate) rideaux_retenus: crate::app::collaborer::reprise::rideaux::MesRideaux,
    /// **Sa dernière sélection** : ce qu'une IA lit de son attention.
    pub(crate) regards: crate::app::collaborer::regard::Regards,
    /// **La portée de l'appel en cours** : ce que l'outil peut atteindre — toute la machine, ou
    /// le document ouvert pour une IA du nuage.
    pub(crate) portee: crate::agents::outils::Portee,
    /// Le dernier geste d'une IA du nuage : son témoin ne se répète pas à chaque geste.
    pub(crate) dernier_geste_public: Option<std::time::Instant>,
    /// L'onglet de son dernier geste : le témoin le redit quand elle en change (TEMOIN-2).
    pub(crate) dernier_onglet_public: Option<String>,
    /// **Le relais** de la porte publique : celui de Glucose, ou un autre — un relais local, dans
    /// les épreuves.
    pub(crate) relais: Option<String>,
    /// **« Plus tard »** (🐞 74) : les agents dont l'utilisateur a remis la
    /// réponse. Ils lisent « remis à plus tard » sans qu'aucune question s'ouvre, jusqu'à ce qu'il
    /// réponde depuis « Les agents » (Collaborer) ; Collaborer s'allume tant qu'un agent attend.
    /// Oublié à la fermeture, comme les accords : la connexion de l'agent meurt avec Glucose.
    en_attente: Vec<String>,
}

impl Agents {
    /// Tient-il la porte locale ? Lui seul rouvre alors la porte publique au lancement.
    pub(crate) fn tient_la_porte(&self) -> bool {
        self._porte.is_some()
    }

    #[cfg(all(test, unix, not(target_os = "android")))]
    pub(crate) fn avec_la_porte(porte: Porte) -> Self {
        Self {
            _porte: Some(porte),
            ..Self::default()
        }
    }

    /// **Retire l'accord de chacun** : leur prochaine demande reposera la question.
    pub(crate) fn oublier(&mut self) {
        self.accords.clear();
        self.en_attente.clear();
    }

    /// Les agents qui travaillent avec son accord, par ordre de nom.
    fn autorises(&self) -> Vec<&str> {
        let mut v: Vec<&str> = self
            .accords
            .iter()
            .filter(|(_, oui)| **oui)
            .map(|(c, _)| c.as_str())
            .collect();
        v.sort_unstable();
        v
    }

    /// Une boîte sans porte : ce qu'une épreuve y dépose arrive comme d'un agent.
    pub fn avec_la_boite(boite: Boite) -> Self {
        Self {
            boite: Some(boite),
            ..Self::default()
        }
    }

    /// **La première demande qui peut passer** : aucune n'attend derrière
    /// une autre ; pendant le geste de l'humain, seule une lecture passe (AGENT-1). `toujours` :
    /// le document a l'accord durable — tout programme de la machine y passe, quel que soit le
    /// nom qu'il se donne (AGENTS-TOUJOURS).
    fn prochaine(&self, geste_ouvert: bool, toujours: bool) -> Prochaine {
        for (i, d) in self.attente.iter().enumerate() {
            // Une IA du nuage a déjà son accord : la clé que Glucose lui a donnée après son clic.
            let accord = if !d.appel.portee.machine || toujours {
                Some(true)
            } else {
                self.accords.get(&d.appel.client).copied()
            };
            match accord {
                Some(false) => return Prochaine::Refuser(i),
                Some(true) if !geste_ouvert || outils::lit_seulement(&d.appel.nom) => {
                    return Prochaine::Servir(i)
                }
                Some(true) => {}
                None => return Prochaine::SansAccord(i),
            }
        }
        Prochaine::Rien
    }
}

/// Ce que la file permet maintenant.
enum Prochaine {
    /// Servir la demande à ce rang.
    Servir(usize),
    /// La refuser : l'utilisateur a refusé son agent.
    Refuser(usize),
    /// **L'utilisateur n'a pas encore répondu pour cet agent** (🐞 74) : la question se pose, et
    /// l'appel reçoit tout de suite sa réponse — il ne reste pas suspendu à une question qu'aucun
    /// regard ne voit peut-être (le pilote sans écran, le 10/12).
    SansAccord(usize),
    /// Rien ne peut passer.
    Rien,
}

/// Pourquoi l'IA d'un lecteur n'écrit pas.
const LECTURE_SEULE: &str =
    "ce canevas est partagé en lecture seule (le code de l'humain ne fait que regarder)";

/// Pourquoi l'IA d'un invité sans accord ne travaille pas.
const SANS_ACCORD: &str =
    "l'administrateur de ce canevas partagé n'a pas encore autorisé d'IA sur \
     cet appareil ; la demande lui est envoyée, réessaie après son accord";

/// **Ce que l'agent lit tant que l'utilisateur n'a pas répondu** (🐞 74) : tout de suite, en clair —
/// la spécification de MCP range une erreur que le modèle peut comprendre et réessayer dans le résultat
/// de l'outil (`isError`), non dans une erreur de protocole.
const ATTENTE_DE_L_ACCORD: &str =
    "l'utilisateur doit autoriser cet agent ; la question est à son écran — réessaie après sa réponse";

/// Ce que lit l'agent dont l'utilisateur a remis la réponse à plus tard.
const REMIS_A_PLUS_TARD: &str =
    "remis à plus tard par l'utilisateur ; il répondra depuis Glucose. Ne réessaie pas en boucle";

/// Une autre question tient l'écran : celle de cet agent viendra après (on ne chasse jamais la sienne).
const ATTENTE_D_UNE_AUTRE_QUESTION: &str =
    "l'utilisateur doit autoriser cet agent ; une autre question est ouverte à son écran, la tienne \
     viendra après — réessaie un peu plus tard";

/// Le titre de la question d'accord.
const TITRE: &str = "Un agent veut travailler ici";

/// « Toujours, dans ce document ».
const TOUJOURS: Reponse = Reponse::Choix(0);

/// La question d'accord ; `durable` : le document vit dans un fichier, et le choix « Toujours »
/// peut s'y retenir.
fn question(client: &str, durable: bool) -> Question {
    let mut choix = vec![("Autoriser".into(), Reponse::Oui)];
    let mut texte = format!(
        "Un programme qui se présente comme « {client} » demande à lire ce tableau et à y \
         travailler sous tes yeux : poser des textes, des pages web, des flèches. Il pourra \
         aussi lire tes autres documents Glucose, et voir où ils sont rangés. Chacun de ses gestes \
         s'annule par Ctrl+Z.\n\n« Autoriser » vaut pour lui jusqu'à la fermeture de \
         Glucose."
    );
    if durable {
        choix.push(("Toujours, dans ce document".into(), TOUJOURS));
        texte.push_str(
            " « Toujours, dans ce document » : tout programme de cette machine y travaillera, \
             même après un redémarrage, sans te le redemander — « Retirer l'accord des \
             agents… » le reprend.",
        );
    }
    choix.push(("Refuser".into(), Reponse::Non));
    choix.push(("Plus tard".into(), Reponse::Annuler));
    Question {
        titre: TITRE.into(),
        texte,
        choix,
        ..Default::default()
    }
}

impl GlucoseApp {
    /// **Ouvre la porte** (au vrai lancement seulement : une épreuve n'en ouvre aucune).
    pub(crate) fn ouvrir_la_porte_des_agents(&mut self, reveil: Reveil) {
        let boite = Boite::nouvelle(reveil);
        let nom = porte::nom_par_defaut();
        let porte = nom
            .as_deref()
            .and_then(|nom| match politique::coupe(Sortie::IaDuPoste) {
                // Coupée, elle garde son nom — un seul Glucose le tient — et n'écoute personne.
                true => Porte::ouvrir_pour(nom, drop),
                false => Porte::ouvrir(nom, boite.clone()),
            });
        // Le téléphone n'a pas de porte : le dire tel, et non comme un refus.
        match (&nom, &porte) {
            (None, _) => crate::dire!("[Glucose] porte des agents : aucune sur ce système"),
            (Some(_), None) => crate::dire!(
                "[Glucose] porte des agents : un autre Glucose la tient, ou le système la refuse"
            ),
            _ => {}
        }
        let tenue = porte.is_some();
        self.lancement.agents = Agents {
            boite: Some(boite),
            _porte: porte,
            porte_d_un_autre: nom.filter(|_| !tenue),
            cles: Some(crate::ia::cles::chemin()),
            toujours: crate::agents::toujours::Toujours::depuis(crate::agents::toujours::chemin()),
            ..Agents::default()
        };
        self.apres_la_porte(tenue);
    }

    /// **Ce qui se rouvre au lancement**, la porte locale tenue ou non.
    pub(crate) fn apres_la_porte(&mut self, tenue: bool) {
        // La porte publique ne se rouvre que chez le Glucose qui tient la porte locale : un
        // second, ouvert en même temps, prendrait l'adresse au premier.
        if tenue {
            self.rouvrir_la_porte_publique();
        }
        // Le document rouvert était partagé : il rejoint sa salle,
        // **sans porte aussi** : le téléphone n'en a pas, et n'y revenait donc jamais.
        // Une seconde fenêtre n'écrit pas le document : elle n'y revient pas.
        self.reprendre_le_canevas_partage();
    }

    /// **Ce que les agents demandent**, dans l'ordre où ils l'ont demandé, sans qu'aucun attende
    /// derrière un autre (LECTURE-1) — la discussion d'abord, qui en est un (DISCUSSION-1, fiche
    /// 129).
    pub(crate) fn suivre_les_agents(&mut self) {
        self.suivre_la_garde();
        self.suivre_la_discussion();
        self.suivre_l_arbre();
        let agents = &mut self.lancement.agents;
        if let Some(boite) = &agents.boite {
            agents.attente.extend(boite.relever());
        }
        loop {
            let agents = &self.lancement.agents;
            let toujours = agents.toujours.vaut(&self.store.identite);
            match agents.prochaine(self.store.in_live_edit(), toujours) {
                Prochaine::Servir(i) => self.servir(i),
                Prochaine::Refuser(i) => {
                    if let Some(d) = self.lancement.agents.attente.remove(i) {
                        let client = d.appel.client.clone();
                        refuser(d, &client, "l'utilisateur ne l'a pas autorisé");
                    }
                }
                Prochaine::SansAccord(i) => {
                    let Some(d) = self.lancement.agents.attente.remove(i) else {
                        continue;
                    };
                    let client = d.appel.client.clone();
                    let agents = &self.lancement.agents;
                    if agents.en_attente.contains(&client) {
                        refuser(d, &client, REMIS_A_PLUS_TARD);
                        continue;
                    }
                    // Elle se pose dès qu'aucune autre ne l'est ; on ne chasse jamais la sienne.
                    if self.ui.question.is_none() {
                        let durable = agents_durable(self);
                        self.demander(question(&client, durable), Suite::Agent(client.clone()));
                    }
                    let la_sienne = matches!(&self.ui.question, Some((_, Suite::Agent(_))));
                    refuser(
                        d,
                        &client,
                        if la_sienne {
                            ATTENTE_DE_L_ACCORD
                        } else {
                            ATTENTE_D_UNE_AUTRE_QUESTION
                        },
                    );
                }
                Prochaine::Rien => return,
            }
        }
    }

    /// **Sert la demande à ce rang** : le témoin d'une IA du nuage, puis l'outil.
    fn servir(&mut self, rang: usize) {
        let Some(d) = self.lancement.agents.attente.remove(rang) else {
            return;
        };
        // **Ici, et pas seulement à la porte** : la discussion n'y passe pas (🐞 319).
        if !outils::permis(&d.appel.nom, d.appel.portee) {
            let (client, ferme) = (d.appel.client.clone(), d.appel.portee.dit());
            return refuser(d, &client, ferme);
        }
        if self.les_ia_sont_refusees_ici() {
            let client = d.appel.client.clone();
            return refuser(d, &client, SANS_ACCORD);
        }
        // Un lecteur ne modifie rien : l'IA qu'il a branchée non plus —
        // et elle le sait, au lieu d'un succès dont rien ne resterait.
        if self.store.lecteur() && !outils::lit_seulement(&d.appel.nom) {
            let client = d.appel.client.clone();
            return refuser(d, &client, LECTURE_SEULE);
        }
        if d.appel.portee.machine {
            let client = d.appel.client.clone();
            self.lancement.agents.servis.insert(client, a_present());
        } else {
            // L'onglet que l'appel vise : le sien, ou celui qu'il regarde.
            let onglet = d.appel.arguments.get("tableau").and_then(Json::as_str);
            let onglet = onglet.map_or_else(
                || self.store.project.active_board_id.clone(),
                str::to_string,
            );
            self.temoigner(&d.appel.client, &onglet);
        }
        // Une photo se lit sur un fil, qui répond lui-même (MCP-VOIR) : après chaque refus, comme le reste.
        if d.appel.nom == "glucose_voir" {
            return self.voir_pour_un_agent(d);
        }
        let issue = self.executer_dans_sa_portee(&d.appel);
        repondre(d, issue);
    }

    /// **Exécute un appel** sous le nom de son agent (MAIN-1 : ce qu'il écrit porte son nom dans
    /// l'histoire) et dans sa portée.
    pub(crate) fn executer_dans_sa_portee(
        &mut self,
        appel: &protocole::Appel,
    ) -> Result<Json, String> {
        let main = glucose_core::store::journal::Main::Agent(appel.client.clone());
        let avant = std::mem::replace(&mut self.store.journal.main, main);
        let portee = std::mem::replace(&mut self.lancement.agents.portee, appel.portee);
        let issue = self.executer_pour_un_agent(&appel.nom, &appel.arguments);
        self.lancement.agents.portee = portee;
        self.store.journal.main = avant;
        // L'IA qui touche au rideau d'un autre l'apprend, au lieu d'un succès dont rien ne resterait.
        if let Some(qui) = self.store.rideau_refuse.take() {
            return Err(format!("rien n'a changé : {}", self.seul_y_ecrit(&qui)));
        }
        if let Some(retenue) = self.store.rideau_retenu.take() {
            return Err(self.pourquoi_retenu(retenue));
        }
        // Une note sur un geste ne change aucun nœud : le document n'a pas de nouvelle version, et
        // la Time Machine ouverte ne la verrait pas (« ÉCRITS · 0 » devant un écrit posé).
        if appel.nom == "glucose_noter" && self.dock_manager.is_open(crate::dock::TabId::Temps) {
            self.lire_l_histoire();
        }
        issue
    }

    /// **Sa réponse** : oui ou non vaut jusqu'à la fermeture ; « Toujours, dans ce document »
    /// vaut pour tout agent de la machine, ici, d'un lancement à l'autre ; « Plus tard » range l'agent :
    /// ses appels lisent un refus clair, sans question, jusqu'à sa réponse depuis « Les agents ».
    pub(crate) fn repondre_a_l_agent(&mut self, client: String, reponse: Reponse) {
        match reponse {
            Reponse::Oui => {
                self.lancement.agents.accords.insert(client, true);
            }
            TOUJOURS => {
                let identite = self.store.identite.clone();
                self.lancement.agents.toujours.retenir(&identite);
            }
            Reponse::Non => {
                self.lancement.agents.accords.insert(client, false);
            }
            _ => {
                let attente = &mut self.lancement.agents.en_attente;
                if !attente.contains(&client) {
                    attente.push(client.clone());
                }
                self.ui.agent_attend = self.lancement.agents.en_attente.len();
                self.refuser_le_premier(&client, REMIS_A_PLUS_TARD)
            }
        }
        self.suivre_les_agents();
    }

    /// **« Retirer l'accord des agents… »** : la question dit qui l'a, et le retire sur sa parole.
    pub(crate) fn demander_a_oublier_les_agents(&mut self) {
        let noms = self.qui_a_ton_accord();
        let attente = self.lancement.agents.en_attente.clone();
        let (mut texte, mut choix) = if noms.is_empty() {
            (
                "Aucun agent ne travaille dans Glucose avec ton accord.".to_string(),
                vec![("Fermer".into(), Reponse::Annuler)],
            )
        } else {
            (
                format!(
                    "Ont ton accord : {}.\n\nLe retirer ? Leur prochaine demande te sera reposée.",
                    noms.join(", ")
                ),
                vec![
                    ("Retirer l'accord".into(), Reponse::Oui),
                    ("Annuler".into(), Reponse::Annuler),
                ],
            )
        };
        if !attente.is_empty() {
            let dits: Vec<String> = attente.iter().map(|c| format!("« {c} »")).collect();
            texte.push_str(&format!("\n\nAttendent ta réponse : {}.", dits.join(", ")));
            for (i, c) in attente.iter().enumerate() {
                choix.insert(2 * i, (format!("Autoriser « {c} »"), Reponse::Choix(2 * i)));
                choix.insert(
                    2 * i + 1,
                    (format!("Refuser « {c} »"), Reponse::Choix(2 * i + 1)),
                );
            }
        }
        let question = Question {
            titre: "Les agents".into(),
            texte,
            choix,
            ..Default::default()
        };
        self.demander(question, Suite::OublierLesAgents);
    }

    /// **Les programmes de cette machine qui ont son accord** : l'accord durable de ce document
    /// d'abord, puis chaque agent accepté pour cette session — dits ici et dans Sécurité.
    pub(crate) fn qui_a_ton_accord(&self) -> Vec<String> {
        let agents = &self.lancement.agents;
        let mut noms: Vec<String> = agents
            .autorises()
            .iter()
            .map(|c| format!("« {c} » ({})", passage(agents.servis.get(*c).copied())))
            .collect();
        if agents.toujours.vaut(&self.store.identite) {
            let dit = toujours_dit(agents.toujours.rate.as_deref());
            let dernier = agents.servis.iter().max_by_key(|(_, quand)| **quand);
            noms.insert(
                0,
                match dernier {
                    Some((c, quand)) => {
                        format!("{dit} (le dernier : « {c} », {})", passage(Some(*quand)))
                    }
                    None => format!("{dit} ({})", passage(None)),
                },
            );
        }
        noms
    }

    /// **Retire l'accord** : celui de chaque agent pour cette session, et l'accord durable de ce
    /// document.
    pub(crate) fn oublier_les_agents(&mut self) {
        let identite = self.store.identite.clone();
        let agents = &mut self.lancement.agents;
        agents.oublier();
        agents.toujours.oublier(&identite);
        self.ui.agent_attend = 0;
    }

    /// **Une IA du nuage que l'utilisateur vient de retirer** : ce qu'elle avait déjà demandé, et
    /// qui attendait son tour ou la fin d'un geste, ne se fait plus.
    pub(crate) fn refuser_les_appels_du_nuage(&mut self, signature: &str) {
        let agents = &mut self.lancement.agents;
        if let Some(boite) = &agents.boite {
            agents.attente.extend(boite.relever());
        }
        let (siens, autres): (VecDeque<_>, VecDeque<_>) = std::mem::take(&mut agents.attente)
            .into_iter()
            .partition(|d| !d.appel.portee.machine && d.appel.client == signature);
        agents.attente = autres;
        for d in siens {
            refuser(d, signature, "l'utilisateur lui a retiré sa porte");
        }
    }

    /// Les agents remis à plus tard, dits en une phrase ; rien s'il n'en attend aucun.
    pub(crate) fn qui_attend_ta_reponse(&self) -> Option<String> {
        let v = &self.lancement.agents.en_attente;
        (!v.is_empty()).then(|| {
            v.iter()
                .map(|c| format!("« {c} »"))
                .collect::<Vec<_>>()
                .join(", ")
        })
    }

    /// **Sa réponse à « Les agents »** : retirer les accords, ou répondre à un agent remis à plus tard.
    pub(crate) fn repondre_aux_agents(&mut self, reponse: Reponse) {
        match reponse {
            Reponse::Oui => self.oublier_les_agents(),
            Reponse::Choix(n) => self.repondre_a_l_agent_en_attente(n),
            _ => {}
        }
    }

    /// **Sa réponse depuis « Les agents »** à un agent remis à plus tard : `choix` pair autorise le
    /// n-ième, impair le refuse. Rien ne se rouvre tout seul ; son prochain appel est servi ou refusé.
    pub(crate) fn repondre_a_l_agent_en_attente(&mut self, choix: usize) {
        let agents = &mut self.lancement.agents;
        if choix / 2 < agents.en_attente.len() {
            let client = agents.en_attente.remove(choix / 2);
            agents.accords.insert(client, choix.is_multiple_of(2));
        }
        self.ui.agent_attend = self.lancement.agents.en_attente.len();
        self.suivre_les_agents();
    }

    /// Refuse **la première demande de cet agent** — pas la première de la file : un autre agent
    /// peut attendre devant lui (LECTURE-1).
    fn refuser_le_premier(&mut self, client: &str, pourquoi: &str) {
        let attente = &mut self.lancement.agents.attente;
        let rang = attente.iter().position(|d| d.appel.client == client);
        if let Some(d) = rang.and_then(|r| attente.remove(r)) {
            refuser(d, client, pourquoi);
        }
    }
}

/// Le choix « Toujours » peut-il s'offrir pour le document ouvert ?
fn agents_durable(app: &GlucoseApp) -> bool {
    app.lancement
        .agents
        .toujours
        .peut_retenir(&app.store.identite)
}

/// Les secondes depuis 1970.
pub(crate) fn a_present() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Le dernier passage d'un programme, en mots.
fn passage(quand: Option<u64>) -> String {
    match quand.map(crate::plateforme::heure::date_locale) {
        None => "aucun passage depuis l'ouverture de Glucose".into(),
        Some(Some(jour)) => format!("dernier passage le {jour}"),
        Some(None) => "déjà venu".into(),
    }
}

/// L'accord durable, dit dans la question qui le retire — et s'il n'a pas pu se retenir.
fn toujours_dit(rate: Option<&str>) -> String {
    let dit = "tout programme de cette machine, toujours, dans ce document".to_string();
    match rate {
        Some(e) => {
            format!("{dit} (pour cette session seulement : Glucose n'a pas pu le retenir — {e})")
        }
        None => dit,
    }
}

fn refuser(d: Demande, client: &str, pourquoi: &str) {
    repondre(
        d,
        Err(format!(
            "« {client} » ne peut pas travailler dans Glucose : {pourquoi}"
        )),
    );
}

fn repondre(d: Demande, issue: Result<Json, String>) {
    // L'agent est peut-être parti : sa réponse n'a plus personne à qui aller.
    let _ = d.reponse.send(protocole::reponse_d_outil(&d.appel, issue));
}

#[cfg(test)]
mod bug_122_tests;
#[cfg(test)]
mod tests;
