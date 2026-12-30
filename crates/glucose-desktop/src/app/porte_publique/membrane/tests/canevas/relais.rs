//! **Un relais d'épreuve** : autant de connexions qu'on en ouvre, une salle qui numérote ce qu'elle reçoit, des portes à qui
//! l'épreuve confie des requêtes. Il note tout ce qu'on lui dit. Qui répond à une porte s'y décide comme dans le vrai
//! (`outils/porte/src/reserve.js`).

use crate::agents::json::Json;
use crate::app::porte_publique::tests::{accepter, entete};
use crate::plateforme::websocket::trames::{self, Decodeur, Trame};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, Weak};
use std::time::Duration;

/// Ce que ce relais sait faire.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Sait {
    /// Celui d'aujourd'hui.
    CommeAvant,
    /// Sa salle tient un registre ; ses portes ne disent pas qui répond.
    LeRegistre,
    Tout,
}

enum Vers {
    Texte(String),
    Fermer(u16),
    /// Le réseau tombe : aucun mot.
    Couper,
}

/// Une connexion.
struct Prise {
    chemin: String,
    /// Le secret d'appareil présenté ; vide : il ne se nomme pas.
    appareil: String,
    sert: bool,
    /// Elle ne compte plus : rendue, remplacée, ou fermée.
    partie: bool,
    vers: mpsc::Sender<Vers>,
}

pub(super) struct Relais {
    pub racine: String,
    sait: Sait,
    /// Chaque connexion ouverte, dans l'ordre.
    prises: Mutex<Vec<Prise>>,
    /// L'appareil à qui chaque porte reste.
    servait: Mutex<Vec<(String, String)>>,
    /// Chaque message reçu, sous le chemin d'où il vient.
    pub dits: Mutex<Vec<(String, Json)>>,
    gestes: Mutex<Vec<(String, String)>>,
    entrees: Mutex<Vec<(String, String)>>,
    /// La salle retient les gestes qu'on lui envoie, et n'en rend rien.
    pub muette: AtomicBool,
    retenus: Mutex<Vec<(String, String)>>,
    /// La salle ne laisse plus entrer personne.
    pub salle_fermee: AtomicBool,
    /// Le relais d'avant a été remis : sa salle ne parle plus de registre.
    pub remis_en_arriere: AtomicBool,
    /// Ces appareils sont éteints : aucune de leurs portes ne se relie.
    eteints: Mutex<Vec<String>>,
}

impl Relais {
    pub fn ouvrir(sait: Sait) -> Arc<Self> {
        let ecoute = TcpListener::bind("127.0.0.1:0").expect("un port local");
        let relais = Arc::new(Self {
            racine: format!("http://{}", ecoute.local_addr().expect("son adresse")),
            sait,
            prises: Mutex::default(),
            servait: Mutex::default(),
            dits: Mutex::default(),
            gestes: Mutex::default(),
            entrees: Mutex::default(),
            muette: AtomicBool::default(),
            retenus: Mutex::default(),
            salle_fermee: AtomicBool::default(),
            remis_en_arriere: AtomicBool::default(),
            eteints: Mutex::default(),
        });
        // Il s'arrête avec l'épreuve : le fil ne le tient pas.
        let la: Weak<Self> = Arc::downgrade(&relais);
        ecoute.set_nonblocking(true).expect("une écoute");
        std::thread::spawn(move || {
            while let Some(relais) = la.upgrade() {
                match ecoute.accept() {
                    Ok((tcp, _)) => {
                        let la = la.clone();
                        std::thread::spawn(move || Self::tenir(&la, tcp));
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(5)),
                }
                drop(relais);
            }
        });
        relais
    }

    /// Une connexion, jusqu'à ce que l'un des deux s'en aille.
    fn tenir(la: &Weak<Self>, mut tcp: TcpStream) {
        tcp.set_nonblocking(false).expect("une connexion");
        let demande = accepter(&mut tcp);
        let (chemin, a_passer, rang) = {
            let Some(relais) = la.upgrade() else { return };
            let chemin = demande.split(' ').nth(1).unwrap_or_default().to_string();
            if chemin.starts_with("/s/") && relais.salle_fermee.load(Ordering::SeqCst) {
                return;
            }
            let (vers, a_passer) = mpsc::channel();
            let appareil = entete(&demande, "x-glucose-appareil: ");
            if relais.eteints.lock().expect("libre").contains(&appareil) {
                return;
            }
            let rang = relais.accueillir(&chemin, appareil, vers);
            (chemin, a_passer, rang)
        };
        Self::parler(la, &mut tcp, (&chemin, rang), &a_passer);
        if let Some(relais) = la.upgrade() {
            let mut prises = relais.prises.lock().expect("libre");
            (prises[rang].sert, prises[rang].partie) = (false, true);
            relais.dire_qui_repond(&prises, &chemin);
        }
    }

    fn parler(
        la: &Weak<Self>,
        tcp: &mut TcpStream,
        (chemin, rang): (&str, usize),
        a_passer: &mpsc::Receiver<Vers>,
    ) {
        let mut d = Decodeur::d_un_client();
        let mut tampon = [0u8; 65536];
        loop {
            let Some(relais) = la.upgrade() else { return };
            let mut partent: Vec<Trame> = Vec::new();
            for v in a_passer.try_iter() {
                match v {
                    Vers::Texte(t) => partent.push(Trame::Texte(t)),
                    Vers::Fermer(code) => partent.push(Trame::Fermeture(Some(code))),
                    Vers::Couper => return,
                }
            }
            match tcp.read(&mut tampon) {
                Ok(0) => return,
                Ok(n) => d.pousser(&tampon[..n]),
                Err(_) => {}
            }
            while let Ok(Some(trame)) = d.suivante() {
                match trame {
                    Trame::Texte(p) if p == "ping" => partent.push(Trame::Texte("pong".into())),
                    Trame::Texte(t) => {
                        let m = Json::lire(&t).expect("du JSON");
                        relais
                            .dits
                            .lock()
                            .expect("libre")
                            .push((chemin.into(), m.clone()));
                        match chemin.starts_with("/s/") {
                            true => {
                                partent.extend(relais.la_salle(&m).into_iter().map(Trame::Texte))
                            }
                            false => relais.changer_de_main(rang, &m),
                        }
                    }
                    Trame::Fermeture(_) => return,
                    _ => {}
                }
            }
            for t in partent {
                if tcp.write_all(&trames::ecrire(&t, None)).is_err() {
                    return;
                }
            }
        }
    }

    /// Une connexion arrive : celles qu'elle ferme, et si elle répond.
    fn accueillir(&self, chemin: &str, appareil: String, vers: mpsc::Sender<Vers>) -> usize {
        let mut prises = self.prises.lock().expect("libre");
        let mut sert = true;
        if chemin.starts_with("/g/") {
            let nomme = self.sait == Sait::Tout && !appareil.is_empty();
            for p in prises
                .iter_mut()
                .filter(|p| p.chemin == chemin && !p.partie)
            {
                if !nomme || p.appareil == appareil || p.appareil.is_empty() {
                    (p.sert, p.partie) = (false, true);
                    let _ = p.vers.send(Vers::Fermer(4000));
                }
            }
            let mut servait = self.servait.lock().expect("libre");
            let a_qui = servait.iter().find(|(c, _)| c == chemin);
            sert = !nomme || a_qui.is_none_or(|(_, qui)| *qui == appareil);
            if sert && nomme {
                servait.retain(|(c, _)| c != chemin);
                servait.push((chemin.into(), appareil.clone()));
            }
        }
        prises.push(Prise {
            chemin: chemin.into(),
            appareil,
            sert,
            partie: false,
            vers,
        });
        self.dire_qui_repond(&prises, chemin);
        prises.len() - 1
    }

    /// La porte rendue passe à celui qui attend depuis le plus longtemps ; prise, à qui la prend.
    fn changer_de_main(&self, rang: usize, m: &Json) {
        let rend = match m.get("t").and_then(Json::as_str) {
            Some("rendre") => true,
            Some("prendre") => false,
            _ => return,
        };
        let mut prises = self.prises.lock().expect("libre");
        if rend && !prises[rang].sert {
            return;
        }
        prises[rang].partie = rend;
        let chemin = prises[rang].chemin.clone();
        let siennes = prises.iter_mut().filter(|p| p.chemin == chemin);
        siennes.for_each(|p| p.sert = false);
        let mut attendent = prises.iter_mut().enumerate();
        let suivante = attendent
            .find(|(i, p)| p.chemin == chemin && !p.partie && (rend || *i == rang))
            .map(|(_, p)| p);
        let mut servait = self.servait.lock().expect("libre");
        servait.retain(|(c, _)| *c != chemin);
        if let Some(p) = suivante {
            p.sert = true;
            servait.push((chemin.clone(), p.appareil.clone()));
        }
        self.dire_qui_repond(&prises, &chemin);
    }

    fn dire_qui_repond(&self, prises: &[Prise], chemin: &str) {
        if self.sait != Sait::Tout || !chemin.starts_with("/g/") {
            return;
        }
        let siennes = || prises.iter().filter(|p| p.chemin == chemin && !p.partie);
        let present = siennes().any(|p| p.sert);
        for p in siennes().filter(|p| !p.appareil.is_empty()) {
            let dit = format!(r#"{{"t":"porte","sert":{},"present":{present}}}"#, p.sert);
            let _ = p.vers.send(Vers::Texte(dit));
        }
    }

    /// Ce qu'elle garde va, numéroté, à chacun de ceux qui y sont.
    fn garder(&self, ou: &Mutex<Vec<(String, String)>>, t: &str, scelle: (String, String)) {
        let mut ici = ou.lock().expect("libre");
        ici.push(scelle);
        let dit = numerote(t, ici.len(), &ici[ici.len() - 1]);
        for p in self.prises.lock().expect("libre").iter() {
            if p.chemin.starts_with("/s/") && !p.partie {
                let _ = p.vers.send(Vers::Texte(dit.clone()));
            }
        }
    }

    /// La salle muette parle de nouveau, et rend d'abord ce qu'elle retenait.
    pub fn parler_de_nouveau(&self) {
        self.muette.store(false, Ordering::SeqCst);
        for scelle in std::mem::take(&mut *self.retenus.lock().expect("libre")) {
            self.garder(&self.gestes, "geste", scelle);
        }
    }

    /// Ce que la salle répond.
    fn la_salle(&self, m: &Json) -> Vec<String> {
        let texte = |c: &str| {
            m.get(c)
                .and_then(Json::as_str)
                .unwrap_or_default()
                .to_string()
        };
        match texte("t").as_str() {
            "geste" if self.muette.load(Ordering::SeqCst) => {
                let mut retenus = self.retenus.lock().expect("libre");
                retenus.push((texte("l"), texte("o")));
                Vec::new()
            }
            "geste" => {
                self.garder(&self.gestes, "geste", (texte("l"), texte("o")));
                Vec::new()
            }
            "registre" => {
                self.garder(&self.entrees, "registre", (texte("l"), texte("o")));
                Vec::new()
            }
            "depuis" => {
                let depuis = m.get("n").and_then(Json::as_f64).unwrap_or_default() as usize;
                let gestes = self.gestes.lock().expect("libre");
                let entrees = self.entrees.lock().expect("libre").len();
                let avant = self.remis_en_arriere.load(Ordering::SeqCst);
                let registre = match self.sait == Sait::CommeAvant || avant {
                    true => String::new(),
                    false => format!(r#","registre":{entrees}"#),
                };
                let mut dits: Vec<String> = (gestes.iter().enumerate().skip(depuis))
                    .map(|(i, g)| numerote("geste", i + 1, g))
                    .collect();
                dits.push(format!(
                    r#"{{"t":"a_jour","n":{},"complet":true,"admin":true,"ia":true,"demandes":0,"efface":true{registre}}}"#,
                    gestes.len()
                ));
                dits
            }
            "registre_depuis" => {
                let entrees = self.entrees.lock().expect("libre");
                let mut dits: Vec<String> = (entrees.iter().enumerate())
                    .map(|(i, e)| numerote("registre", i + 1, e))
                    .collect();
                dits.push(format!(
                    r#"{{"t":"registre_fini","n":{},"complet":true}}"#,
                    entrees.len()
                ));
                dits
            }
            _ => Vec::new(),
        }
    }

    /// Les messages reçus de ce chemin dont la sorte commence ainsi.
    pub fn sortes(&self, chemin: &str, debut: &str) -> usize {
        let dits = self.dits.lock().expect("libre");
        let sorte = |m: &Json| {
            m.get("t")
                .and_then(Json::as_str)
                .is_some_and(|t| t.starts_with(debut))
        };
        dits.iter().filter(|(c, m)| c == chemin && sorte(m)).count()
    }

    /// Combien de fois l'on s'est relié à ce chemin.
    pub fn ouvertures(&self, chemin: &str) -> usize {
        let prises = self.prises.lock().expect("libre");
        prises.iter().filter(|p| p.chemin == chemin).count()
    }

    /// Chaque chemin où l'on s'est relié, dans l'ordre.
    pub fn chemins(&self) -> Vec<String> {
        let prises = self.prises.lock().expect("libre");
        prises.iter().map(|p| p.chemin.clone()).collect()
    }

    /// Quelqu'un répond-il à cette porte ?
    pub fn repond(&self, chemin: &str) -> bool {
        let prises = self.prises.lock().expect("libre");
        prises.iter().any(|p| p.chemin == chemin && p.sert)
    }

    fn a_celles_de(&self, chemin: &str, seulement_qui_sert: bool, vers: impl Fn() -> Vers) {
        let prises = self.prises.lock().expect("libre");
        for p in prises.iter().filter(|p| p.chemin == chemin && !p.partie) {
            if p.sert || !seulement_qui_sert {
                let _ = p.vers.send(vers());
            }
        }
    }

    /// Passe une requête à celui qui répond.
    pub fn passer(&self, chemin: &str, requete: &str) {
        self.a_celles_de(chemin, true, || Vers::Texte(requete.into()));
    }

    pub fn fermer(&self, chemin: &str, code: u16) {
        self.a_celles_de(chemin, false, || Vers::Fermer(code));
    }

    /// L'appareil qui répond s'éteint net, pour de bon.
    pub fn eteindre_qui_sert(&self, chemin: &str) {
        let prises = self.prises.lock().expect("libre");
        let elle = prises.iter().find(|p| p.chemin == chemin && p.sert);
        let elle = elle.expect("quelqu'un répond");
        self.eteints
            .lock()
            .expect("libre")
            .push(elle.appareil.clone());
        let _ = elle.vers.send(Vers::Couper);
    }

    pub fn couper(&self, chemin: &str) {
        self.a_celles_de(chemin, false, || Vers::Couper);
    }
}

/// Un morceau que la salle a numéroté.
fn numerote(t: &str, n: usize, (l, o): &(String, String)) -> String {
    format!(r#"{{"t":"{t}","n":{n},"l":"{l}","o":"{o}"}}"#)
}
