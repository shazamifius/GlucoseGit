//! **Où une IA travaille** (fiche 560) : la question d'accord. Une membrane, ce qu'elle lit d'autre, jusqu'à
//! quand ; et la même pour un accès d'avant, qui lisait tout le document.
//!
//! # ACCES-4 — un accès d'avant attend sa réponse
//!
//! Il lisait tout, sans dire quel document. Il ne change pas dans le dos de l'utilisateur, et ne continue pas en silence : son premier
//! appel est refusé, la question se pose, et sa clé vaut ce que l'utilisateur répond.
//!
//! # ACCES-5 — rien ne s'autorise par accident
//!
//! « Autoriser » est éteint tant qu'aucune membrane n'est choisie. L'évidence d'Entrée ne s'y pose jamais
//! d'elle-même : chaque retour à la question la remet sur « Où elle écrit ». Ce que la question montre est ce
//! qui se donne : un document ou une membrane changés entre-temps, et rien n'est donné.

use super::choisir::Liste;
use super::tout::{question_d_avant, question_ici_aussi, question_tout_le_document, Ici};
use crate::agents::publique::accords::{Accord, Chez, Droits, Duree};
use crate::agents::publique::oauth::{Autorisation, Client, Issue};
use crate::app::GlucoseApp;
use crate::ui::question::{Precision, Question, Reponse, Suite};
use glucose_core::store::journal::signer_d_internet;
use glucose_core::types::{Annotation, Id};
use std::sync::PoisonError;

/// Les rangées de la question. Les autres rangs sont aux membranes ([`super::choisir`]).
pub(super) const OU: Reponse = Reponse::Choix(0);
pub(super) const LUES: Reponse = Reponse::Choix(1);
pub(super) const DUREE: Reponse = Reponse::Choix(2);
pub(super) const TOUT: Reponse = Reponse::Choix(3);
pub(super) const RETIRER: Reponse = Reponse::Choix(4);
pub(super) const DROITS: Reponse = Reponse::Choix(8);
pub(super) const PARTOUT: Reponse = Reponse::Choix(9);

/// Pour qui l'on choisit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pour {
    /// Une IA qui demande la porte : sa demande au guichet, et le code de sa page ; celle de cet appareil, ou du canevas.
    Demande {
        demande: String,
        code: String,
        canevas: bool,
    },
    /// Une IA qui l'a depuis avant, sur tout le document : ce que son accès permet.
    Avant { permis: String },
    /// Une IA qui a d'autres documents, et frappe dans celui-ci : ce que son accès permet déjà.
    Ailleurs { permis: String },
}

/// La membrane où elle écrira.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ou {
    /// Elle naît avec l'accord, jamais avant : refuser ne laisse rien derrière soi.
    Neuve,
    Celle {
        tableau: Id,
        membrane: Id,
    },
}

/// Ce que l'écran montre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Etape {
    /// Où, quoi, jusqu'à quand.
    Accord,
    /// Tout le document, comme avant les membranes.
    Tout,
    /// Un accès d'avant : une membrane, tout garder, ou le lui reprendre.
    Avant,
    /// Une IA qui a d'autres documents : celui-ci aussi, ou pas.
    IciAussi,
    /// Une IA dont la membrane est aussi dans ce document : la lui rendre ici (ACCES-7).
    SaMembrane,
    /// La liste où l'on cherche une membrane.
    Membranes(Liste),
}

/// **Ce qu'on a déjà choisi pour cette IA.** Rien n'est donné avant « Autoriser ».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnCours {
    pub pour: Pour,
    pub client: Client,
    pub ici: Ici,
    pub ou: Option<Ou>,
    pub lues: Vec<Id>,
    pub duree: Duree,
    /// Sur tout le document : écrire, et pas seulement lire. Dans sa membrane, elle fait les deux.
    pub ecrire: bool,
    /// Tous ses documents, et ceux d'après ; éteint à chaque question neuve.
    pub tous: bool,
    pub etape: Etape,
}

impl EnCours {
    /// Une IA qui demande la porte.
    pub(super) fn demande(a: &Autorisation, ici: Ici, canevas: bool) -> Self {
        Self {
            pour: Pour::Demande {
                demande: a.demande.clone(),
                code: a.code_affiche.clone(),
                canevas,
            },
            client: a.client.clone(),
            ici,
            ou: None,
            lues: Vec::new(),
            duree: Duree::CetteFois,
            ecrire: false,
            tous: false,
            etape: Etape::Accord,
        }
    }

    /// Une IA qui a tout le document depuis avant.
    fn avant(a: &Accord, ici: Ici, maintenant: u64) -> Self {
        Self {
            pour: Pour::Avant {
                permis: a.permis(maintenant),
            },
            client: Client {
                id: a.client_id.clone(),
                nom: a.nom.clone(),
                hote: a.hote.clone(),
                retour: String::new(),
            },
            ici,
            ou: None,
            lues: Vec::new(),
            duree: a.duree,
            ecrire: a.portee().ecrire,
            tous: false,
            etape: Etape::Avant,
        }
    }

    /// Une IA qui a d'autres documents.
    pub(super) fn ici_aussi(a: &Accord, ici: Ici, maintenant: u64) -> Self {
        Self {
            pour: Pour::Ailleurs {
                permis: a.permis(maintenant),
            },
            etape: Etape::IciAussi,
            ..Self::avant(a, ici, maintenant)
        }
    }

    pub(super) fn n_attend_plus(&self) -> String {
        let qui = self.signature();
        format!("{qui} n'attend plus de réponse : redemande depuis ton IA.")
    }

    /// Cette réponse donne-t-elle un accès (LIRE-1) ?
    pub(crate) fn donne(&self, reponse: Reponse) -> bool {
        match self.etape {
            Etape::Accord | Etape::Tout | Etape::IciAussi | Etape::SaMembrane => {
                reponse == Reponse::Oui
            }
            Etape::Avant => reponse == TOUT,
            Etape::Membranes(_) => false,
        }
    }

    /// Elle demande la porte de ce canevas, pas celle de cet appareil.
    pub(super) fn du_canevas(&self) -> bool {
        matches!(self.pour, Pour::Demande { canevas: true, .. })
    }

    /// Le nom dont elle signera.
    pub(super) fn signature(&self) -> String {
        signer_d_internet(&self.client.nom, &self.client.hote)
    }

    fn a(self, etape: Etape) -> Self {
        Self { etape, ..self }
    }
}

/// **Qui demande, et ce que Glucose en a vérifié** : l'adresse d'abord, le nom qu'elle se donne ensuite.
pub(super) fn presenter(client: &Client) -> String {
    let Client { nom, hote, .. } = client;
    let ici = "un programme de l'ordinateur où tu l'as demandé";
    match (client.verifiee(), client.sur_place()) {
        (true, false) => {
            format!("{hote} : Glucose a vérifié cette adresse. L'IA s'y nomme « {nom} ».")
        }
        (true, true) => format!(
            "L'accès ira à {ici}. Il se présente avec l'identité de {hote}, sous le nom « {nom} »."
        ),
        (false, sur_place) => format!(
            "L'accès ira à {}. L'IA dit s'appeler « {nom} » ; Glucose n'a pas pu vérifier ce nom.",
            if sur_place { ici } else { hote }
        ),
    }
}

/// Le code de sa page, en tête du titre : au milieu du texte, il ne se voyait pas (« 272 ? », le 19/11).
pub(super) fn titre(e: &EnCours) -> String {
    match &e.pour {
        Pour::Demande { code, .. } => {
            let code: Vec<String> = code.chars().map(String::from).collect();
            format!("Code {} · une IA demande ta porte", code.join(" "))
        }
        Pour::Avant { .. } | Pour::Ailleurs { .. } => format!("Où travaille {}", e.client.hote),
    }
}

pub(super) const LE_CODE: &str = "La page de ton IA montre-t-elle le même code ? Sinon, refuse.";

/// Des réponses, et ce que certaines disent de plus.
pub(super) type Rangees = (Vec<(String, Reponse)>, Vec<(Reponse, Precision)>);

/// **Ce qu'on règle, puis ce qu'on décide** : chaque réglage dit à droite où il en est.
pub(super) fn reglages(
    regles: Vec<(&str, Reponse, String)>,
    suite: Vec<(String, Reponse)>,
) -> Rangees {
    let precision = |texte: String| Precision {
        texte,
        ..Default::default()
    };
    let mut choix: Vec<(String, Reponse)> = (regles.iter())
        .map(|(dit, reponse, _)| (dit.to_string(), *reponse))
        .collect();
    choix.extend(suite);
    let precisions = (regles.into_iter())
        .map(|(_, reponse, dit)| (reponse, precision(dit)))
        .collect();
    (choix, precisions)
}

pub(super) fn en_mots(duree: Duree) -> &'static str {
    match duree {
        Duree::CetteFois => "pour cette fois",
        Duree::JusquAuRetrait => "jusqu'à ce que je la retire",
    }
}

impl GlucoseApp {
    /// **La question d'accord** : qui, d'où, le code de sa page ; où elle écrit, ce qu'elle lit, jusqu'à quand.
    fn question_d_accord(&self, e: &EnCours) -> Question {
        let demande = matches!(e.pour, Pour::Demande { .. });
        let mut texte = vec![presenter(&e.client)];
        if demande {
            texte.push(LE_CODE.into());
        }
        texte.push(format!(
            "Elle n'aura qu'une membrane, et ne saura rien du reste. Ce qu'elle lit part chez {}, et ne se \
             reprend pas. Chacun de ses gestes est signé et s'annule par {}.",
            e.client.hote,
            self.dire_annuler()
        ));
        texte.extend(self.ce_que_vaut_un_acces_du_canevas(e));
        texte.extend(self.ce_qui_passe_d_une_ia_a_l_autre(e));
        // Un accès du canevas n'ouvre que des membranes, et dure jusqu'à ce qu'un administrateur le reprenne.
        let d_ici = demande && !e.du_canevas();
        let ou = match &e.ou {
            None => "à choisir…".to_string(),
            Some(Ou::Neuve) => "une membrane neuve".into(),
            Some(Ou::Celle { tableau, membrane }) => self.titre_de(tableau, membrane),
        };
        let mut rangees = vec![("Où elle écrit", OU, ou)];
        if e.ou.is_some() {
            let lit = match e.lues.len() {
                0 => "cette membrane seule".to_string(),
                1 => "cette membrane et une autre".into(),
                n => format!("cette membrane et {n} autres"),
            };
            rangees.push(("Ce qu'elle lit", LUES, lit));
        }
        if d_ici {
            rangees.push(("Jusqu'à quand", DUREE, en_mots(e.duree).into()));
        }
        let autoriser = match &e.ou {
            None => "Autoriser : choisis d'abord où elle écrit".to_string(),
            Some(Ou::Neuve) => "Autoriser dans une membrane neuve".into(),
            Some(Ou::Celle { tableau, membrane }) => {
                format!("Autoriser dans {}", self.titre_de(tableau, membrane))
            }
        };
        let mut suite = vec![(autoriser, Reponse::Oui)];
        if d_ici {
            suite.push(("Tout le document…".into(), TOUT));
        }
        let sortir = if demande { "Refuser" } else { "Revenir" };
        suite.push((sortir.into(), Reponse::Annuler));
        let (choix, precisions) = reglages(rangees, suite);
        Question {
            titre: titre(e),
            texte: texte.join("\n\n"),
            choix,
            precisions,
            eteintes: (e.ou.is_none().then_some(Reponse::Oui))
                .into_iter()
                .collect(),
            ..Default::default()
        }
    }

    /// **Une IA demande** : la question s'ouvre au milieu de ce qu'on fait, sans réponse en évidence (🐞 433).
    pub(super) fn montrer_l_acces_demande(&mut self, e: EnCours) {
        self.montrer_l_acces(e, None);
        if let Some((question, _)) = &mut self.ui.question {
            question.venue_seule = true;
        }
    }

    /// **Montre où l'on en est**, l'évidence sur cette réponse si elle y est, sur la première sinon.
    pub(super) fn montrer_l_acces(&mut self, e: EnCours, evidence: Option<Reponse>) {
        if let Etape::Membranes(liste) = e.etape.clone() {
            return self.montrer_les_membranes(e, &liste, evidence);
        }
        let mut question = match &e.etape {
            Etape::Accord | Etape::Membranes(_) => self.question_d_accord(&e),
            Etape::Tout => question_tout_le_document(&e, &self.dire_annuler()),
            Etape::SaMembrane => {
                let titre = match &e.ou {
                    Some(Ou::Celle { tableau, membrane }) => self.titre_de(tableau, membrane),
                    _ => String::new(),
                };
                super::sa_membrane::question_sa_membrane(&e, &titre)
            }
            Etape::Avant | Etape::IciAussi => {
                let permis = match &e.pour {
                    Pour::Avant { permis } | Pour::Ailleurs { permis } => permis.as_str(),
                    Pour::Demande { .. } => "",
                };
                match e.etape {
                    Etape::Avant => question_d_avant(&e, permis),
                    _ => question_ici_aussi(&e, permis),
                }
            }
        };
        // Tout le document se partage aussi : « Accord » l'a déjà dit dans son texte.
        if matches!(e.etape, Etape::Tout | Etape::Avant | Etape::IciAussi) {
            if let Some(dit) = self.ce_qui_passe_d_une_ia_a_l_autre(&e) {
                question.texte.push_str(&format!("\n\n{dit}"));
            }
        }
        let rang = |r| question.choix.iter().position(|(_, c)| *c == r);
        if let Some(rang) = evidence.and_then(rang) {
            question.focus = rang;
        }
        self.demander_sur_un_geste(question, Suite::AccordPublic(Box::new(e)));
    }

    /// Le document ouvert, tel qu'un accès le reconnaît.
    pub(super) fn document_tenu(&self) -> Option<String> {
        self.disque.ecriture.as_ref()?.document_tenu()
    }

    /// **Sa réponse à une IA**, une étape après l'autre. Échap refuse, ou revient d'une étape.
    pub(crate) fn repondre_a_l_ia(&mut self, e: EnCours, reponse: Reponse) {
        match (e.etape.clone(), reponse) {
            (Etape::Membranes(liste), _) => {
                self.repondre_a_la_liste_des_membranes(e, liste, reponse)
            }
            (Etape::Accord | Etape::Avant, OU) => self.chercher_une_membrane(e, OU),
            (Etape::Accord, LUES) => self.chercher_une_membrane(e, LUES),
            (Etape::Accord | Etape::Tout, DUREE) => {
                let duree = match e.duree {
                    Duree::CetteFois => Duree::JusquAuRetrait,
                    Duree::JusquAuRetrait => Duree::CetteFois,
                };
                self.montrer_l_acces(EnCours { duree, ..e }, Some(DUREE));
            }
            (Etape::Tout, PARTOUT) => {
                let tous = !e.tous;
                self.montrer_l_acces(EnCours { tous, ..e }, Some(PARTOUT));
            }
            (Etape::Tout, DROITS) => {
                let ecrire = !e.ecrire;
                self.montrer_l_acces(EnCours { ecrire, ..e }, Some(DROITS));
            }
            // « Tous mes documents » ne se retient jamais d'une question à l'autre.
            (Etape::Accord, TOUT) => {
                let e = EnCours { tous: false, ..e };
                self.montrer_l_acces(e.a(Etape::Tout), None);
            }
            (Etape::Accord, Reponse::Oui) => self.autoriser(e),
            (Etape::Accord, _) => match &e.pour {
                Pour::Demande { demande, .. } => {
                    self.donner(demande, Issue::Refusee);
                    self.lancement.agents.acces.tues.taire(&e.client.hote);
                }
                Pour::Avant { .. } | Pour::Ailleurs { .. } => {
                    self.montrer_l_acces(e.a(Etape::Avant), None);
                }
            },
            (Etape::Tout, Reponse::Oui) => self.autoriser_tout(&e),
            (Etape::Tout, _) => self.montrer_l_acces(e.a(Etape::Accord), None),
            (Etape::Avant, TOUT) => self.laisser_ce_document(&e),
            (Etape::IciAussi, Reponse::Oui) => self.ouvrir_ce_document_aussi(&e),
            (Etape::SaMembrane, Reponse::Oui) => self.rendre_sa_membrane(&e),
            (Etape::Avant | Etape::IciAussi | Etape::SaMembrane, RETIRER) => {
                let dit = self.retirer_l_ia(&e.client.id);
                self.ui.show_toast_a_lire(dit);
            }
            (Etape::IciAussi | Etape::SaMembrane, _) => self.refuser_ce_document(&e),
            (Etape::Avant, _) => self.lancement.agents.acces.tues.taire(&e.client.hote),
        }
    }

    /// **« Autoriser »** : ce que la question montrait, et rien d'autre. Sinon la raison se dit, et la question
    /// revient.
    fn autoriser(&mut self, e: EnCours) {
        match self.chez_elle(&e) {
            Ok((chez, titre)) => {
                match &e.pour {
                    Pour::Demande { demande, .. } => {
                        self.donner(demande, Issue::Accordee(Droits::Membrane(chez), e.duree));
                        self.retenir_le_passage(&e.client.id, demande);
                    }
                    Pour::Avant { .. } | Pour::Ailleurs { .. } => {
                        let droits = Droits::Membrane(chez);
                        return self.regler_l_acces_d_avant(&e.client.id, droits);
                    }
                }
                let dit = format!("{} aura la membrane {titre}.", e.signature());
                self.ui.show_toast_a_lire(dit);
            }
            Err(pourquoi) => {
                self.ui.show_toast_a_lire(pourquoi);
                self.reposer_a_l_ia(&e);
            }
        }
    }

    /// L'accès choisi, et le titre de sa membrane ; rien ne naît si un choix ne tient plus.
    pub(super) fn chez_elle(&mut self, e: &EnCours) -> Result<(Chez, String), String> {
        let qui = e.signature();
        if !self.attend_encore(e) {
            return Err(e.n_attend_plus());
        }
        if self.document_tenu() != e.ici.tenu {
            return Err("Le document a changé pendant la question : rien n'est donné.".into());
        }
        let (tableau, membrane) = match &e.ou {
            None => return Err("Aucune membrane n'est choisie : rien n'est donné.".into()),
            Some(Ou::Neuve) => self.naitre_pour(&qui)?,
            Some(Ou::Celle { tableau, membrane }) => (tableau.clone(), membrane.clone()),
        };
        let lues: Vec<Id> = (e.lues.iter())
            .filter(|m| self.est_une_membrane(&tableau, m))
            .cloned()
            .collect();
        if !self.est_une_membrane(&tableau, &membrane) || lues.len() != e.lues.len() {
            return Err("Une membrane choisie n'est plus là : rien n'est donné.".into());
        }
        // Un document neuf n'a de fichier qu'à son premier geste : la membrane qui vient de naître.
        let document = self
            .document_tenu()
            .ok_or("Ce document n'est dans aucun fichier : rien n'est donné.")?;
        let titre = self.titre_de(&tableau, &membrane);
        Ok((Chez::neuf(document, (tableau, membrane), lues)?, titre))
    }

    pub(super) fn est_une_membrane(&self, tableau: &str, id: &str) -> bool {
        let a = self.store.project.annotation(tableau, id);
        matches!(a, Some(Annotation::Membrane { .. }))
    }

    /// **Sa membrane neuve**, au milieu de ce que l'utilisateur regarde, sans rien prendre de ce qui y est. C'est
    /// lui qui la pose : `Ctrl+Z` la retire, et l'accès dort.
    pub(super) fn naitre_pour(&mut self, titre: &str) -> Result<(Id, Id), String> {
        use glucose_core::store::agents::Maison;
        let tableau = self.store.project.active_board_id.clone();
        let (largeur, hauteur) = crate::interactions::tools::NEW_CONTAINER_SIZE;
        let (l, h) = self.taille_de_la_fenetre();
        let milieu = (f64::from(l) / 2.0, f64::from(h) / 2.0);
        let (x, y) = self.store.viewport().vers_le_monde(milieu);
        let voulue = glucose_core::geometry::Rect {
            left: x - largeur / 2.0,
            top: y - hauteur / 2.0,
            width: largeur,
            height: hauteur,
        };
        let place = self
            .store
            .place_libre(&tableau, voulue, Maison::Aucune, &[])
            .map_err(|_| "Glucose n'a trouvé aucune place pour sa membrane.".to_string())?;
        let id = self.store.generate_id("membrane");
        let mut membrane = Annotation::membrane(&id, place.x, place.y, largeur, hauteur);
        if let Annotation::Membrane { text, .. } = &mut membrane {
            *text = Some(titre.to_string());
        }
        self.store.begin_live_edit();
        self.store.add_annotation(&tableau, membrane);
        self.store.end_live_edit();
        self.consigner();
        Ok((tableau, id))
    }

    /// L'IA attend-elle encore cette réponse ? Sa demande se périme, son accès se retire ailleurs.
    pub(super) fn attend_encore(&self, e: &EnCours) -> bool {
        let d_avant = match &e.pour {
            Pour::Demande { demande, .. } => return self.au_guichet(demande, |_| ()).is_some(),
            Pour::Avant { .. } => true,
            Pour::Ailleurs { .. } => false,
        };
        self.etat_de_la_porte().is_ok_and(|etat| {
            let elle = etat.accords.iter().find(|a| a.client_id == e.client.id);
            elle.is_some_and(|a| match e.etape {
                Etape::SaMembrane => a.lesquels().is_none(),
                _ => a.attend_sa_reponse() == d_avant && a.lesquels().is_some(),
            })
        })
    }

    /// Une demande qui attend sa réponse au guichet.
    fn au_guichet<R>(
        &self,
        demande: &str,
        geste: impl FnOnce(&mut Autorisation) -> R,
    ) -> Option<R> {
        for guichet in self.guichets() {
            let mut g = guichet.lock().unwrap_or_else(PoisonError::into_inner);
            let elle = (g.autorisations.iter_mut())
                .find(|a| a.demande == demande && a.issue == Issue::Attente);
            if let Some(a) = elle {
                return Some(geste(a));
            }
        }
        None
    }

    /// La réponse part au guichet, où la page de l'IA la lira.
    pub(super) fn donner(&self, demande: &str, issue: Issue) {
        self.au_guichet(demande, |a| a.issue = issue);
    }

    /// **La question est partie sans réponse** (une autre l'a chassée) : elle revient dès que l'écran est libre.
    /// Celle d'un accès d'avant revient d'elle-même, au prochain appel de son IA.
    pub(crate) fn reposer_a_l_ia(&mut self, e: &EnCours) {
        if let Pour::Demande { demande, .. } = &e.pour {
            self.au_guichet(demande, |a| a.posee = false);
        }
    }

    /// **Un accès d'avant attend** (ACCES-4) : la question se pose, si l'écran est libre et s'il n'a répondu ni
    /// « Plus tard » ni « Refuser » à cette adresse (TUES-1). La liste de la porte la rouvre quand il veut.
    pub(super) fn demander_pour_un_acces_d_avant(&mut self, accord: &Accord) {
        let se_tait = self.lancement.agents.acces.tues.se_tait(&accord.hote);
        if se_tait || self.ui.question.is_some() {
            return;
        }
        let e = EnCours::avant(accord, self.ici(), crate::app::agents::a_present());
        self.montrer_l_acces_demande(e);
    }

    /// Depuis la liste de la porte : la même question, même après « Plus tard ».
    pub(super) fn rouvrir_la_question_d_avant(&mut self, client_id: &str) {
        let etat = self.etat_de_la_porte();
        let accord =
            (etat.ok()).and_then(|e| e.accords.into_iter().find(|a| a.client_id == client_id));
        if let Some(accord) = accord {
            let ici = self.document_tenu();
            let tues = &mut self.lancement.agents.acces.tues;
            if !accord.attend_sa_reponse() {
                tues.laisser_demander_ici(&accord.hote, ici.as_deref());
                if accord.lesquels().is_none() {
                    return self.demander_pour_sa_membrane(&accord);
                }
                return self.demander_pour_ce_document(&accord);
            }
            tues.laisser_demander(&accord.hote);
            self.demander_pour_un_acces_d_avant(&accord);
        }
    }

    /// **Sa réponse à un accès d'avant** : une membrane, ou un document. Dit ce qui a vraiment eu lieu.
    pub(super) fn regler_l_acces_d_avant(&mut self, client_id: &str, droits: Droits) {
        let garde = match &droits {
            Droits::Membrane(_) | Droits::Canevas(_) => {
                "n'a plus que la membrane choisie".to_string()
            }
            Droits::Tout { ou, .. } => {
                let noms: Vec<String> = ou.nommes().iter().map(|d| d.nom()).collect();
                format!("garde {}, et lui seul", noms.join(", "))
            }
        };
        let fait = self.sur_l_etat_de_la_porte(|etat| etat.resserrer(client_id, droits));
        let dit = match fait {
            None => "Cette IA n'a plus ta porte.".to_string(),
            Some((a, ecrit)) => {
                let suite = match ecrit {
                    Ok(()) => ".".to_string(),
                    Err(e) => format!(
                        ", mais le disque ne l'a pas noté ({e}) : Glucose le redemandera au prochain lancement."
                    ),
                };
                format!("{} {garde}{suite}", a.signature())
            }
        };
        self.ui.show_toast_a_lire(dit);
        self.sonder();
    }
}
