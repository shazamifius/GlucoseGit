//! **L'accès du canevas** (fiche 637) : un canevas partagé qu'on administre, une IA qui a déjà son accès, et un relais — celui
//! d'aujourd'hui, ou celui qui sait tenir un registre. De bout en bout, par de vrais WebSockets.

use super::*;
use crate::app::porte_publique::tests::serrer_la_main;
use crate::plateforme::websocket::trames::{self, Decodeur, Trame};
use crate::salle::lien::registre::Fraicheur;
use glucose_core::salle::code::Code;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{mpsc, Weak};
use std::time::{Duration, Instant};

/// **Un relais d'épreuve** : autant de connexions qu'on en ouvre, une salle qui numérote ce qu'elle reçoit, des portes à qui
/// l'épreuve confie des requêtes. Il note tout ce qu'on lui dit.
struct Relais {
    racine: String,
    /// Sa salle sait-elle tenir un registre ?
    registre: bool,
    /// Chaque chemin où l'on s'est relié.
    ouvertures: Mutex<Vec<String>>,
    /// Chaque message reçu, sous le chemin d'où il vient.
    dits: Mutex<Vec<(String, Json)>>,
    /// De quoi parler à la dernière connexion de chaque chemin.
    vers: Mutex<HashMap<String, mpsc::Sender<String>>>,
    gestes: Mutex<Vec<(String, String)>>,
    entrees: Mutex<Vec<(String, String)>>,
}

impl Relais {
    fn ouvrir(registre: bool) -> Arc<Self> {
        let ecoute = TcpListener::bind("127.0.0.1:0").expect("un port local");
        let relais = Arc::new(Self {
            racine: format!("http://{}", ecoute.local_addr().expect("son adresse")),
            registre,
            ouvertures: Mutex::default(),
            dits: Mutex::default(),
            vers: Mutex::default(),
            gestes: Mutex::default(),
            entrees: Mutex::default(),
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
        let (chemin, _) = serrer_la_main(&mut tcp);
        let (vers, a_passer) = mpsc::channel();
        if let Some(relais) = la.upgrade() {
            relais
                .ouvertures
                .lock()
                .expect("libre")
                .push(chemin.clone());
            relais
                .vers
                .lock()
                .expect("libre")
                .insert(chemin.clone(), vers);
        }
        let mut d = Decodeur::d_un_client();
        let mut tampon = [0u8; 65536];
        loop {
            let Some(relais) = la.upgrade() else {
                return;
            };
            let mut partent: Vec<String> = a_passer.try_iter().collect();
            match tcp.read(&mut tampon) {
                Ok(0) => return,
                Ok(n) => d.pousser(&tampon[..n]),
                Err(_) => {}
            }
            while let Ok(Some(trame)) = d.suivante() {
                match trame {
                    Trame::Texte(p) if p == "ping" => partent.push("pong".into()),
                    Trame::Texte(t) => {
                        let m = Json::lire(&t).expect("du JSON");
                        if chemin.starts_with("/s/") {
                            partent.extend(relais.la_salle(&m));
                        }
                        relais.dits.lock().expect("libre").push((chemin.clone(), m));
                    }
                    Trame::Fermeture(_) => return,
                    _ => {}
                }
            }
            for t in partent {
                if tcp
                    .write_all(&trames::ecrire(&Trame::Texte(t), None))
                    .is_err()
                {
                    return;
                }
            }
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
        let numerote = |t: &str, n: usize, (l, o): &(String, String)| {
            format!(r#"{{"t":"{t}","n":{n},"l":"{l}","o":"{o}"}}"#)
        };
        let garder = |ou: &Mutex<Vec<(String, String)>>, t: &str| {
            let mut ici = ou.lock().expect("libre");
            ici.push((texte("l"), texte("o")));
            vec![numerote(t, ici.len(), &ici[ici.len() - 1])]
        };
        match texte("t").as_str() {
            "geste" => garder(&self.gestes, "geste"),
            "registre" => garder(&self.entrees, "registre"),
            "depuis" => {
                let n = self.gestes.lock().expect("libre").len();
                let entrees = self.entrees.lock().expect("libre").len();
                let registre = match self.registre {
                    true => format!(r#","registre":{entrees}"#),
                    false => String::new(),
                };
                vec![format!(
                    r#"{{"t":"a_jour","n":{n},"complet":true,"admin":true,"ia":true,"demandes":0,"efface":true{registre}}}"#
                )]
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
    fn sortes(&self, chemin: &str, debut: &str) -> usize {
        let dits = self.dits.lock().expect("libre");
        let sorte = |m: &Json| {
            m.get("t")
                .and_then(Json::as_str)
                .is_some_and(|t| t.starts_with(debut))
        };
        dits.iter().filter(|(c, m)| c == chemin && sorte(m)).count()
    }
}

/// Un canevas partagé qu'on administre, devant ce relais ; Meta y a sa membrane « m », par la porte de cet appareil.
struct Scene {
    porte: Porte,
    relais: Arc<Relais>,
    code: Code,
}

impl Scene {
    fn ouvrir(d: &Path, registre: bool) -> Self {
        let relais = Relais::ouvrir(registre);
        let mut app = application(d);
        enclos::remplir(&mut app, true);
        app.save_to(d.join("canevas.glucose"));
        app.disque.habiter(d);
        let mut etat = Etat::neuf().expect("un état");
        etat.ouverte = true;
        let tenu = app.disque.ecriture.as_ref().and_then(|e| e.document_tenu());
        let ou = (enclos::T.to_string(), "m".to_string());
        let chez = Chez::neuf(tenu.expect("un numéro"), ou, Vec::new()).expect("du hasard");
        etat.accorder(accord(Droits::Membrane(chez)));
        let mut porte = Porte::devant(app, d, etat, &relais.racine);
        porte.app.partager_ce_canevas();
        let partage = porte.app.lancement.agents.partage.as_ref();
        let code = partage.expect("il est partagé").code.clone();
        Self {
            porte,
            relais,
            code,
        }
    }

    fn salle(&self) -> String {
        format!("/s/{}/salle", self.code.salle())
    }

    fn porte_de_l_appareil(&self) -> String {
        format!("/g/{}/glucose", self.porte.etat().identifiant())
    }

    /// Fait tourner Glucose jusqu'à ce que ce soit vrai.
    fn jusqu_a(&mut self, quoi: &str, vrai: impl Fn(&Self) -> bool) {
        let debut = Instant::now();
        while !vrai(self) {
            assert!(debut.elapsed() < Duration::from_secs(20), "jamais : {quoi}");
            let app = &mut self.porte.app;
            app.suivre_le_canevas_partage();
            app.suivre_les_agents();
            app.suivre_la_porte_publique();
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Meta écrit dans « a », par cette porte ; rend le statut.
    fn meta_ecrit(&mut self, porte: &str) -> f64 {
        let arguments = Json::objet([
            ("id", Json::from("a")),
            ("texte", Json::from(" vu par Meta")),
            ("ajouter", Json::Bool(true)),
        ]);
        let params = Json::objet([
            ("name", Json::from("glucose_ecrire")),
            ("arguments", arguments),
        ]);
        let requete = Json::objet([
            ("n", Json::Nombre(1.0)),
            ("methode", Json::from("POST")),
            ("chemin", Json::from("/mcp")),
            (
                "entetes",
                Json::objet([
                    ("content-type", Json::from("application/json")),
                    ("authorization", Json::from(format!("Bearer {CLE}"))),
                ]),
            ),
            ("corps", Json::from(ligne("tools/call", params))),
        ]);
        let porte = porte.to_string();
        let relais = Arc::clone(&self.relais);
        let vers = relais.vers.lock().expect("libre")[&porte].clone();
        vers.send(requete.ecrire()).expect("la porte est tenue");
        let statut = move || {
            let dits = relais.dits.lock().expect("libre");
            (dits.iter().rev())
                .find_map(|(c, m)| (*c == porte).then(|| m.get("statut")?.as_f64())?)
        };
        self.jusqu_a("une réponse", |_| statut().is_some());
        statut().expect("un statut")
    }

    fn texte_de_a(&self) -> String {
        let a = self.porte.app.store.project.annotation(enclos::T, "a");
        a.and_then(|a| a.own_text()).unwrap_or_default()
    }

    fn fraicheur(&self) -> Option<Fraicheur> {
        let partage = self.porte.app.lancement.agents.partage.as_ref()?;
        Some(partage.lien.registre()?.fraicheur())
    }
}

/// **Devant le relais d'aujourd'hui, rien ne change** (637 § 1) : aucun message du registre, aucune connexion à l'adresse du
/// canevas, aucune question de plus, et l'IA écrit par la porte qu'elle a.
#[test]
fn canevas_638_devant_le_relais_d_aujourd_hui_rien_ne_change() {
    let d = dossier("canevas-638-avant");
    let mut s = Scene::ouvrir(&d, false);
    let (salle, appareil) = (s.salle(), s.porte_de_l_appareil());
    s.jusqu_a("la salle a tout dit", |s| {
        s.fraicheur() == Some(Fraicheur::SansRegistre)
    });
    s.jusqu_a("la porte de l'appareil", |s| {
        s.relais.vers.lock().expect("libre").contains_key(&appareil)
    });
    assert_eq!(s.meta_ecrit(&appareil), 200.0);
    assert!(
        s.texte_de_a().ends_with("vu par Meta"),
        "{}",
        s.texte_de_a()
    );
    // Son geste est arrivé à la salle : elle a eu le temps de tout entendre.
    let partis = s.relais.sortes(&salle, "geste");
    s.jusqu_a("le geste de Meta part", |s| {
        s.relais.sortes(&s.salle(), "geste") >= partis.max(2)
    });
    assert_eq!(s.relais.sortes(&salle, "registre"), 0, "rien du registre");
    let mut ouvertures = s.relais.ouvertures.lock().expect("libre").clone();
    ouvertures.sort();
    assert_eq!(
        ouvertures,
        [appareil, salle],
        "une porte et une salle, une fois chacune"
    );
    assert!(!s
        .porte
        .app
        .ui
        .question
        .as_ref()
        .is_some_and(|(q, _)| q.titre.contains("accès")));
}

/// Le même relais, qui sait tenir un registre : Glucose le lui demande, et l'IA écrit toujours par la porte qu'elle a.
#[test]
fn canevas_638_devant_le_relais_neuf_le_registre_se_lit() {
    let d = dossier("canevas-638-neuf");
    let mut s = Scene::ouvrir(&d, true);
    let (salle, appareil) = (s.salle(), s.porte_de_l_appareil());
    s.jusqu_a("le registre est à jour", |s| {
        s.fraicheur() == Some(Fraicheur::AJour)
    });
    assert_eq!(s.relais.sortes(&salle, "registre_depuis"), 1);
    s.jusqu_a("la porte de l'appareil", |s| {
        s.relais.vers.lock().expect("libre").contains_key(&appareil)
    });
    assert_eq!(s.meta_ecrit(&appareil), 200.0);
}
