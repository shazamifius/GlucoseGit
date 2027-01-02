//! **Le fil relié à la salle** — comme celui de la porte publique
//! (`agents/publique/lien.rs`) : il tient un WebSocket vers le relais, s'y relie encore quand le
//! réseau revient et vérifie qu'il vit, par la même loi ([`websocket::relance`]).
//!
//! Il parle à la boucle par deux files. **Ce qui part** : chaque lettre, scellée en morceaux, est
//! gardée jusqu'à ce que la salle la rende numérotée — une connexion qui tombe entre l'envoi et le
//! numéro ne la perd pas, elle repart à la suivante. **Ce qui arrive** : il compte les numéros de la
//! salle — une répétition s'ignore, un trou se redemande —, réassemble, ouvre et relit chaque
//! lettre : la boucle ne reçoit que des lettres entières, déjà lues, hors de son image.

pub mod appareils;
mod copie;
mod coupure;
pub mod en_route;
mod envoi;
#[cfg(test)]
mod epreuve;
mod miennes;
mod mots;
mod numerotes;
pub mod registre;

use crate::agents::json::Json;
use crate::agents::publique::lien::EtatDuLien;
use crate::agents::Boite;
use crate::memoire::Machine;
use crate::plateforme::hasard;
use crate::plateforme::politique::Sortie;
use crate::plateforme::websocket::relance::{Battement, Relance, Signaux, ECOUTE};
use crate::plateforme::websocket::{self, Canal};
use glucose_core::salle::code::Code;
use glucose_core::salle::lettre::Lettre;
use glucose_core::salle::morceaux::{self, Reassemblage, MORCEAU};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex, OnceLock, PoisonError};

pub use appareils::Moi;
pub use copie::balayer;
use coupure::Coupure;
use en_route::EnRoute;
#[cfg(test)]
pub use epreuve::{a_l_ecoute, d_epreuve};
pub(crate) use mots::dit_refuse;
use mots::{depuis, geste, message};

/// **Ce que la boucle demande au fil.**
pub enum Ordre {
    /// Une lettre écrite (`Lettre::ecrire`), et son nom.
    Lettre { id: String, clair: Vec<u8> },
    /// Un curseur : il ne part que si la salle est à jour, et ne se garde pas.
    Curseur(Vec<u8>),
    /// Un message de l'administrateur à la salle (fermer, expire), tel quel : elle vérifie son grade.
    Admin(String),
    /// Effacer la salle : il part tout de suite, ou jamais.
    Effacer,
}

/// **Ce qui passe** : les octets d'une photo (`photo`), ou une demande — scellés en
/// morceaux comme une lettre, mais ni numérotés ni gardés ; perdus si la salle n'est pas à jour,
/// ils se redemandent au « bonjour » suivant. La salle ne lit pas ce qu'ils portent : la sorte se
/// dit en clair, pour qu'elle refuse les octets d'un lecteur.
///
/// Ils ont **leur propre file, d'une place**, et le fil n'en fait partir qu'un par tour, après
/// les lettres et le curseur : un geste ne fait jamais la queue derrière un lot de photos, et celui
/// qui les envoie attend que la précédente soit partie — la mémoire n'en tient que trois.
pub struct Passe {
    pub id: String,
    pub clair: Vec<u8>,
    pub photo: bool,
    /// **À qui** : le « de » d'une demande ; sans lui, la lettre part à tous.
    pub a: Option<String>,
}

/// **Ce que le fil apporte à la boucle.**
pub enum Nouvelle {
    /// Une lettre entière, lue, à son numéro dans l'ordre de la salle.
    Lettre {
        n: u64,
        id: String,
        lettre: Box<Lettre>,
        /// Venue en direct, la salle à jour : une lettre rejouée ne dit pas que son auteur est là.
        vive: bool,
    },
    Curseur(Box<Lettre>),
    /// Une lettre qui passe — une photo, une demande —, réassemblée, lue.
    /// Avec, s'il y est, l'identifiant du demandeur posé par la salle (« de ») : c'est à lui qu'on répond.
    Passe(Box<Lettre>, Option<String>),
    /// Tout ce que la salle gardait est arrivé ; ce qui suit vient en direct.
    AJour(u64),
    /// Juste avant : elle ne garde que des morceaux de lettres jamais finies, un partage coupé pendant que son document partait (🐞 653).
    RienDEntier,
    /// Qui est entré dans la salle, pour son administrateur.
    Appareils(appareils::Liste),
    /// Ce que la salle dit d'elle et de ses accords.
    Salle(appareils::Mot),
    /// La salle a refusé (un code qui ne fait que lire, un message trop gros).
    Refus(String),
    /// Un morceau ou une lettre qui ne se lit pas.
    Illisible(String),
    /// Une lettre d'un schéma plus récent que le nôtre : l'autre appareil a une version de Glucose
    /// plus neuve que celle-ci (BETA6-2). Ce n'est pas un défaut : il faut mettre celui-ci à jour.
    TropRecent(u16),
    /// Le canevas qu'on attendait prendrait plus de mémoire que cet appareil n'en a de libre (🐞 540).
    PasLaPlace,
    /// **Une lettre numérotée qui ne s'appliquera pas** : refusée (plus neuve)
    /// ou illisible — son numéro, avant l'explication. Le document ne la contient pas.
    Trou(u64),
    /// **La salle n'existe plus** (fiche 503) : son administrateur l'a effacée du relais. Le fil s'arrête.
    Effacee,
    /// On lui a demandé d'effacer, et la connexion est tombée avant sa réponse.
    SansReponse,
}

/// **Le fil en marche** : le lâcher l'arrête.
pub struct Lien {
    signaux: Arc<Signaux>,
    ordres: mpsc::Sender<Ordre>,
    passes: mpsc::SyncSender<Passe>,
    nouvelles: mpsc::Receiver<Nouvelle>,
    etat: Arc<Mutex<EtatDuLien>>,
    marque: Arc<OnceLock<String>>,
    /// Les accès des IA de ce canevas, pour qui l'administre.
    registre: Option<registre::Partage>,
    en_route: EnRoute,
}

impl Drop for Lien {
    fn drop(&mut self) {
        self.signaux.arreter();
    }
}

impl Lien {
    /// **Éprouver le lien tout de suite** (SYNCHRO-2) : le système rend la main après un sommeil
    /// (Android revient au premier plan), et le lien a pu mourir sans le dire — une connexion à
    /// moitié ouverte ne se révélait qu'au ping suivant (20 s, puis 10 d'attente), et un lien
    /// coupé attendait sa pause (jusqu'à 60 s), pendant qu'il écrivait. Un ping part au prochain
    /// tour ; coupé, l'essai suivant part sans attendre.
    pub fn eprouver(&self) {
        self.signaux.presser();
    }

    /// **La marque de mes lettres**, dite une fois, avant la première : la lettre d'un autre qui la porterait ne passe pas pour la
    /// mienne ([`miennes`]).
    pub fn signer(&self, marque: &str) {
        let _ = self.marque.set(marque.to_string());
    }

    pub fn envoyer(&self, ordre: Ordre) {
        if let Ordre::Lettre { id, .. } = &ordre {
            self.en_route.confier(id);
        }
        let _ = self.ordres.send(ordre);
    }

    /// La file de ce qui passe, pour le fil qui attend les octets d'une photo.
    pub fn expediteur(&self) -> mpsc::SyncSender<Passe> {
        self.passes.clone()
    }

    /// Ce qui est arrivé depuis la dernière relève, dans l'ordre.
    pub fn relever(&self) -> Vec<Nouvelle> {
        self.nouvelles.try_iter().collect()
    }

    /// Le lien a-t-il été pressé ([`Lien::eprouver`]), sans que le fil l'ait encore lu ?
    #[cfg(test)]
    pub fn presse(&self) -> bool {
        self.signaux.presse()
    }

    /// L'état qu'un lien d'épreuve ([`d_epreuve`]) dit : le fil n'y tourne pas.
    #[cfg(test)]
    pub fn poser_l_etat(&self, etat: EtatDuLien) {
        *self.etat.lock().unwrap_or_else(PoisonError::into_inner) = etat;
    }

    pub fn etat(&self) -> EtatDuLien {
        self.etat
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// Ce que le fil garde d'une connexion à l'autre.
struct Fil {
    /// Cet appareil, tel qu'il se présente.
    moi: Moi,
    adresse: String,
    code: Code,
    salle: String,
    cle: [u8; 32],
    /// Le numéro du dernier morceau reçu : tous ceux d'avant sont arrivés, dans l'ordre.
    dernier: u64,
    reassemblage: Reassemblage,
    /// Une lettre est venue entière, lisible ou non.
    une_entiere: bool,
    /// **Un canevas jamais ouvert ici n'entre que dans la place libre** (🐞 540) ; lu, il n'a plus de borne.
    attend_une_base: Option<Machine>,
    /// Ce qui passe se réassemble à part : ses morceaux ne sont pas numérotés.
    passes: Reassemblage,
    /// Le numéro depuis lequel on a redemandé après un trou : une fois par position, pas à chaque
    /// morceau qui suit le trou.
    redemande: Option<u64>,
    /// Mes lettres scellées, pas encore revenues numérotées.
    envoyes: VecDeque<(String, Vec<(String, String)>)>,
    /// On a demandé d'effacer : effacée, la salle ferme la connexion, et la suivante le dit.
    arret_demande: bool,
    miennes: miennes::Miennes,
    /// Le dossier des copies, jusqu'à la première connexion.
    copies: Option<PathBuf>,
    copie: copie::EtatDeLaCopie,
    registre: Option<registre::Partage>,
    en_route: EnRoute,
    ordres: mpsc::Receiver<Ordre>,
    a_passer: mpsc::Receiver<Passe>,
    nouvelles: mpsc::Sender<Nouvelle>,
    boite: Boite,
    /// L'arrêt, et l'essai pressé ([`Lien::eprouver`]).
    signaux: Arc<Signaux>,
}

/// **Là où ce qu'on sait d'une salle se garde** ; rien ne se garde sans.
#[derive(Default)]
pub struct Dossiers {
    /// Les copies de ses lettres.
    pub lettres: Option<PathBuf>,
    /// Les accès donnés à ses IA.
    pub registres: Option<PathBuf>,
    /// La mémoire de cet appareil, s'il entre dans ce canevas pour la première fois.
    pub machine: Option<Machine>,
}

/// **Relie ce Glucose à la salle de ce code**, depuis le numéro `depuis` (zéro : depuis la base, ou depuis la copie
/// qu'en gardent les `dossiers`).
pub fn lancer(
    racine: &str,
    code: Code,
    depuis: u64,
    boite: Boite,
    moi: Moi,
    dossiers: Dossiers,
) -> Lien {
    let (mut lien, mut fil) = relier(racine, code, depuis, boite);
    (fil.moi, fil.copies) = (moi, dossiers.lettres);
    fil.attend_une_base = dossiers.machine;
    fil.tenir_le_registre(&mut lien, dossiers.registres.as_deref());
    let etat = Arc::clone(&lien.etat);
    let _ = std::thread::Builder::new()
        .name("glucose-salle".into())
        .spawn(move || {
            fil.tourner(&etat);
            fil.en_route.finir();
        });
    lien
}

/// Le lien que garde la boucle, et le fil qui tournera de l'autre côté de ses files.
fn relier(racine: &str, code: Code, depuis: u64, boite: Boite) -> (Lien, Fil) {
    let (ordres, entree) = mpsc::channel();
    let (passes, a_passer) = mpsc::sync_channel(1);
    let (sortie, nouvelles) = mpsc::channel();
    let signaux = Arc::new(Signaux::default());
    let lien = Lien {
        signaux: Arc::clone(&signaux),
        ordres,
        passes,
        nouvelles,
        etat: Arc::new(Mutex::new(EtatDuLien::EnRoute)),
        marque: Arc::default(),
        registre: None,
        en_route: EnRoute::default(),
    };
    let fil = Fil {
        adresse: super::adresse(racine, &code.salle()),
        salle: code.salle(),
        cle: code.cle(),
        code,
        moi: Moi::default(),
        dernier: depuis,
        reassemblage: Reassemblage::default(),
        une_entiere: depuis > 0,
        attend_une_base: None,
        passes: Reassemblage::default(),
        redemande: None,
        envoyes: VecDeque::new(),
        arret_demande: false,
        miennes: miennes::Miennes::de(Arc::clone(&lien.marque)),
        copies: None,
        copie: Default::default(),
        registre: None,
        en_route: lien.en_route.clone(),
        ordres: entree,
        a_passer,
        nouvelles: sortie,
        boite,
        signaux,
    };
    (lien, fil)
}

impl Fil {
    fn dire(&self, nouvelle: Nouvelle) {
        let _ = self.nouvelles.send(nouvelle);
        self.boite.reveiller();
    }

    fn dire_l_etat(&self, etat: &Mutex<EtatDuLien>, nouveau: EtatDuLien) {
        *etat.lock().unwrap_or_else(PoisonError::into_inner) = nouveau;
        self.boite.reveiller();
    }

    fn tourner(&mut self, etat: &Mutex<EtatDuLien>) {
        let mut relance = Relance::default();
        let mut coupure = Coupure::default();
        self.prendre_la_copie();
        while !self.signaux.arrete() {
            let autorisation = self.code.secret_d_ecriture().map(|s| format!("Bearer {s}"));
            let admin = self.code.secret_d_admin();
            let mut entetes: Vec<(&str, &str)> = autorisation
                .as_deref()
                .map(|a| ("Authorization", a))
                .into_iter()
                .collect();
            entetes.extend(admin.as_deref().map(|a| ("x-glucose-admin", a)));
            let appareil = self.moi.graine.map(|g| self.code.secret_d_appareil(&g));
            entetes.extend(appareil.as_deref().map(|a| ("x-glucose-appareil", a)));
            match websocket::ouvrir(Sortie::Partage, &self.adresse, &entetes) {
                Ok(canal) => {
                    if let Some(retour) = coupure.relie() {
                        crate::dire!("[Glucose] canevas partagé : {retour}");
                    }
                    self.dire_l_etat(etat, EtatDuLien::Relie);
                    relance.relie();
                    // Effacée, elle n'aurait pas rouvert.
                    self.dire_l_arret_sans_reponse();
                    let raison = self.servir(canal);
                    crate::dire!("[Glucose] canevas partagé : {raison}");
                    coupure.perdue();
                    self.registre_hors_ligne();
                    self.dire_l_etat(etat, EtatDuLien::Hors(raison));
                }
                Err(e) if mots::dit_effacee(&e) => {
                    self.jeter_la_copie();
                    self.oublier_le_registre();
                    return self.dire(Nouvelle::Effacee);
                }
                Err(e) => {
                    if dit_refuse(&e) {
                        self.jeter_la_copie();
                    }
                    self.dire_l_arret_sans_reponse();
                    if let Some(echec) = coupure.echec(&e) {
                        crate::dire!("[Glucose] canevas partagé : {echec}");
                    }
                    self.dire_l_etat(etat, EtatDuLien::Hors(e));
                }
            }
            relance.patienter(&self.signaux);
        }
    }

    /// **Une connexion**, jusqu'à ce qu'elle meure ou qu'on quitte ; rend pourquoi.
    fn servir(&mut self, mut canal: Box<dyn Canal>) -> String {
        let mut a_jour = false;
        let ici = self.depuis_ou_demander();
        self.redemande = Some(ici);
        if let Err(e) = canal.envoyer(&depuis(ici)) {
            return e;
        }
        let mut pouls = Battement::default();
        loop {
            if self.signaux.arrete() {
                self.partir(canal.as_mut(), a_jour);
                return "quitté".into();
            }
            if let Err(e) = self.un_tour(canal.as_mut(), a_jour) {
                return e;
            }
            let presse = self.signaux.prendre_la_presse();
            if let Err(e) = pouls.battre(canal.as_mut(), presse, "le partage ne répond plus") {
                return e;
            }
            let recu = match canal.recevoir(ECOUTE) {
                Ok(Some(m)) if pouls.pong(&m) => Ok(()),
                Ok(Some(m)) => self.recevoir(&m, canal.as_mut(), &mut a_jour),
                Ok(None) => Ok(()),
                Err(e) => Err(e),
            };
            if let Err(e) = recu {
                return e;
            }
        }
    }

    /// **Les ordres de la boucle** : chaque lettre scellée, gardée jusqu'à son retour — envoyée tout
    /// de suite si la salle est à jour, sinon à son « à jour ».
    ///
    /// **Une lettre se garde avant de partir, et une panne n'arrête que l'envoi** :
    /// la connexion qui tombait au milieu d'un lot jetait la lettre qu'on envoyait et tout ce qui la
    /// suivait. Le magasin, lui, les attendait encore : la première perdue restait pour toujours en
    /// tête de ses gestes en attente, et plus aucun de ses gestes revenus ne se reconnaissait.
    fn faire_partir(&mut self, canal: &mut dyn Canal, a_jour: bool) -> Result<(), String> {
        let ordres: Vec<Ordre> = self.ordres.try_iter().collect();
        let mut panne: Option<String> = None;
        for ordre in ordres {
            let envoi = match ordre {
                Ordre::Lettre { id, clair } => {
                    let parts = self.sceller(&id, &clair)?;
                    self.envoyes.push_back((id, parts));
                    let gardee = self.envoyes.back().map_or(&[][..], |(_, p)| &p[..]);
                    a_jour.then(|| gardee.iter().map(|(l, o)| geste(l, o)).collect())
                }
                Ordre::Curseur(clair) => a_jour
                    .then(|| {
                        let o = morceaux::sceller_curseur(
                            &self.cle,
                            &self.salle,
                            &clair,
                            hasard::octets()?,
                        );
                        Ok::<_, String>(vec![message(vec![
                            ("t", Json::texte("curseur")),
                            ("o", Json::texte(o)),
                        ])])
                    })
                    .transpose()?,
                Ordre::Admin(texte) => Some(vec![texte]),
                Ordre::Effacer => self.demander_d_effacer(a_jour),
            };
            // Après une panne, le reste du lot se garde sans partir : les lettres repartiront au
            // prochain « à jour », le curseur et l'ordre de l'administrateur se redisent.
            for texte in envoi.into_iter().flatten() {
                if panne.is_none() {
                    panne = canal.envoyer(&texte).err();
                }
            }
        }
        panne.map_or(Ok(()), Err)
    }

    /// **Ce qui part à chaque tour** : les lettres et le curseur d'abord, puis une seule chose qui
    /// passe.
    fn un_tour(&mut self, canal: &mut dyn Canal, a_jour: bool) -> Result<(), String> {
        self.faire_partir(canal, a_jour)?;
        self.faire_partir_le_registre(canal)?;
        self.faire_passer(canal, a_jour)
    }

    /// Une lettre en morceaux scellés, chacun sous un nonce neuf du hasard du système.
    fn sceller(&self, id: &str, clair: &[u8]) -> Result<Vec<(String, String)>, String> {
        let k = clair.len().div_ceil(MORCEAU).max(1);
        let nonces: Vec<[u8; 12]> = (0..k).map(|_| hasard::octets()).collect::<Result<_, _>>()?;
        let mut tires = nonces.into_iter();
        // Autant de nonces que de morceaux, tirés d'avance : le défaut n'est jamais pris.
        let mut nonce = || tires.next().unwrap_or_default();
        Ok(morceaux::sceller(
            &self.cle,
            &self.salle,
            id,
            clair,
            &mut nonce,
        ))
    }

    /// **Un message de la salle.**
    fn recevoir(
        &mut self,
        texte: &str,
        canal: &mut dyn Canal,
        a_jour: &mut bool,
    ) -> Result<(), String> {
        let Ok(m) = Json::lire(texte) else {
            return Ok(());
        };
        let champ = |c: &str| m.get(c).and_then(Json::as_str);
        match champ("t") {
            Some("geste") => {
                let n = m.get("n").and_then(Json::as_f64).map_or(0, |n| n as u64);
                match (champ("l"), champ("o")) {
                    (Some(l), Some(o)) => {
                        if !self.verifier_la_copie(Some((n, l, o)))? {
                            return Ok(());
                        }
                        self.un_morceau(n, l, o, canal, *a_jour)
                    }
                    _ => Ok(()),
                }
            }
            Some("a_jour") => {
                self.verifier_la_copie(None)?;
                self.la_salle_a_tout_dit(&m, canal, a_jour)
            }
            Some("curseur") => {
                let clair =
                    champ("o").and_then(|o| morceaux::ouvrir_curseur(&self.cle, &self.salle, o));
                if let Some(c) = clair {
                    match Lettre::lire(&c) {
                        Ok(l) => self.dire(Nouvelle::Curseur(Box::new(l))),
                        Err(e) => self.dire(numerotes::lecture_ratee(&c, e.to_string())),
                    }
                }
                Ok(())
            }
            Some("photo" | "demande") => {
                if let (Some(l), Some(o)) = (champ("l"), champ("o")) {
                    match self.passes.recevoir(&self.cle, &self.salle, l, o) {
                        Ok(Some((_, clair))) => match Lettre::lire(&clair) {
                            Ok(lettre) => self.dire(Nouvelle::Passe(
                                Box::new(lettre),
                                champ("de").map(str::to_string),
                            )),
                            Err(e) => self.dire(numerotes::lecture_ratee(&clair, e.to_string())),
                        },
                        Ok(None) => {}
                        Err(e) => self.dire(Nouvelle::Illisible(e)),
                    }
                }
                Ok(())
            }
            Some("qui") => {
                if let Some(liste) = appareils::lire(&m, &self.cle, &self.salle) {
                    self.dire(Nouvelle::Appareils(liste));
                }
                Ok(())
            }
            Some("ia" | "ia_demandee") => {
                if let Some(mot) = appareils::mot(&m) {
                    self.dire(Nouvelle::Salle(mot));
                }
                Ok(())
            }
            Some(sorte @ ("registre" | "registre_fini")) => self.sur_le_registre(sorte, &m, canal),
            Some("refus") => {
                let pourquoi = champ("pourquoi").unwrap_or("refusé").to_string();
                self.dire(Nouvelle::Refus(pourquoi));
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// « À jour » : la salle a tout dit, ou n'a donné qu'une part, et la suite se demande.
    fn la_salle_a_tout_dit(
        &mut self,
        m: &Json,
        canal: &mut dyn Canal,
        a_jour: &mut bool,
    ) -> Result<(), String> {
        if m.get("complet").and_then(Json::as_bool) == Some(false) {
            return canal.envoyer(&depuis(self.dernier));
        }
        *a_jour = true;
        self.arrive_a_jour(m, canal)
    }

    /// **Tout ce que la salle gardait est là** : ce qu'elle dit d'elle, son nom à soi, et les
    /// lettres en attente.
    fn arrive_a_jour(&mut self, m: &Json, canal: &mut dyn Canal) -> Result<(), String> {
        if let Some(mot) = appareils::mot(m) {
            self.dire(Nouvelle::Salle(mot));
        }
        if self.moi.graine.is_some() {
            let nonce = hasard::octets()?;
            canal.envoyer(&appareils::dire_moi(
                &self.moi,
                &self.cle,
                &self.salle,
                nonce,
            ))?;
        }
        for (l, o) in self.envoyes.iter().flat_map(|(_, parts)| parts) {
            canal.envoyer(&geste(l, o))?;
        }
        if self.dernier > 0 && !self.une_entiere {
            self.dire(Nouvelle::RienDEntier);
        }
        self.dire(Nouvelle::AJour(self.dernier));
        self.sur_le_registre("a_jour", m, canal)
    }
}

#[cfg(test)]
mod tests;
