//! ACCES-1 à 3 (fiche 559), **à la porte** : ce qu'une IA branchée sur une membrane reçoit, sur les octets
//! mêmes qui sortent de Glucose — la découverte, la liste des outils, les réponses et les refus.

use super::*;
use crate::agents::executer::enclos::tests as enclos;
use crate::agents::executer::enclos::AU_MILIEU;
use crate::agents::publique::accords::{empreinte, Accord, Chez, Duree, Lesquels, Passage};
use crate::agents::publique::http::{traiter, Contexte, Reponse, Requete};
use crate::agents::publique::oauth::Guichet;
use crate::agents::publique::{lien, Adresses};
use crate::agents::Boite;
use crate::app::agents::Agents;
use crate::persist::disque::tests::{application, dossier, image_suivante, rouvrir};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

mod canevas;
mod code;
mod document;
#[cfg(unix)]
mod fermee;
mod marque;
mod petit_ecran;
mod question;
mod refus;
mod sa_membrane;
mod un_document;
mod un_document_au_hasard;

const CLE: &str = "la-cle-de-meta";

/// Un Glucose, sa porte ouverte — le vrai lien, vers un relais qui ne répond pas —, et une IA qui n'y a qu'une
/// membrane.
pub(crate) struct Porte {
    pub(crate) app: GlucoseApp,
    guichet: Arc<Mutex<Guichet>>,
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
        retraits: 0,
    }
}

impl Porte {
    /// Donne à Meta la membrane « m » du document ouvert.
    pub(crate) fn sur_m(app: GlucoseApp, d: &Path) -> Self {
        Self::sur_celle_de(app, d, enclos::T)
    }

    /// La même, « m » étant sur ce tableau.
    fn sur_celle_de(app: GlucoseApp, d: &Path, tableau: &str) -> Self {
        let tenu = app.disque.ecriture.as_ref().expect("un fichier");
        let document = tenu.document_tenu().expect("un numéro");
        let ou = (tableau.to_string(), "m".to_string());
        let mut chez = Chez::neuf(document, ou, Vec::new()).expect("du hasard");
        // La même des deux côtés de « Deux mondes ».
        chez.marque = "k7".into();
        let mut etat = Etat::neuf().expect("un état");
        etat.accorder(accord(Droits::Membrane(chez)));
        Self::avec(app, d, etat)
    }

    fn avec(app: GlucoseApp, d: &Path, etat: Etat) -> Self {
        Self::devant(app, d, etat, "http://127.0.0.1:9")
    }

    /// La même, devant ce relais.
    fn devant(mut app: GlucoseApp, d: &Path, etat: Etat, relais: &str) -> Self {
        app.disque.porte_publique = d.join("porte-publique.json");
        accords::enregistrer(&app.disque.porte_publique, &etat).expect("écrit");
        let boite = Boite::nouvelle(Arc::new(|| {}));
        app.lancement.agents = Agents::avec_la_boite(boite.clone());
        let fichier = app.disque.porte_publique.clone();
        app.lancement.agents.relais = Some(relais.into());
        let lien = lien::lancer(relais, etat, fichier, boite.clone());
        let (guichet, adresses) = (Arc::clone(&lien.guichet), lien.adresses.clone());
        app.lancement.agents.publique = Some(lien);
        Self {
            app,
            boite,
            adresses,
            guichet,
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
            patience: crate::agents::publique::http::ATTENTE_DE_LA_BOUCLE,
            coupee: &Default::default(),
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

    /// L'état de sa porte, tel qu'il est maintenant.
    fn etat(&self) -> Etat {
        self.guichet.lock().expect("le guichet").etat.clone()
    }
}

fn retirer(guichet: &Mutex<Guichet>) {
    let mut g = guichet.lock().expect("le guichet");
    g.retirer("https://meta.ai/mcp")
        .expect("elle avait la porte");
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
            let dit = x.corps.to_lowercase();
            for mot in RESTE {
                assert!(!dit.contains(mot), "{methode} : « {mot} »\n{dit}");
            }
        }
        for pas in 0..40 {
            let nom = h.un(&outils);
            let a = match outils::schema(nom) {
                Some(_) => enclos::arguments(&mut h, nom),
                None => Json::objet([]),
            };
            let avant = plein.app.store.version;
            let seul_avant = seul.app.store.clone();
            let (x, y) = (plein.appeler(nom, &a), seul.appeler(nom, &a));
            let ou = format!("{graine}.{pas} {nom} {}", a.ecrire());
            assert!(!x.contains(enclos::SECRET), "{ou} : le mot caché part\n{x}");
            if x.contains(enclos::PAS_DE_PLACE) && !y.contains(enclos::PAS_DE_PLACE) {
                enclos::revenir_avant(&mut seul.app, seul_avant);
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
        let guichet = Arc::clone(&porte.guichet);
        AU_MILIEU.set(Some(Box::new(move || retirer(&guichet))));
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
    retirer(&porte.guichet);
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

/// **Une photo qu'on ne peut pas lui montrer** : la raison parlerait du fichier et de cet appareil.
#[test]
fn acces_559_une_photo_illisible_se_dit_sans_rien_du_reste() {
    let mut porte = monde(&dossier("acces-559-photo"), true);
    let voir = |id: &str| Json::objet([("id", Json::from(id))]);
    let dit = porte.appeler("glucose_voir", &voir("p"));
    assert!(
        dit.contains("cette photo ne se voit pas pour l'instant"),
        "{dit}"
    );
    let dit = porte.appeler("glucose_voir", &voir("cache-1"));
    assert!(dit.contains("« cache-1 » n'est pas une photo ici"), "{dit}");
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

/// **Qui a écrit, sur les octets qui sortent** : jamais un nom, jamais une date ; ce qu'une autre IA d'internet a
/// écrit se marque.
#[test]
fn acces_559_qui_a_ecrit_se_lit_sans_nom() {
    use glucose_core::store::journal::Main;
    let mut porte = monde(&dossier("acces-559-auteurs"), true);
    let bob = Main::Participant {
        marque: "b0b".into(),
        nom: "Bob".into(),
    };
    let mains = [("b", bob), ("c", Main::Agent("Claude (claude.ai)".into()))];
    for (id, main) in mains {
        porte.app.store.journal.main = main;
        let texte = format!("{id}, récrit.");
        porte.app.store.ecrire_le_texte(enclos::T, id, &texte);
        porte.app.store.journal.main = Main::Humain;
        porte.app.consigner();
    }
    assert!(porte
        .appeler("glucose_poser_texte", &poser("n"))
        .contains("200"));
    porte.app.consigner();
    let lu = porte.appeler("glucose_lire", &Json::objet([]));
    let corps = Json::lire(lu.split_once(' ').expect("un statut").1).expect("du JSON");
    let contenu = corps.get("result").and_then(|r| r.get("content"));
    let texte = contenu
        .and_then(Json::as_liste)
        .and_then(|l| l[0].get("text"));
    let dit = Json::lire(texte.and_then(Json::as_str).expect("un texte")).expect("du JSON");
    let noeuds = dit
        .get("noeuds")
        .and_then(Json::as_liste)
        .expect("des nœuds");
    let de = |id: &str| {
        let n = noeuds
            .iter()
            .find(|n| n.get("id").and_then(Json::as_str) == Some(id));
        let n = n.expect(id);
        let ecrit = n.get("ecrit").map(Json::ecrire).unwrap_or_default();
        (ecrit, n.get("internet").is_some())
    };
    assert_eq!(de("a"), (r#"{"par":["un humain"]}"#.into(), false));
    assert_eq!(de("b"), (r#"{"par":["un humain"]}"#.into(), false));
    let deux = r#"{"par":["un humain","une autre IA"]}"#;
    assert_eq!(de("c"), (deux.into(), true));
    assert_eq!(de("n"), (r#"{"par":["toi"]}"#.into(), false));
    for nom in ["Bob", "laude", "Meta", "\"humain", "2026"] {
        assert!(!lu.contains(nom), "{nom}\n{lu}");
    }
}

/// **Dans le rideau d'une autre personne** (la bêta 32) : elle y lit sa membrane, n'y écrit pas, et n'apprend pas de
/// qui il est. L'utilisateur non plus n'en lit rien à son geste suivant.
#[test]
fn acces_559_le_rideau_d_un_autre_la_refuse_sans_nom() {
    use glucose_core::types::Annotation;
    let d = dossier("acces-559-rideau");
    let (_rose, mut app, t) = crate::app::rideaux::partager_tests::chez_un_invite();
    app.disque.brouillons = d.join("brouillons");
    let ici = app.store.project.boards.iter_mut().find(|b| b.id == t);
    let ici = ici.expect("le rideau de Rose");
    let mut mot = Annotation::text("a", 60.0, 100.0, "Un mot de musique.");
    mot.set_membrane_id(Some("m".into()));
    ici.annotations
        .push(Annotation::membrane("m", 0.0, 0.0, 900.0, 900.0));
    ici.annotations.push(mot);
    app.save_to(d.join("salle.glucose"));
    let mut porte = Porte::sur_celle_de(app, &d, &t);
    let lu = porte.appeler("glucose_lire", &Json::objet([]));
    assert!(lu.contains("Un mot de musique."), "{lu}");
    let avant = porte.app.store.project.boards.clone();
    let retirer = Json::lire(r#"{"ids":["a"]}"#).expect("du JSON");
    for (outil, a) in [
        ("glucose_poser_texte", poser("n")),
        ("glucose_retirer", retirer),
    ] {
        let dit = porte.appeler(outil, &a);
        assert!(
            dit.contains("ce geste n'est pas permis ici") && !dit.contains("Rose"),
            "{outil} : {dit}"
        );
        let reste = &porte.app.store;
        let reste = reste.rideau_refuse.is_some() || reste.rideau_retenu.is_some();
        assert!(!reste, "{outil} : rien ne reste à dire");
    }
    assert_eq!(porte.app.store.project.boards, avant);
}

/// Tape ce code dans la question du code, comme au clavier, et continue.
pub(super) fn taper(app: &mut GlucoseApp, code: &str) {
    question::ecrire(app, code);
    crate::interactions::question::tests::repondre(app, crate::ui::question::Reponse::Oui);
}

/// Le code de la page d'une IA qui vient de demander, s'il est demandé : la question d'accord suit.
fn passer_le_code(app: &mut GlucoseApp) {
    use crate::app::porte_publique::acces::{Etape, Pour};
    let Some((_, crate::ui::question::Suite::AccordPublic(e))) = &app.ui.question else {
        return;
    };
    if let (Etape::Code { .. }, Pour::Demande { code, .. }) = (&e.etape, &e.pour) {
        let code = code.clone();
        taper(app, &code);
    }
}
