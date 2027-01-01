//! **PARTAGE-SURVIT — un canevas partagé survit au relancement de Glucose** (ACCÈS-H24 point 3,
//! fiche 131).
//!
//! Demande du 22/11 : *« que je puisse me connecter à distance […] en lecture + écriture pour
//! interagir avec elle »* — de loin, il entre dans son canevas par le code « écrire ». La salle
//! garde tout (la base et chaque geste numéroté) : on y entre même quand le Glucose installé est fermé.
//! Mais le Glucose installé relancé (son service, une mise à jour, le PC redémarré) **ne participait
//! plus** : ce qu'on faisait de loin n'arrivait plus dans son document, et ce que le relais y
//! écrivait ne partait plus.
//!
//! # Revenir, jamais au numéro exact (REVENIR-2, fiche 148)
//!
//! Glucose retient, pour chaque document partagé (par son fichier) : **le code de la salle**,
//! **une borne basse** — un numéro de la salle que le fichier contient à coup sûr, sur le disque —, et
//! s'il y est encore (**dedans**). Au lancement, un document dedans **revient** dans sa salle : il la
//! reçoit depuis sa base, la rebâtit à la borne (l'ancêtre commun) et maintenant, puis fusionne
//! (`Store::revenir_dans_la_salle`, fiche 147 § 6). Une borne trop basse ne perd rien : au pire, une
//! version d'ici dite en conflit. Un arrêt net revient donc aussi, et rien n'attend plus, à la
//! fermeture, le retour de mes gestes : partis ou non, ils sont dans le fichier.
//!
//! **« Quitter » ne l'oublie plus** (fiche 146 § 4, le 1) : le document garde son code, dehors ; son
//! prochain « Partager » revient dans la même salle au lieu d'en ouvrir une seconde.
//!
//! Sous **une marque neuve** : les noms de mes lettres d'avant ne se mêlent pas aux nouvelles.
//!
//! **Dans le dossier de Glucose, lisible de lui seul — jamais dans le `.glucose`** : le code
//! « écrire » est un secret ; un fichier envoyé à quelqu'un ne l'emporte pas.

use crate::agents::json::Json;
use crate::app::GlucoseApp;
use crate::boite_noire::enregistrement::travail::Travail;
use crate::persist::ecriture::{trace::Trace, Ecriture};
use glucose_core::persist::histoire::Ouvert;
use glucose_core::salle::code::Code;
use glucose_core::store::journal::par_propriete::Lecture;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};

pub(crate) mod absence;
pub(crate) mod en_cours;
mod jete;
mod ligne;
pub(crate) mod rideaux;
mod touches;
use absence::{Absence, Vu};
use en_cours::{ARetenir, EnCours};
use rideaux::MesRideaux;

/// Le fichier, dans le dossier de Glucose.
pub const FICHIER: &str = crate::chemins::CANEVAS;

/// **Ce que Glucose retient d'un document partagé.**
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Souvenir {
    /// Le code de la salle — celui qui écrit, s'il l'a.
    pub code: String,
    /// Un numéro de la salle que le fichier contient à coup sûr : jamais plus haut.
    pub retenu: u64,
    /// **Quelle salle** : le nom de la lettre de sa base. Un même code mène à une autre histoire sur
    /// un autre serveur, ou dans une salle effacée puis remplie (🐞 44). Vide : on ne sait pas.
    pub salle: String,
    /// Encore dans la salle : le lancement l'y fait revenir. « Quitter » le met dehors.
    pub dedans: bool,
    /// **Comment ce fichier a lu les gestes de la salle** (fiche 367) : la clé « par_champ » ;
    /// absente, une version d'avant l'a écrit — ou récrit, après un retour en arrière — et les a
    /// posés nœud entier. L'ancêtre de REVENIR se rebâtit de même. « sans_blocs » dit la même chose des cases d'un storyboard
    /// (🐞 385).
    pub lecture: Lecture,
    /// **Rien n'y a été écrit d'ici** (fiche 530) : le quitter ne demande rien. Absent : on ne sait
    /// pas, et l'on demande.
    pub intact: bool,
    /// **De quoi reconnaître ce document** (🐞 270) : un nom de fichier se reprend. `None` : écrit par
    /// une version d'avant ; le contenu de la salle en décidera.
    pub trace: Option<Trace>,
    /// Combien de mes gestes attendaient leur numéro quand on a quitté la salle. `None` : on y est, ou l'on ne sait pas.
    pub attendaient: Option<usize>,
    /// Ce que cet appareil retient de ses rideaux ouverts.
    pub rideaux: MesRideaux,
    /// Jusqu'où l'histoire d'ici va dans la salle, et quand on y était.
    pub vu: Vu,
    /// Où, dans l'histoire d'ici, sont les gestes faits sans qu'on y soit.
    pub absences: Vec<Absence>,
    /// Un retour qui s'écrit : tant que le disque ne l'a pas entier, tout le reste dit l'état d'avant lui.
    pub en_cours: Option<EnCours>,
    /// Son document est jeté, et vient de là : ce souvenir se range alors sous l'endroit où il est.
    pub jete_de: Option<String>,
}

/// Ce qui suit le nom d'un fichier dont un autre a pris la place, dans les souvenirs.
const DE_COTE: &str = " (mis de côté)";

pub(super) const PAS_LE_MEME: &str =
    "Un document partagé portait ce nom, mais ce document n'est pas lui, ou en est une version plus ancienne : il n'y est pas entré, et reste à toi seul. Pour retourner dans ce partage : « Rejoindre », avec son code.";

/// Tous les souvenirs, par fichier de document. Absent ou illisible : aucun.
fn tous(fichier: &Path) -> Vec<(String, Json)> {
    match std::fs::read_to_string(fichier).map(|t| Json::lire(&t)) {
        Ok(Ok(Json::Objet(o))) => o,
        _ => Vec::new(),
    }
}

/// Le souvenir de ce document. Celui d'avant REVENIR-2 (`confirme`, `null` après un arrêt net) se
/// lit encore : il était dedans, et sa borne vaut au moins zéro.
pub fn lire(fichier: &Path, document: &str) -> Option<Souvenir> {
    let (_, s) = tous(fichier).into_iter().find(|(d, _)| d == document)?;
    Souvenir::lu(&s)
}

/// **Les salles des documents qui sont encore sur le disque**, par leur identité : les copies des lettres des autres s'effacent.
pub(super) fn salles_encore_la(fichier: &Path) -> Vec<String> {
    let encore = |d: &str| jete::y_est_peut_etre(Path::new(d.strip_suffix(DE_COTE).unwrap_or(d)));
    (tous(fichier).iter())
        .filter(|(d, _)| encore(d))
        .filter_map(|(_, s)| Code::lire_le_texte(s.get("code")?.as_str()?))
        .map(|c| c.salle())
        .collect()
}

/// Combien de fois un souvenir s'est écrit : qui en garde un sait s'il doit le relire.
static ECRITURES: AtomicU64 = AtomicU64::new(0);

pub(super) fn ecritures() -> u64 {
    ECRITURES.load(Ordering::Relaxed)
}

/// Retient ce souvenir pour ce document — ou l'oublie (`None`).
pub fn retenir(fichier: &Path, document: &str, souvenir: Option<&Souvenir>) -> Result<(), String> {
    let mut tous = tous(fichier);
    tous.retain(|(d, _)| d != document);
    if let Some(s) = souvenir {
        tous.push((document.to_string(), s.en_ligne()));
    }
    let ecrit = crate::ia::cles::ecrire_secret(fichier, Json::Objet(tous).ecrire().as_bytes());
    ECRITURES.fetch_add(1, Ordering::Relaxed);
    ecrit
}

/// Ce document n'est pas celui de cette salle : son souvenir se garde à côté, et ne le vise plus.
fn mettre_de_cote(fichier: &Path, document: &str, s: &Souvenir) -> Result<(), String> {
    retenir(fichier, &format!("{document}{DE_COTE}"), Some(s))?;
    retenir(fichier, document, None)
}

/// **La borne du partage, tenue sur le disque** : la dernière retenue, et la synchronisation en vol
/// avec le numéro qu'elle rendra sûr. Une seule à la fois : le disque donne son propre rythme.
/// Avec elle, la lecture sous laquelle le fichier la contient : celle d'ici, une fois revenu.
#[derive(Default)]
pub struct Borne {
    pub retenue: u64,
    pub lecture: Lecture,
    /// La trace du document tel que le disque le tient à coup sûr.
    pub trace: Option<Trace>,
    pub vu: Vu,
    /// Un retour s'écrit : le souvenir garde celui d'avant jusqu'à ce que le disque l'ait entier.
    pub(super) a_retenir: ARetenir,
    en_vol: Option<EnVol>,
}

/// Une synchronisation partie : sa réponse, et ce qu'elle rendra sûr.
struct EnVol {
    reponse: Receiver<Result<(), String>>,
    n: u64,
    vu: Vu,
    trace: Trace,
}

impl Borne {
    /// La même histoire, reprise de zéro : la salle n'est pas celle qu'on a connue ; le document, si.
    pub(super) fn repartir(&mut self) {
        let trace = self.trace;
        *self = Self {
            trace,
            ..Self::default()
        };
    }

    /// Partant de ce numéro, sûr, lu ainsi.
    pub fn depuis((retenue, lecture): (u64, Lecture)) -> Self {
        Self {
            retenue,
            lecture,
            ..Self::default()
        }
    }
}

/// Hors de sa salle, cela se dit : sinon l'on écrit en se croyant entendu (🐞 365).
const PAS_REVENU_SEUL: &str =
    "Ce document est partagé, mais n'a pas pu revenir dans le partage : ce que tu écris reste ici. « Collaborer » l'y ramène.";

/// Quitté exprès, cela se dit une fois, au moment où l'on part.
pub(super) const QUITTE: &str =
    "Partage quitté : ce que tu écris reste ici. « Collaborer » te ramène dans le partage.";

impl GlucoseApp {
    /// Le fichier du document ouvert, s'il en a un : la clé de son souvenir.
    /// Le document dont cette fenêtre tient le partage — **seulement si elle l'écrit** (fiche 144
    /// § 2) : une seconde fenêtre qui le lit sans le verrou (il est tenu ailleurs) ne reprend pas
    /// sa salle, et ne retient rien — elle retiendrait un numéro que le fichier ne contient pas.
    pub(crate) fn document_du_canevas(&self) -> Option<String> {
        let document = self.disque.objets.document()?;
        let scribe = (self.disque.ecriture.as_ref())
            .is_some_and(|e| crate::persist::verrou::meme_fichier(&e.chemin, &document));
        scribe.then(|| document.display().to_string())
    }

    /// **La salle du document ouvert, qu'on l'écrive ou non** (un document, une salle, bulle 4).
    /// Sans l'écrire, rien ne dit ce que le fichier contient de la salle : la borne est zéro.
    pub(crate) fn salle_du_document(&self) -> Option<Souvenir> {
        let document = self.disque.objets.document()?.display().to_string();
        let mut s = lire(&self.disque.canevas, &document)?;
        if self.document_du_canevas().is_none() {
            s.retenu = 0;
        }
        Some(s)
    }

    /// **La salle du document qui portait ce nom** : celui-ci n'est pas lui, ou en est une version plus ancienne. L'appareil
    /// l'a connue, et garde son code.
    pub(super) fn salle_de_cote(&self) -> Option<Souvenir> {
        let document = self.disque.objets.document()?.display().to_string();
        lire(&self.disque.canevas, &format!("{document}{DE_COTE}"))
    }

    /// **Une salle neuve ouverte sur un document qu'on n'écrit pas** (fichier en lecture seule) :
    /// son code se retient tout de suite, dehors, à zéro — sinon chaque « Partager » en ouvrirait
    /// une de plus. Rien d'autre ne s'y retient ensuite (fiche 144 § 2).
    pub(super) fn retenir_une_salle_sans_ecrire(&mut self) {
        if self.document_du_canevas().is_some() {
            return;
        }
        let (Some(document), Some(code)) = (self.disque.objets.document(), self.code_du_partage())
        else {
            return;
        };
        let s = Souvenir {
            code,
            lecture: Lecture::ParChamp,
            rideaux: MesRideaux::de(&self.store),
            ..Souvenir::default()
        };
        self.retenir_le_canevas(Some((document.display().to_string(), s)));
    }

    /// Le code du partage en cours : le plus haut qu'on ait (administrer, écrire, lire).
    fn code_du_partage(&self) -> Option<String> {
        let code = self.lancement.agents.partage.as_ref()?.le_plus_fort();
        Some(
            (code.texte_admin())
                .or_else(|| code.texte_ecrire())
                .unwrap_or_else(|| code.texte_lire()),
        )
    }

    /// **Ce que le document partagé laisse en se fermant**, tout consigné : son code, et le dernier
    /// numéro de la salle qu'il contient — retenu une fois le fichier synchronisé.
    pub(crate) fn souvenir_du_canevas(&self) -> Option<(String, Souvenir)> {
        // Une lettre refusée arrête la borne avant elle (🐞 133), pas ce que l'histoire d'ici contient.
        let (retenu, vu) = (self.store.borne_sure()?, self.vu_maintenant()?);
        let trace = self.disque.ecriture.as_ref().map(Ecriture::trace);
        Some((
            self.document_du_canevas()?,
            self.souvenir_dedans(retenu, vu, trace)?,
        ))
    }

    /// Dans la salle, le fichier contenant ceci d'elle.
    fn souvenir_dedans(&self, retenu: u64, vu: Vu, trace: Option<Trace>) -> Option<Souvenir> {
        let cp = self.lancement.agents.partage.as_ref()?;
        Some(Souvenir {
            code: self.code_du_partage()?,
            retenu,
            salle: cp.salle.clone(),
            dedans: true,
            lecture: cp.borne.lecture,
            intact: self.sans_nom_ni_geste(),
            trace,
            attendaient: None,
            rideaux: MesRideaux::de(&self.store),
            vu,
            absences: self.lancement.agents.absences.clone(),
            en_cours: None,
            jete_de: None,
        })
    }

    /// Le retient, une fois le document écrit et synchronisé. **Un échec se dit à l'écran** : le
    /// souvenir d'avant reste sur le disque, et la relance ramènerait dans l'ancienne salle.
    pub(crate) fn retenir_le_canevas(&mut self, souvenir: Option<(String, Souvenir)>) {
        if let Some((document, s)) = souvenir {
            let garde = retenir(&self.disque.canevas, &document, Some(&s));
            if garde.is_ok() {
                self.lancement.agents.rideaux_retenus = s.rideaux;
            }
            if let Err(e) = garde {
                crate::dire_erreur!("[Glucose] canevas partagé : pas retenu ({e})");
                self.ui.show_toast_a_lire(format!(
                    "Ce partage n'a pas pu être gardé sur le disque : après une relance, ce document pourrait revenir dans son ancien partage ({e})"
                ));
            }
        }
    }

    /// **Ce fichier porte maintenant ce que portait l'ancien : sa salle le suit** (🐞 269, fiche 530).
    /// Relié, un document la retient en se fermant ; mais nommé tant qu'elle ne répond pas, ou
    /// renommé fermé, il oubliait son code.
    ///
    /// **Et rien d'autre n'y reste** (🐞 270) : un nom libéré se reprend (« Canevas 1 »). Un
    /// document qui n'est dans aucune salle entrait au lancement suivant dans celle de l'ancien.
    pub(crate) fn la_salle_suit(&mut self, ancien: Option<&str>, nouveau: &Path) {
        let salle = ancien.and_then(|d| lire(&self.disque.canevas, d));
        match salle {
            Some(s) => self.retenir_le_canevas(Some((nouveau.display().to_string(), s))),
            None => self.oublier_la_salle(nouveau),
        }
    }

    /// **Ce fichier est-il le document qu'on a partagé sous ce nom ?** (🐞 270) Demandé à chaque
    /// ouverture, avant que rien ne parte : remplacé depuis l'explorateur, restauré d'une vieille
    /// copie, il garde le nom et pas l'histoire. Il n'entre alors dans aucune salle, et Glucose le
    /// dit. Le code n'est pas jeté : si le vrai revient à sa place, il retrouve sa salle.
    ///
    /// **S'il a une salle, ce qui y naît porte une marque dès maintenant** (🐞 282) : écrit sans réseau, il y reviendra. Sans
    /// elle, deux personnes loin de la salle donnaient le même numéro à deux nœuds, et l'un prenait la place de l'autre.
    pub(crate) fn reconnaitre_le_document(&mut self, ouvert: &Ouvert, chemin: &Path) {
        self.garder_ou_mettre_de_cote_sa_salle(ouvert, chemin);
        let retenu = lire(&self.disque.canevas, &chemin.display().to_string());
        let sans_salle = retenu.is_none();
        let mut retenu = retenu.unwrap_or_default();
        self.lancement.agents.absences = std::mem::take(&mut retenu.absences);
        self.disque.recues = retenu.trace.map(|t| (t, absence::recues_apres(&t, ouvert)));
        self.retrouver_mes_rideaux(retenu.rideaux);
        if sans_salle {
            return;
        }
        // Sans hasard du système, il n'y a pas de partage non plus : `nouvelle_marque` le dira alors.
        if let Ok(marque) = super::nouvelle_marque() {
            let valable = self.store.participer(&marque);
            debug_assert!(valable, "une marque neuve est toujours valable");
        }
    }

    fn garder_ou_mettre_de_cote_sa_salle(&mut self, ouvert: &Ouvert, chemin: &Path) {
        let document = chemin.display().to_string();
        let canevas = self.disque.canevas.clone();
        let le_sien = |s: &Souvenir| s.trace.is_none_or(|t| t.est_dans(ouvert));
        let mut dire = false;
        let fait = match lire(&canevas, &document) {
            Some(s) if le_sien(&s) => return,
            Some(s) => {
                dire = s.dedans;
                mettre_de_cote(&canevas, &document, &s)
            }
            None => match jete::le_sien_de_cote(&canevas, chemin, le_sien) {
                Some((cle, s)) => retenir(&canevas, &document, Some(&jete::rendu(s)))
                    .and_then(|()| retenir(&canevas, &cle, None)),
                None => return,
            },
        };
        if let Err(e) = fait {
            crate::dire_erreur!("[Glucose] canevas partagé : souvenir pas mis à jour ({e})");
        }
        // Une fois de côté seulement : la fenêtre proposait sinon de « Revenir dans sa salle ».
        if dire {
            (self.chronique).noter_le_travail(Travail::SalleDUnAutre);
            self.montrer_collaborer_avec(Some(PAS_LE_MEME.into()));
        }
    }

    /// **Le contenu dit que ce document n'est pas de cette salle** (🐞 270), et son souvenir, d'une
    /// version d'avant, ne disait rien : on en sort sans y avoir rien mis. Son code reste de côté, lui aussi : c'est
    /// peut-être celui qui administre la salle.
    pub(super) fn ne_pas_entrer(&mut self) {
        self.lancement.agents.partage = None;
        self.ui.porte_ouverte = self.lancement.agents.publique.is_some();
        if let Some(document) = self.document_du_canevas() {
            let canevas = &self.disque.canevas;
            let fait = lire(canevas, &document).map(|s| mettre_de_cote(canevas, &document, &s));
            if let Some(Err(e)) = fait {
                crate::dire_erreur!("[Glucose] canevas partagé : souvenir pas mis à jour ({e})");
            }
        }
        (self.chronique).noter_le_travail(Travail::SalleDUnAutre);
        self.montrer_collaborer_avec(Some(PAS_LE_MEME.into()));
        self.sonder();
    }

    /// Ce fichier n'est plus dans aucune salle : supprimé, renommé, ou remplacé par un autre.
    pub(crate) fn oublier_la_salle(&mut self, document: &Path) {
        let document = document.display().to_string();
        if lire(&self.disque.canevas, &document).is_none() {
            return;
        }
        if let Err(e) = retenir(&self.disque.canevas, &document, None) {
            crate::dire_erreur!("[Glucose] canevas partagé : code pas oublié ({e})");
            self.ui.show_toast_a_lire(format!(
                "L'ancien partage de ce nom n'a pas pu être oublié : un document qui le reprend \
                 pourrait y entrer après une relance ({e})"
            ));
        }
    }

    /// **Le partage commence, revient, ou sa borne monte** : son souvenir dit « dedans », à la borne
    /// que le disque a rendue sûre.
    pub(crate) fn retenir_le_canevas_en_cours(&mut self) {
        let borne = self.lancement.agents.partage.as_ref().map(|cp| &cp.borne);
        let Some(borne) = borne.filter(|b| !b.a_retenir.s_ecrit()) else {
            return;
        };
        let s = self.souvenir_dedans(borne.retenue, borne.vu.clone(), borne.trace);
        self.retenir_le_canevas(self.document_du_canevas().zip(s));
    }

    /// **Un canevas partagé a son fichier dès qu'on y entre** (🐞 263) : sans lui, son code ne se
    /// retenait nulle part, et Glucose tué avant le premier geste oubliait la salle — rejointe, ou
    /// ouverte depuis un document vierge. **Rien n'y est écrit d'ici, donc rien à enregistrer** : le
    /// quitter le range sans question (`laisser_puis`) — resté brouillon, il passerait devant tout
    /// document au lancement suivant (BROUILLON-1) ; fermer Glucose le garde, et l'on y revient.
    pub(super) fn garder_le_canevas_partage(&mut self) {
        if self.disque.objets.document().is_none() {
            if let Err(e) = self.s_assurer_d_un_fichier() {
                return self.dire_l_echec(&e);
            }
            self.saved_version = self.store.version;
        }
        // Sa naissance suffit à le reconnaître ; la borne, en montant, en dira plus.
        let ne = self.disque.ecriture.as_ref().map(Ecriture::naissance);
        if let Some(cp) = self.lancement.agents.partage.as_mut() {
            cp.borne.trace = cp.borne.trace.or(ne);
        }
        self.retenir_le_canevas_en_cours();
    }

    /// Un canevas partagé sans nom, où rien n'est écrit d'ici.
    fn sans_nom_ni_geste(&self) -> bool {
        let sans_nom = (self.disque.ecriture.as_ref()).is_some_and(|e| e.brouillon);
        sans_nom && !self.is_dirty()
    }

    /// **« Quitter le partage »** : le document garde son code, dehors — tout écrit et synchronisé
    /// d'abord, pour que la borne soit la plus haute possible.
    pub(crate) fn laisser_le_canevas(&mut self) {
        self.consigner();
        let sur = (self.disque.ecriture.as_ref()).is_some_and(|e| e.synchroniser().is_ok());
        let Some(document) = self.document_du_canevas() else {
            return;
        };
        // Pas encore revenu (sans réseau, une salle fermée), rien ne se calcule : celui du disque dit la salle, et c'est lui
        // qu'il faut mettre dehors. Sans cela, on y retournait au lancement suivant (fiche 530).
        let attendaient = self.store.partage.as_ref().map(|p| p.en_attente());
        let souvenir = (sur.then(|| self.souvenir_du_canevas()).flatten())
            .map(|(_, s)| Souvenir { attendaient, ..s })
            .or_else(|| lire(&self.disque.canevas, &document));
        if let Some(s) = souvenir {
            let dehors = Souvenir { dedans: false, ..s };
            self.retenir_le_canevas(Some((document, dehors)));
        }
    }

    /// **À chaque tour du partage, la borne monte** : quand la salle a confirmé plus loin que la
    /// borne, ce qui attend s'écrit, une synchronisation part sans qu'on l'attende ; revenue, le
    /// numéro qu'elle couvrait est sûr et se retient.
    pub(crate) fn tenir_la_borne(&mut self) {
        self.tenir_la_borne_ainsi(false);
    }

    /// **La barrière des épreuves** (🐞 144) : la borne part si elle doit partir, puis on attend
    /// que le disque ait répondu — sans délai chiffré, qu'une machine lente dépasserait.
    #[cfg(test)]
    pub(crate) fn attendre_la_borne(&mut self) {
        self.tenir_la_borne();
        self.tenir_la_borne_ainsi(true);
    }

    /// `attendre` : la réponse du disque en vol est attendue plutôt que regardée en passant.
    fn tenir_la_borne_ainsi(&mut self, attendre: bool) {
        let (Some(confirme), Some(vu)) = (self.store.borne_sure(), self.vu_maintenant()) else {
            return;
        };
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        if let Some(EnVol {
            reponse,
            n,
            vu,
            trace,
        }) = &cp.borne.en_vol
        {
            let revenue = match attendre {
                true => reponse.recv().map_err(|_| TryRecvError::Disconnected),
                false => reponse.try_recv(),
            };
            match revenue {
                Err(TryRecvError::Empty) => return,
                Ok(Ok(())) => {
                    cp.borne.retenue = cp.borne.retenue.max(*n);
                    cp.borne.trace = Some(*trace);
                    cp.borne.vu = vu.clone();
                    cp.borne.a_retenir = ARetenir::Rien;
                    cp.borne.en_vol = None;
                    self.retenir_le_canevas_en_cours();
                }
                // Un geste attend encore le disque : ni la trace ni le numéro ne montent, ils le promettraient à la salle, qui le
                // croirait effacé d'ici au retour (🐞 270). Il s'écrira, et la borne montera avec lui. Redemander tout de suite
                // tournerait à vide : le refus réveille.
                Ok(Err(_)) | Err(TryRecvError::Disconnected) => {
                    cp.borne.en_vol = None;
                    return;
                }
            }
        }
        // Ce qui est venu pendant cette synchronisation repart aussitôt : aucun autre tour n'est promis (🐞 582).
        let Some(borne) = self.lancement.agents.partage.as_ref().map(|cp| &cp.borne) else {
            return;
        };
        if confirme <= borne.retenue && vu.n <= borne.vu.n && !borne.a_retenir.s_ecrit() {
            return;
        }
        self.consigner();
        // Le disque refuse : inutile de le presser à chaque tour, le scribe réessaie de lui-même (🐞 278).
        let accepte = (self.disque.ecriture.as_ref()).filter(|e| e.en_attente() == 0);
        let vu = Vu {
            calme: self.gestes_au_calme(),
            ..vu
        };
        let partie = accepte.map(|e| EnVol {
            reponse: e.synchroniser_plus_tard(),
            n: confirme,
            vu,
            trace: e.trace(),
        });
        if let (Some(partie), Some(cp)) = (partie, self.lancement.agents.partage.as_mut()) {
            cp.borne.en_vol = Some(partie);
        }
    }

    /// **Rouvert sans relancer Glucose, un document revient aussi dans sa salle** (🐞 365). Le quitter arrête son partage, et
    /// seul le lancement l'y ramenait : rouvert cinq secondes après, il restait seul, sans un mot, et ce qu'on y écrivait
    /// n'arrivait à personne. Au tour suivant, et non à l'ouverture : elle a fini de dire de quel document il s'agit.
    pub(super) fn revenir_apres_une_ouverture(&mut self) {
        let ouvert = std::mem::take(&mut self.disque.salle_a_reprendre);
        if ouvert && self.lancement.agents.partage.is_none() {
            self.reprendre_le_canevas_partage();
        }
    }

    /// **Les copies des lettres vivent dans le cache du système**, et celles dont le document n'est plus sur le disque
    /// s'en vont, à part : un disque lent ne retarde pas le lancement.
    pub(crate) fn garder_les_lettres_dans_le_cache(&mut self, dossier: &Path) {
        let var = |nom: &str| std::env::var_os(nom).map(std::path::PathBuf::from);
        let (local, cache, maison) = (var("LOCALAPPDATA"), var("XDG_CACHE_HOME"), var("HOME"));
        self.disque.lettres = crate::chemins::lettres_dans_le_cache(dossier, local, cache, maison);
        let (lettres, canevas) = (self.disque.lettres.clone(), self.disque.canevas.clone());
        let _ = std::thread::Builder::new()
            .name("glucose-lettres".into())
            .spawn(move || crate::salle::lien::balayer(&lettres, &salles_encore_la(&canevas)));
    }

    /// **Le document rouvert était-il dans sa salle ?** Il y revient — au lancement, et à chaque ouverture.
    pub(crate) fn reprendre_le_canevas_partage(&mut self) {
        self.disque.salle_a_reprendre = false;
        let Some(document) = self.document_du_canevas() else {
            return;
        };
        let Some(souvenir) = lire(&self.disque.canevas, &document) else {
            return;
        };
        // Un brouillon rouvert se dit « modifié » ; celui-ci, personne ici n'y a rien écrit.
        let sans_nom = (self.disque.ecriture.as_ref()).is_some_and(|e| e.brouillon);
        if souvenir.intact && sans_nom {
            self.saved_version = self.store.version;
        }
        match Code::lire_le_texte(&souvenir.code) {
            Some(code) if souvenir.dedans => {
                (self.chronique).noter_le_travail(Travail::SalleAttendue);
                if !self.revenir_selon(code, souvenir) {
                    self.ui.ajouter_au_toast(PAS_REVENU_SEUL);
                }
            }
            Some(_) => {}
            None => {
                let _ = retenir(&self.disque.canevas, &document, None);
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests;
