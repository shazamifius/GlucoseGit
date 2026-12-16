//! **Le fil relié à la salle** (CLIENT-1, fiche 117) — comme celui de la porte publique
//! (`agents/publique/lien.rs`) : il tient un WebSocket vers le relais, s'y relie encore quand le
//! réseau revient (l'attente double d'une seconde à une minute), et vérifie qu'il vit (`ping`
//! toutes les 20 s, mort sans `pong` en 10).
//!
//! Il parle à la boucle par deux files. **Ce qui part** : chaque lettre, scellée en morceaux, est
//! gardée jusqu'à ce que la salle la rende numérotée — une connexion qui tombe entre l'envoi et le
//! numéro ne la perd pas, elle repart à la suivante. **Ce qui arrive** : il compte les numéros de la
//! salle — une répétition s'ignore, un trou se redemande —, réassemble, ouvre et relit chaque
//! lettre : la boucle ne reçoit que des lettres entières, déjà lues, hors de son image.

pub mod appareils;
mod coupure;

use crate::agents::json::Json;
use crate::agents::publique::lien::EtatDuLien;
use crate::agents::Boite;
use crate::plateforme::hasard;
use crate::plateforme::websocket::{self, Canal};
use glucose_core::salle::code::Code;
use glucose_core::salle::lettre::Lettre;
use glucose_core::salle::morceaux::{self, Reassemblage, MORCEAU};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

pub use appareils::Moi;
use coupure::Coupure;

const PING: Duration = Duration::from_secs(20);
const PONG_MAX: Duration = Duration::from_secs(10);
const PAUSE_MAX: Duration = Duration::from_secs(60);

/// **Ce que la boucle demande au fil.**
pub enum Ordre {
    /// Une lettre écrite (`Lettre::ecrire`), et son nom.
    Lettre { id: String, clair: Vec<u8> },
    /// Un curseur : il ne part que si la salle est à jour, et ne se garde pas.
    Curseur(Vec<u8>),
    /// Un message de l'administrateur à la salle (fermer, expire), tel quel : elle vérifie son grade.
    Admin(String),
}

/// **Ce qui passe** (B1, fiche 117) : les octets d'une photo (`photo`), ou une demande — scellés en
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
    /// **À qui** : le « de » d'une demande ; sans lui, la lettre part à tous (fiche 239).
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
    /// Qui est entré dans la salle, pour son administrateur (fiche 262).
    Appareils(appareils::Liste),
    /// Ce que la salle dit d'elle et de ses accords (fiche 262).
    Salle(appareils::Mot),
    /// La salle a refusé (un code qui ne fait que lire, un message trop gros).
    Refus(String),
    /// Un morceau ou une lettre qui ne se lit pas.
    Illisible(String),
    /// Une lettre d'un schéma plus récent que le nôtre : l'autre appareil a une version de Glucose
    /// plus neuve que celle-ci (BETA6-2). Ce n'est pas un défaut : il faut mettre celui-ci à jour.
    TropRecent(u16),
    /// **Une lettre numérotée qui ne s'appliquera pas** (🐞 133, fiche 366) : refusée (plus neuve)
    /// ou illisible — son numéro, avant l'explication. Le document ne la contient pas.
    Trou(u64),
}

/// **Le fil en marche** : le lâcher l'arrête.
pub struct Lien {
    arret: Arc<AtomicBool>,
    presse: Arc<AtomicBool>,
    ordres: mpsc::Sender<Ordre>,
    passes: mpsc::SyncSender<Passe>,
    nouvelles: mpsc::Receiver<Nouvelle>,
    etat: Arc<Mutex<EtatDuLien>>,
}

impl Drop for Lien {
    fn drop(&mut self) {
        self.arret.store(true, Ordering::Release);
    }
}

impl Lien {
    /// **Éprouver le lien tout de suite** (SYNCHRO-2) : le système rend la main après un sommeil
    /// (Android revient au premier plan), et le lien a pu mourir sans le dire — une connexion à
    /// moitié ouverte ne se révélait qu'au ping suivant (20 s, puis 10 d'attente), et un lien
    /// coupé attendait sa pause (jusqu'à 60 s), pendant qu'il écrivait. Un ping part au prochain
    /// tour ; coupé, l'essai suivant part sans attendre.
    pub fn eprouver(&self) {
        self.presse.store(true, Ordering::Relaxed);
    }

    pub fn envoyer(&self, ordre: Ordre) {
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
        self.presse.load(Ordering::Relaxed)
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
    /// Cet appareil, tel qu'il se présente (fiche 262).
    moi: Moi,
    adresse: String,
    code: Code,
    salle: String,
    cle: [u8; 32],
    /// Le numéro du dernier morceau reçu : tous ceux d'avant sont arrivés, dans l'ordre.
    dernier: u64,
    reassemblage: Reassemblage,
    /// Ce qui passe se réassemble à part : ses morceaux ne sont pas numérotés.
    passes: Reassemblage,
    /// Le numéro depuis lequel on a redemandé après un trou : une fois par position, pas à chaque
    /// morceau qui suit le trou.
    redemande: Option<u64>,
    /// Mes lettres scellées, pas encore revenues numérotées.
    envoyes: VecDeque<(String, Vec<(String, String)>)>,
    ordres: mpsc::Receiver<Ordre>,
    a_passer: mpsc::Receiver<Passe>,
    nouvelles: mpsc::Sender<Nouvelle>,
    boite: Boite,
    /// Éprouver le lien sans attendre ([`Lien::eprouver`]).
    presse: Arc<AtomicBool>,
}

/// **Un lien d'épreuve, relié** : ce que la salle apporte, l'épreuve l'envoie par la file rendue.
#[cfg(test)]
pub fn d_epreuve() -> (Lien, mpsc::Sender<Nouvelle>) {
    let (lien, envoi, _) = a_l_ecoute();
    (lien, envoi)
}

/// **Un lien d'épreuve qui laisse lire ce qu'on lui confie** : la troisième file rend ses ordres.
#[cfg(test)]
pub fn a_l_ecoute() -> (Lien, mpsc::Sender<Nouvelle>, mpsc::Receiver<Ordre>) {
    let (envoi, nouvelles) = mpsc::channel();
    let (ordres, confies) = mpsc::channel();
    let lien = Lien {
        arret: Arc::new(AtomicBool::new(false)),
        presse: Arc::new(AtomicBool::new(false)),
        ordres,
        passes: mpsc::sync_channel(1).0,
        nouvelles,
        etat: Arc::new(Mutex::new(EtatDuLien::Relie)),
    };
    (lien, envoi, confies)
}

/// **Relie ce Glucose à la salle de ce code**, depuis le numéro `depuis` (zéro : depuis la base).
pub fn lancer(racine: &str, code: Code, depuis: u64, boite: Boite, moi: Moi) -> Lien {
    let (lien, mut fil) = relier(racine, code, depuis, boite);
    fil.moi = moi;
    let (arret, etat) = (Arc::clone(&lien.arret), Arc::clone(&lien.etat));
    let _ = std::thread::Builder::new()
        .name("glucose-salle".into())
        .spawn(move || fil.tourner(&arret, &etat));
    lien
}

/// Le lien que garde la boucle, et le fil qui tournera de l'autre côté de ses files.
fn relier(racine: &str, code: Code, depuis: u64, boite: Boite) -> (Lien, Fil) {
    let (ordres, entree) = mpsc::channel();
    let (passes, a_passer) = mpsc::sync_channel(1);
    let (sortie, nouvelles) = mpsc::channel();
    let presse = Arc::new(AtomicBool::new(false));
    let lien = Lien {
        arret: Arc::new(AtomicBool::new(false)),
        presse: Arc::clone(&presse),
        ordres,
        passes,
        nouvelles,
        etat: Arc::new(Mutex::new(EtatDuLien::EnRoute)),
    };
    let fil = Fil {
        adresse: super::adresse(racine, &code.salle()),
        salle: code.salle(),
        cle: code.cle(),
        code,
        moi: Moi::default(),
        dernier: depuis,
        reassemblage: Reassemblage::default(),
        passes: Reassemblage::default(),
        redemande: None,
        envoyes: VecDeque::new(),
        ordres: entree,
        a_passer,
        nouvelles: sortie,
        boite,
        presse,
    };
    (lien, fil)
}

fn message(paires: Vec<(&str, Json)>) -> String {
    Json::objet(paires).ecrire()
}

fn depuis(n: u64) -> String {
    message(vec![
        ("t", Json::texte("depuis")),
        ("n", Json::Nombre(n as f64)),
    ])
}

fn geste(l: &str, o: &str) -> String {
    message(vec![
        ("t", Json::texte("geste")),
        ("l", Json::texte(l)),
        ("o", Json::texte(o)),
    ])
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

    fn tourner(&mut self, arret: &AtomicBool, etat: &Mutex<EtatDuLien>) {
        let mut pause = Duration::from_secs(1);
        let mut coupure = Coupure::default();
        while !arret.load(Ordering::Relaxed) {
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
            match websocket::ouvrir(&self.adresse, &entetes) {
                Ok(canal) => {
                    if let Some(retour) = coupure.relie() {
                        crate::dire!("[Glucose] canevas partagé : {retour}");
                    }
                    self.dire_l_etat(etat, EtatDuLien::Relie);
                    pause = Duration::from_secs(1);
                    let raison = self.servir(canal, arret);
                    crate::dire!("[Glucose] canevas partagé : {raison}");
                    coupure.perdue();
                    self.dire_l_etat(etat, EtatDuLien::Hors(raison));
                }
                Err(e) => {
                    if let Some(echec) = coupure.echec(&e) {
                        crate::dire!("[Glucose] canevas partagé : {echec}");
                    }
                    self.dire_l_etat(etat, EtatDuLien::Hors(e));
                }
            }
            pause = if self.patienter(pause, arret) {
                Duration::from_secs(1)
            } else {
                (pause * 2).min(PAUSE_MAX)
            };
        }
    }

    /// La pause avant l'essai suivant ; rend vrai si on l'a pressée ([`Lien::eprouver`]) : la
    /// série d'échecs repart alors de sa plus courte pause.
    fn patienter(&self, pause: Duration, arret: &AtomicBool) -> bool {
        let debut = Instant::now();
        while debut.elapsed() < pause && !arret.load(Ordering::Relaxed) {
            if self.presse.swap(false, Ordering::Relaxed) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        false
    }

    /// **Une connexion**, jusqu'à ce qu'elle meure ou qu'on quitte ; rend pourquoi.
    fn servir(&mut self, mut canal: Box<dyn Canal>, arret: &AtomicBool) -> String {
        let mut a_jour = false;
        self.redemande = Some(self.dernier);
        if let Err(e) = canal.envoyer(&depuis(self.dernier)) {
            return e;
        }
        let mut dernier_ping = Instant::now();
        let mut pong_attendu: Option<Instant> = None;
        loop {
            if arret.load(Ordering::Acquire) {
                // Ce qu'on a ordonné avant de partir part d'abord : fermer la salle (fiche 255).
                let _ = self.faire_partir(canal.as_mut(), a_jour);
                return "quitté".into();
            }
            if let Err(e) = self.un_tour(canal.as_mut(), a_jour) {
                return e;
            }
            if pong_attendu.is_some_and(|t| t.elapsed() > PONG_MAX) {
                return "la salle ne répond plus".into();
            }
            let presse = self.presse.swap(false, Ordering::Relaxed);
            if pong_attendu.is_none() && (presse || dernier_ping.elapsed() > PING) {
                if let Err(e) = canal.envoyer("ping") {
                    return e;
                }
                dernier_ping = Instant::now();
                pong_attendu = Some(dernier_ping);
            }
            let recu = match canal.recevoir(Duration::from_millis(25)) {
                Ok(Some(m)) if m == "pong" => {
                    pong_attendu = None;
                    Ok(())
                }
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
    /// **Une lettre se garde avant de partir, et une panne n'arrête que l'envoi** (🐞 83, fiche 337) :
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
        self.faire_passer(canal, a_jour)
    }

    /// **Ce qui passe, un par tour** — perdu si la salle n'est pas à jour.
    fn faire_passer(&mut self, canal: &mut dyn Canal, a_jour: bool) -> Result<(), String> {
        let Ok(Passe {
            id,
            clair,
            photo,
            a,
        }) = self.a_passer.try_recv()
        else {
            return Ok(());
        };
        if !a_jour {
            return Ok(());
        }
        let sorte = if photo { "photo" } else { "demande" };
        for (l, o) in self.sceller(&id, &clair)? {
            let mut champs = vec![
                ("t", Json::texte(sorte)),
                ("l", Json::texte(l)),
                ("o", Json::texte(o)),
            ];
            if let Some(a) = &a {
                champs.push(("a", Json::texte(a.clone())));
            }
            canal.envoyer(&message(champs))?;
        }
        Ok(())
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
                    (Some(l), Some(o)) => self.un_morceau(n, l, o, canal, *a_jour),
                    _ => Ok(()),
                }
            }
            Some("a_jour") if m.get("complet").and_then(Json::as_bool) == Some(false) => {
                canal.envoyer(&depuis(self.dernier))
            }
            Some("a_jour") => {
                *a_jour = true;
                self.arrive_a_jour(&m, canal)
            }
            Some("curseur") => {
                let clair =
                    champ("o").and_then(|o| morceaux::ouvrir_curseur(&self.cle, &self.salle, o));
                if let Some(c) = clair {
                    match Lettre::lire(&c) {
                        Ok(l) => self.dire(Nouvelle::Curseur(Box::new(l))),
                        Err(e) => self.dire(lecture_ratee(&c, e.to_string())),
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
                            Err(e) => self.dire(lecture_ratee(&clair, e.to_string())),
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
            Some("refus") => {
                let pourquoi = champ("pourquoi").unwrap_or("refusé").to_string();
                self.dire(Nouvelle::Refus(pourquoi));
                Ok(())
            }
            _ => Ok(()),
        }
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
        self.dire(Nouvelle::AJour(self.dernier));
        Ok(())
    }

    /// **Un morceau numéroté** : dans l'ordre, sans trou ; une lettre entière part à la boucle, lue.
    fn un_morceau(
        &mut self,
        n: u64,
        l: &str,
        o: &str,
        canal: &mut dyn Canal,
        vive: bool,
    ) -> Result<(), String> {
        if n <= self.dernier {
            return Ok(()); // Une répétition.
        }
        if n > self.dernier + 1 {
            // Un trou : redemander depuis le dernier vu ; ce qui suit reviendra dans l'ordre.
            if self.redemande == Some(self.dernier) {
                return Ok(());
            }
            self.redemande = Some(self.dernier);
            return canal.envoyer(&depuis(self.dernier));
        }
        self.dernier = n;
        match self.reassemblage.recevoir(&self.cle, &self.salle, l, o) {
            Err(e) => {
                self.dire(Nouvelle::Trou(n));
                self.dire(Nouvelle::Illisible(e));
            }
            Ok(None) => {}
            Ok(Some((id, clair))) => {
                // Revenue, reconnue par son nom (🐞 83, fiche 337) : celles d'avant, la salle ne
                // les a pas reçues ; le magasin les renvoie lui-même, le fil ne les garde plus.
                if let Some(i) = self.envoyes.iter().position(|(e, _)| *e == id) {
                    self.envoyes.drain(..=i);
                }
                match Lettre::lire(&clair) {
                    Ok(lettre) => self.dire(Nouvelle::Lettre {
                        n,
                        id,
                        lettre: Box::new(lettre),
                        vive,
                    }),
                    Err(e) => {
                        self.dire(Nouvelle::Trou(n));
                        self.dire(lecture_ratee(&clair, e.to_string()));
                    }
                }
            }
        }
        Ok(())
    }
}

/// **Pourquoi une lettre ne se lit pas** : l'autre appareil est plus neuf (son schéma dépasse le
/// nôtre : à lui mettre à jour, jamais à journaliser seul), ou la lettre est abîmée.
fn lecture_ratee(clair: &[u8], erreur: String) -> Nouvelle {
    match Lettre::schema_de(clair) {
        Some(s) if s > glucose_core::persist::DOCUMENT_VERSION => Nouvelle::TropRecent(s),
        _ => Nouvelle::Illisible(erreur),
    }
}

#[cfg(test)]
mod tests;
