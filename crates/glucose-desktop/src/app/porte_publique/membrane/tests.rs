//! ACCES-1 à 3 (fiche 559), **à la porte** : ce qu'une IA branchée sur une membrane reçoit, sur les octets
//! mêmes qui sortent de Glucose — la découverte, la liste des outils, les réponses et les refus.

use super::*;
use crate::agents::executer::enclos::tests as enclos;
use crate::agents::executer::enclos::AU_MILIEU;
use crate::agents::publique::accords::{empreinte, Accord, Chez, Duree, Passage};
use crate::agents::publique::http::{traiter, Contexte, Reponse, Requete};
use crate::agents::publique::oauth::Guichet;
use crate::agents::publique::Adresses;
use crate::agents::Boite;
use crate::app::agents::Agents;
use crate::persist::disque::tests::{application, dossier, image_suivante, rouvrir};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

mod document;

const CLE: &str = "la-cle-de-meta";

/// Un Glucose, sa porte, et une IA qui n'y a qu'une membrane.
pub(crate) struct Porte {
    pub(crate) app: GlucoseApp,
    guichet: Mutex<Guichet>,
    boite: Boite,
    adresses: Adresses,
}

fn accord(droits: Droits) -> Accord {
    Accord {
        client_id: "https://meta.ai/mcp".into(),
        nom: "Meta".into(),
        hote: "meta.ai".into(),
        droits,
        empreinte: empreinte(CLE),
        depuis: 1_800_000_000,
        duree: Duree::JusquAuRetrait,
        servi: Passage::Jamais,
    }
}

impl Porte {
    /// Donne à Meta la membrane « m » du document ouvert.
    pub(crate) fn sur_m(app: GlucoseApp, d: &Path) -> Self {
        let tenu = app.disque.ecriture.as_ref().expect("un fichier");
        let document = tenu.document_tenu().expect("un numéro");
        let ou = (enclos::T.to_string(), "m".to_string());
        let mut chez = Chez::neuf(document, ou, Vec::new()).expect("du hasard");
        // La même des deux côtés de « Deux mondes ».
        chez.acces.marque = "k7".into();
        let mut etat = Etat::neuf().expect("un état");
        etat.accorder(accord(Droits::Membrane(chez)));
        Self::avec(app, d, etat)
    }

    fn avec(mut app: GlucoseApp, d: &Path, etat: Etat) -> Self {
        app.disque.porte_publique = d.join("porte-publique.json");
        accords::enregistrer(&app.disque.porte_publique, &etat).expect("écrit");
        let boite = Boite::nouvelle(Arc::new(|| {}));
        app.lancement.agents = Agents::avec_la_boite(boite.clone());
        Self {
            app,
            boite,
            adresses: Adresses::nouvelles("https://relais.exemple", &etat.identifiant()),
            guichet: Mutex::new(Guichet::nouveau(etat)),
        }
    }

    /// Une requête, et la réponse telle qu'elle part : la boucle de Glucose tourne en attendant.
    fn demander(&mut self, corps: &str) -> Reponse {
        let entetes = vec![("authorization".to_string(), format!("Bearer {CLE}"))];
        let requete = Requete {
            n: 1.0,
            methode: "POST".into(),
            chemin: "/mcp".into(),
            entetes,
            corps: corps.into(),
        };
        let fichier = self.app.disque.porte_publique.clone();
        let contexte = Contexte {
            adresses: &self.adresses,
            guichet: &self.guichet,
            fichier: &fichier,
            boite: &self.boite,
            chercher: &|_| Err("introuvable".into()),
            maintenant: 1_800_000_000,
        };
        let boite = &self.boite;
        let app = &mut self.app;
        std::thread::scope(|s| {
            let fil = s.spawn(move || {
                let c = Contexte {
                    chercher: &|_| Err("introuvable".into()),
                    ..contexte
                };
                traiter(&requete, &c)
            });
            while !fil.is_finished() {
                app.suivre_les_agents();
                std::thread::yield_now();
            }
            let _ = boite;
            fil.join().expect("une réponse")
        })
    }

    pub(crate) fn appeler(&mut self, outil: &str, arguments: &Json) -> String {
        let params = Json::objet([
            ("name", Json::from(outil)),
            ("arguments", arguments.clone()),
        ]);
        let rep = self.demander(&ligne("tools/call", params));
        format!("{} {}", rep.statut, rep.corps)
    }

    fn retirer(&self) {
        retirer_a(&self.guichet, &self.app.disque.porte_publique);
    }
}

fn retirer_a(guichet: &Mutex<Guichet>, fichier: &Path) {
    let mut g = guichet.lock().unwrap();
    g.retirer("https://meta.ai/mcp")
        .expect("elle avait la porte");
    accords::enregistrer(fichier, &g.etat).expect("écrit");
}

/// Une ligne de l'époque ancienne : elle ne demande pas d'en-têtes.
fn ligne(methode: &str, params: Json) -> String {
    Json::objet([
        ("jsonrpc", Json::from("2.0")),
        ("id", Json::Nombre(1.0)),
        ("method", Json::from(methode)),
        ("params", params),
    ])
    .ecrire()
}

/// Le document de « Deux mondes », dans un vrai fichier.
fn monde(d: &Path, autour: bool) -> Porte {
    let d = d.join(if autour { "plein" } else { "seul" });
    std::fs::create_dir_all(&d).expect("un dossier");
    let mut app = application(&d);
    app.save_to(d.join(if autour {
        "xylophone.glucose"
    } else {
        "a.glucose"
    }));
    enclos::remplir(&mut app, autour);
    image_suivante(&mut app);
    Porte::sur_m(app, &d)
}

/// Ce qu'une réponse dirait du reste.
const RESTE: [&str; 8] = [
    "onglet",
    "dossier",
    "tableau",
    "fichier",
    "document",
    "histoire",
    "partag",
    "ordinateur",
];

/// **Deux mondes, sur les octets qui sortent** : avec et sans tout ce qui l'entoure, la même découverte, la
/// même liste, les mêmes réponses et les mêmes refus ; aucun ne parle du reste.
#[test]
fn acces_559_deux_mondes_a_la_porte() {
    let d = dossier("acces-559-mondes");
    // Les siens reviennent deux fois : ce sont eux qui écrivent.
    let siens = outils::noms().filter(|n| outils::enclos::permis(n));
    let outils: Vec<&str> = (outils::noms().chain(siens))
        .chain(["glucose_rien"])
        .collect();
    let (mut faits, mut refus) = (0, 0);
    for graine in 0..12u64 {
        let mut h = enclos::Hasard(0x9E37_79B9_7F4A_7C15 ^ (graine * 104_729 + 3));
        let (mut plein, mut seul) = (monde(&d, true), monde(&d, false));
        for methode in ["initialize", "tools/list", "ping", "resources/list"] {
            let corps = ligne(methode, Json::objet([]));
            let (x, y) = (plein.demander(&corps), seul.demander(&corps));
            assert_eq!((x.statut, &x.corps), (y.statut, &y.corps), "{methode}");
        }
        for pas in 0..40 {
            let nom = h.un(&outils);
            let a = match outils::schema(nom) {
                Some(_) => enclos::arguments(&mut h, nom),
                None => Json::objet([]),
            };
            let avant = plein.app.store.version;
            let (x, y) = (plein.appeler(nom, &a), seul.appeler(nom, &a));
            let ou = format!("{graine}.{pas} {nom} {}", a.ecrire());
            assert!(!x.contains(enclos::SECRET), "{ou} : le mot caché part\n{x}");
            if x.contains(enclos::PAS_DE_PLACE) && !y.contains(enclos::PAS_DE_PLACE) {
                assert!(seul.app.store.undo(), "{ou}");
                continue;
            }
            assert_eq!(x, y, "{ou}");
            faits += usize::from(plein.app.store.version != avant);
            refus += usize::from(x.contains(r#""isError":true"#) || x.contains(r#""error""#));
            // L'appel a pu donner lui-même un de ces mots : la réponse le cite.
            let dit = x.replace(nom, "").to_lowercase();
            let cite = a.ecrire().to_lowercase();
            for mot in RESTE.iter().filter(|m| !cite.contains(*m)) {
                assert!(!dit.contains(mot), "{ou} : « {mot} »\n{x}");
            }
        }
    }
    assert!(
        faits > 60 && refus > 60,
        "l'essai essaie : {faits}, {refus}"
    );
}

/// Un texte de sa membrane, à poser et à lire.
fn poser(id: &str) -> Json {
    Json::lire(&format!(r#"{{"id":"{id}","texte":"Fait."}}"#)).expect("du JSON")
}

/// **Retiré pendant l'appel** (ACCES-2) : rien ne s'écrit, et une lecture déjà prête ne part pas.
#[test]
fn acces_559_retire_pendant_l_appel_rien_ne_s_ecrit_et_rien_ne_part() {
    let d = dossier("acces-559-retire");
    let lire = Json::lire(r#"{"ids":["a"]}"#).expect("du JSON");
    for (outil, a) in [("glucose_poser_texte", poser("n")), ("glucose_lire", lire)] {
        let mut porte = monde(&d, true);
        let avant = porte.app.store.project.boards.clone();
        // L'outil a fini ; le juge n'a pas encore écrit.
        let fichier = porte.app.disque.porte_publique.clone();
        AU_MILIEU.set(Some(Box::new(move || {
            let mut etat = accords::charger(&fichier).expect("lu");
            etat.retirer("https://meta.ai/mcp").expect("là");
            accords::enregistrer(&fichier, &etat).expect("écrit");
        })));
        let dit = porte.appeler(outil, &a);
        assert!(dit.contains(RETIRE) && !dit.contains("musique"), "{dit}");
        assert_eq!(porte.app.store.project.boards, avant, "{outil}");
    }
    // La réponse est prête, et n'est pas encore partie.
    let porte = &mut monde(&d, true);
    let params = r#"{"name":"glucose_lire","arguments":{"ids":["a"]}}"#;
    let corps = ligne("tools/call", Json::lire(params).expect("du JSON"));
    let prete = porte.demander(&corps);
    assert!(
        prete.corps.contains("Un mot de musique."),
        "{}",
        prete.corps
    );
    let partie = prete.clone().laisser_partir(&porte.guichet);
    assert_eq!(partie, prete, "tant qu'elle a l'accès, elle part");
    porte.retirer();
    let partie = prete.laisser_partir(&porte.guichet);
    assert_eq!(partie.statut, 401);
    assert!(!partie.corps.contains("musique"), "{}", partie.corps);
}

/// **Sa membrane supprimée ferme l'accès**, et ne l'élargit jamais au tableau ; `Ctrl+Z` la rend, il revient.
#[test]
fn acces_559_la_membrane_supprimee_ferme_l_acces() {
    let mut porte = monde(&dossier("acces-559-supprimee"), true);
    let tout = Json::lire(r#"{"niveau":"complet"}"#).expect("du JSON");
    let ouvert = porte.appeler("glucose_lire", &tout);
    assert!(ouvert.contains("Un mot de musique."), "{ouvert}");
    porte.app.store.remove_annotations(enclos::T, &["m"]);
    let avant = porte.app.store.project.boards.clone();
    for (outil, a) in [
        ("glucose_lire", tout.clone()),
        ("glucose_poser_texte", poser("n")),
        (
            "glucose_voir",
            Json::lire(r#"{"id":"p"}"#).expect("du JSON"),
        ),
    ] {
        let dit = porte.appeler(outil, &a);
        assert!(dit.contains("ta membrane n'est plus là"), "{outil} : {dit}");
    }
    assert_eq!(porte.app.store.project.boards, avant);
    assert!(porte.app.store.undo());
    assert_eq!(porte.appeler("glucose_lire", &tout), ouvert, "il revient");
}

/// **Un canevas où il ne fait que regarder** : elle y lit sa membrane, n'y écrit pas, et n'apprend pas qu'il
/// est partagé.
#[test]
fn acces_559_en_lecture_seule_elle_lit_et_n_ecrit_pas() {
    let mut porte = monde(&dossier("acces-559-lecteur"), true);
    assert!(porte.app.store.rejoindre("b0b", false, 1));
    let avant = porte.app.store.project.boards.clone();
    let dit = porte.appeler("glucose_poser_texte", &poser("n"));
    assert!(dit.contains(FERME), "{dit}");
    assert_eq!(porte.app.store.project.boards, avant);
    let dit = porte.appeler("glucose_lire", &Json::objet([]));
    assert!(dit.contains("Un mot de musique."), "{dit}");
}
