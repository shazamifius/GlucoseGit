//! **PUBLIQUE-1, de bout en bout** dans le vrai Glucose sans fenêtre : un faux relais sur cette
//! machine, « Collaborer », la porte ouverte, une IA qui s'inscrit et demande la porte, la
//! question avec son code, la clé, puis un geste signé de son nom — et la porte retirée, fermée.

use super::acces::{EnCours, Etape, Pour};
use super::tout::{question_tout_le_document, Ici};
use crate::agents::json::Json;
use crate::agents::publique::accords::{self, Duree, Etat};
use crate::agents::publique::http::{formulaire, pourcent};
use crate::agents::publique::lien::EtatDuLien;
use crate::agents::publique::oauth::Client;
use crate::agents::Boite;
use crate::app::agents::Agents;
use crate::app::GlucoseApp;
use crate::interactions::question::tests::repondre;
use crate::plateforme::websocket::trames::{self, Decodeur, Trame};
use crate::ui::question::{Famille, Reponse, Suite};
use glucose_core::encodage::base64_adresse;
use glucose_core::hash::sha256;
use glucose_core::store::journal::Main;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};
use winit::keyboard::Key;

pub(super) const RETOUR: &str = "https://claude.ai/api/mcp/auth_callback";
pub(super) const VERIFICATEUR: &str = "un-verificateur-pkce-de-plus-de-quarante-trois-signes-ici";

/// **Un faux relais** : il prend le WebSocket de Glucose, répond `pong` à `ping`, passe à Glucose
/// les requêtes que l'épreuve lui confie et rend ses réponses — et dit ce qu'il a vu.
struct FauxRelais {
    racine: String,
    requetes: mpsc::Sender<String>,
    reponses: mpsc::Receiver<String>,
    /// Ce que Glucose a présenté à l'ouverture : le chemin, puis le secret.
    ouverture: mpsc::Receiver<(String, String)>,
    /// Glucose a dit au revoir.
    fermeture: mpsc::Receiver<()>,
}

fn faux_relais() -> FauxRelais {
    faux_relais_sur(TcpListener::bind("127.0.0.1:0").expect("un port local"))
}

/// Le faux relais sur cette écoute : Glucose peut s'y présenter avant qu'il réponde.
fn faux_relais_sur(ecoute: TcpListener) -> FauxRelais {
    let racine = format!("http://{}", ecoute.local_addr().expect("son adresse"));
    let (requetes, a_passer) = mpsc::channel::<String>();
    let (rendre, reponses) = mpsc::channel();
    let (dire_l_ouverture, ouverture) = mpsc::channel();
    let (dire_la_fermeture, fermeture) = mpsc::channel();
    std::thread::spawn(move || {
        let (mut tcp, _) = ecoute.accept().expect("Glucose se relie");
        let _ = dire_l_ouverture.send(serrer_la_main(&mut tcp));
        let mut d = Decodeur::d_un_client();
        let mut tampon = [0u8; 65536];
        loop {
            loop {
                match a_passer.try_recv() {
                    Ok(r) => tcp
                        .write_all(&trames::ecrire(&Trame::Texte(r), None))
                        .expect("passer"),
                    Err(mpsc::TryRecvError::Empty) => break,
                    // L'épreuve a lâché son relais : il raccroche (🐞 143).
                    Err(mpsc::TryRecvError::Disconnected) => return,
                }
            }
            match tcp.read(&mut tampon) {
                Ok(0) => return,
                Ok(n) => d.pousser(&tampon[..n]),
                Err(_) => {}
            }
            while let Ok(Some(t)) = d.suivante() {
                match t {
                    Trame::Texte(p) if p == "ping" => {
                        tcp.write_all(&trames::ecrire(&Trame::Texte("pong".into()), None))
                            .ok();
                    }
                    Trame::Texte(r) => {
                        let _ = rendre.send(r);
                    }
                    Trame::Fermeture(_) => {
                        let _ = dire_la_fermeture.send(());
                        return;
                    }
                    _ => {}
                }
            }
        }
    });
    FauxRelais {
        racine,
        requetes,
        reponses,
        ouverture,
        fermeture,
    }
}

/// Accepte ce WebSocket ; rend le chemin demandé, et le secret présenté.
fn serrer_la_main(tcp: &mut TcpStream) -> (String, String) {
    let demande = accepter(tcp);
    let chemin = demande.split(' ').nth(1).unwrap_or_default().to_string();
    (chemin, entete(&demande, "Authorization: Bearer "))
}

/// La valeur de cet en-tête, vide s'il n'y est pas.
pub(super) fn entete(demande: &str, nom: &str) -> String {
    let lignes = demande.lines().find_map(|l| l.strip_prefix(nom));
    lignes.unwrap_or_default().trim().to_string()
}

/// Accepte ce WebSocket ; rend la demande telle qu'elle est venue.
pub(super) fn accepter(tcp: &mut TcpStream) -> String {
    let mut lus = Vec::new();
    let mut octet = [0u8; 1];
    while !lus.ends_with(b"\r\n\r\n") {
        tcp.read_exact(&mut octet).expect("en-têtes");
        lus.push(octet[0]);
    }
    let demande = String::from_utf8_lossy(&lus).into_owned();
    let reponse = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Accept: {}\r\n\r\n",
        trames::acceptation(&entete(&demande, "Sec-WebSocket-Key: "))
    );
    tcp.write_all(reponse.as_bytes()).expect("ouverture");
    tcp.set_read_timeout(Some(Duration::from_millis(10))).ok();
    demande
}

impl FauxRelais {
    /// **Passe une requête à Glucose**, et fait tourner sa boucle jusqu'à la réponse — un appel
    /// d'outil l'attend.
    fn passer(
        &self,
        app: &mut GlucoseApp,
        (methode, chemin): (&str, &str),
        cle: Option<&str>,
        corps: &str,
    ) -> (u16, Json) {
        let mut entetes = vec![("content-type", Json::from("application/json"))];
        let porteur = cle.map(|c| format!("Bearer {c}"));
        if let Some(p) = &porteur {
            entetes.push(("authorization", Json::from(p.as_str())));
        }
        let requete = Json::objet([
            ("n", Json::Nombre(1.0)),
            ("methode", Json::from(methode)),
            ("chemin", Json::from(chemin)),
            ("entetes", Json::objet(entetes)),
            ("corps", Json::from(corps)),
        ]);
        self.requetes.send(requete.ecrire()).expect("le relais vit");
        let debut = Instant::now();
        loop {
            app.suivre_les_agents();
            app.suivre_la_porte_publique();
            if let Ok(r) = self.reponses.try_recv() {
                let r = Json::lire(&r).expect("une réponse en JSON");
                let statut = r.get("statut").and_then(Json::as_f64).expect("un statut") as u16;
                let corps = r.get("corps").and_then(Json::as_str).unwrap_or_default();
                return (statut, Json::lire(corps).unwrap_or(Json::Nul));
            }
            assert!(
                debut.elapsed() < Duration::from_secs(10),
                "Glucose ne répond pas à {chemin}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn texte_de_la_question(app: &GlucoseApp) -> String {
    app.ui
        .question
        .as_ref()
        .map(|(q, _)| q.texte.clone())
        .unwrap_or_default()
}

fn attendre_le_lien(app: &GlucoseApp) {
    let debut = Instant::now();
    while app.lancement.agents.publique.as_ref().map(|l| l.etat()) != Some(EtatDuLien::Relie) {
        assert!(
            debut.elapsed() < Duration::from_secs(10),
            "le lien ne se relie pas"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn mcp(id: u32, outil: &str, arguments: &str) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"{outil}","arguments":{arguments},"_meta":{{"io.modelcontextprotocol/protocolVersion":"2026-07-28"}}}}}}"#
    )
}

/// Une requête moderne porte ses en-têtes ; le faux relais ne les passe pas : la voie ancienne
/// (sans `_meta`) suffit à l'épreuve.
fn mcp_ancien(id: u32, outil: &str, arguments: &str) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"{outil}","arguments":{arguments}}}}}"#
    )
}

#[test]
fn publique_1_une_ia_du_nuage_entre_par_le_clic_de_l_utilisateur_signe_puis_sort() {
    let relais = faux_relais();
    let dossier = std::env::temp_dir().join(format!("glucose-publique-1-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dossier);
    std::fs::create_dir_all(&dossier).expect("un dossier");
    let mut app = GlucoseApp::new();
    app.disque.porte_publique = dossier.join(accords::FICHIER);
    app.lancement.agents = Agents::avec_la_boite(Boite::nouvelle(Arc::new(|| {})));
    app.lancement.agents.relais = Some(relais.racine.clone());

    // « Collaborer » : fermée, puis ouverte — l'adresse se montre, le bouton s'allume.
    app.montrer_la_porte_publique();
    assert!(texte_de_la_question(&app).starts_with("Fermé."));
    repondre(&mut app, Reponse::Oui);
    assert!(app.ui.porte_ouverte);
    let barre = crate::ui::layout_topbar(1920.0, &app.ui, &app.renderer.typography, 0);
    let collaborer = barre
        .buttons
        .iter()
        .find(|b| b.action == crate::ui::UiAction::ToggleCollab);
    assert!(collaborer.is_some_and(|b| b.active), "Collaborer s'allume");
    let etat = Etat::lire(&std::fs::read_to_string(&app.disque.porte_publique).expect("écrit"))
        .expect("lisible");
    assert!(etat.ouverte);
    let adresse = format!("{}/g/{}/mcp", relais.racine, etat.identifiant());
    assert!(
        texte_de_la_question(&app).contains(&adresse),
        "{}",
        texte_de_la_question(&app)
    );
    repondre(&mut app, Reponse::Annuler);

    // Glucose se relie lui-même, et prouve son identifiant par son secret.
    let (chemin, secret) = relais
        .ouverture
        .recv_timeout(Duration::from_secs(10))
        .expect("relié");
    assert_eq!(chemin, format!("/g/{}/glucose", etat.identifiant()));
    assert_eq!(secret, etat.secret_texte());
    attendre_le_lien(&app);

    // Une IA s'inscrit, demande la porte : la question montre son nom, d'où elle vient, le code.
    let inscription = format!(r#"{{"client_name":"Claude","redirect_uris":["{RETOUR}"]}}"#);
    let (s, j) = relais.passer(&mut app, ("POST", "/register"), None, &inscription);
    assert_eq!(s, 201);
    let client_id = j
        .get("client_id")
        .and_then(Json::as_str)
        .expect("inscrite")
        .to_string();
    let defi = base64_adresse(&sha256(VERIFICATEUR.as_bytes()));
    let params = Json::objet([
        ("response_type", Json::from("code")),
        ("client_id", Json::from(client_id.as_str())),
        ("redirect_uri", Json::from(RETOUR)),
        ("code_challenge", Json::from(defi)),
        ("code_challenge_method", Json::from("S256")),
        ("state", Json::from("s1")),
    ]);
    let (s, d) = relais.passer(
        &mut app,
        ("POST", "/authorize/demande"),
        None,
        &params.ecrire(),
    );
    assert_eq!(s, 200, "{d:?}");
    let code_affiche = d
        .get("code")
        .and_then(Json::as_str)
        .expect("un code")
        .to_string();
    let demande = d
        .get("demande")
        .and_then(Json::as_str)
        .expect("demande")
        .to_string();
    app.suivre_la_porte_publique();
    crate::interactions::question::tests::entree_n_y_fait_rien(&mut app);
    let Some((q, Suite::AccordPublic(_))) = &app.ui.question else {
        panic!("la question d'accord");
    };
    assert!(
        q.texte.contains("dit s'appeler « Claude »") && q.texte.contains("ira à claude.ai"),
        "{}",
        q.texte
    );
    // Le code de sa page se tape, et Glucose ne le montre pas (CODE-TAPE-1).
    assert_eq!(q.titre, "Une IA demande un accès");
    for c in code_affiche.chars().map(String::from) {
        app.touche_de_la_question(&Key::Character(c.as_str().into()), true, Some(&c));
    }
    repondre(&mut app, Reponse::Oui);
    let q = &app.ui.question.as_ref().expect("la question d'accord").0;
    let choix: Vec<&str> = q.choix.iter().map(|(dit, _)| dit.as_str()).collect();
    assert_eq!(
        choix,
        [
            "Où elle écrit",
            "Jusqu'à quand",
            "Autoriser : choisis d'abord où elle écrit",
            "Tout le document…",
            "Refuser"
        ]
    );
    // Tous les documents, comme avant les membranes : lire et écrire, jusqu'à ce qu'on la retire.
    for touche in [
        Reponse::Choix(3),
        Reponse::Choix(9),
        Reponse::Choix(8),
        Reponse::Choix(2),
        Reponse::Oui,
    ] {
        repondre(&mut app, touche);
    }

    // La page reçoit le code d'autorisation ; l'IA l'échange contre sa clé.
    let attente = Json::objet([("demande", Json::from(demande))]).ecrire();
    let (_, e) = relais.passer(&mut app, ("POST", "/authorize/attente"), None, &attente);
    let redirection = e
        .get("redirection")
        .and_then(Json::as_str)
        .expect("accordée")
        .to_string();
    let code = formulaire(redirection.split_once('?').expect("paramètres").1)
        .into_iter()
        .find(|(k, _)| k == "code")
        .expect("un code")
        .1;
    let echange = format!(
        "grant_type=authorization_code&code={}&redirect_uri={}&client_id={}&code_verifier={}",
        pourcent(&code),
        pourcent(RETOUR),
        pourcent(&client_id),
        VERIFICATEUR
    );
    let (s, t) = relais.passer(&mut app, ("POST", "/token"), None, &echange);
    assert_eq!(s, 200, "{t:?}");
    let cle = t
        .get("access_token")
        .and_then(Json::as_str)
        .expect("une clé")
        .to_string();

    // Son geste : posé, signé « Claude (claude.ai) », et le témoin le dit.
    let pose = mcp_ancien(
        1,
        "glucose_poser_texte",
        r#"{"id":"du-nuage","texte":"Bonjour depuis le nuage"}"#,
    );
    let (s, r) = relais.passer(&mut app, ("POST", "/mcp"), Some(&cle), &pose);
    assert_eq!(s, 200, "{r:?}");
    let b = app.store.project.active_board_id.clone();
    assert!(app.store.project.annotation(&b, "du-nuage").is_some());
    let mains: Vec<Main> = app
        .store
        .journal
        .prendre_les_ecrits_signes()
        .into_iter()
        .map(|e| e.main)
        .collect();
    assert_eq!(mains, [Main::Agent("Claude (claude.ai)".into())]);
    assert_eq!(
        app.ui.toast_message(),
        Some("claude.ai travaille dans ton document")
    );

    // Elle ne lit pas les fichiers de cet ordinateur : une vraie image, qu'un agent d'ici poserait.
    let image = dossier.join("capture.png");
    image::RgbaImage::from_pixel(4, 4, image::Rgba([200, 30, 30, 255]))
        .save(&image)
        .expect("une image");
    let arguments = Json::objet([
        ("id", Json::from("page-du-nuage")),
        ("adresse", Json::from("https://exemple.org")),
        ("capture", Json::from(image.display().to_string())),
    ]);
    let capture = mcp_ancien(2, "glucose_poser_page", &arguments.ecrire());
    let photos = |app: &GlucoseApp| app.store.active_board().map_or(0, |t| t.images.len());
    let avant = photos(&app);
    let (_, r) = relais.passer(&mut app, ("POST", "/mcp"), Some(&cle), &capture);
    let resultat = r.get("result").expect("un résultat");
    assert_eq!(resultat.get("isError"), Some(&Json::Bool(true)), "{r:?}");
    assert_eq!(photos(&app), avant, "aucune photo posée");
    // Ni les domaines de tes autres fichiers : celui d'un fichier voisin ne se nomme pas.
    let mut voisin = GlucoseApp::new();
    let pose = r#"{"id":"v","texte":"voisin","domaines":[{"nouveau":"secret-du-voisin"}]}"#;
    voisin
        .executer_pour_un_agent("glucose_poser_texte", &Json::lire(pose).expect("JSON"))
        .expect("posé chez le voisin");
    let recense = glucose_core::recensement::recenser(
        "/home/quelqu-un/voisin.glucose",
        &voisin.store.project,
    );
    app.disque.recenseur.etat.poser(recense);
    let lire = mcp_ancien(5, "glucose_lire", r#"{"domaine":"absent"}"#);
    let (_, r) = relais.passer(&mut app, ("POST", "/mcp"), Some(&cle), &lire);
    let dit = r.ecrire();
    assert!(dit.contains("absent"), "{dit}");
    // Et lire le document ne dit pas où il vit sur le disque — ni par son fichier, ni par son
    // identité, qui est son chemin quand il vient d'un fichier (fiche 122) ; elle reste la même
    // d'une lecture à l'autre, pour que l'IA reconnaisse ce qu'elle a déjà vu.
    app.store.identite = "/home/quelqu-un/Téléchargements/ses réponses.glucose".into();
    let lu = |app: &mut GlucoseApp, relais: &FauxRelais, id| {
        let (_, r) = relais.passer(
            app,
            ("POST", "/mcp"),
            Some(&cle),
            &mcp_ancien(id, "glucose_lire", "{}"),
        );
        r.ecrire()
    };
    let (une, deux) = (lu(&mut app, &relais, 6), lu(&mut app, &relais, 7));
    assert!(
        une.contains(r#"\"fichier\":\"le document ouvert\""#),
        "{une}"
    );
    assert!(
        !une.contains("quelqu-un") && !une.contains("réponses"),
        "{une}"
    );
    assert!(une.contains(r#"\"document\":\"doc-"#), "{une}");
    assert_eq!(
        une.replace("\"id\":6", "\"id\":7"),
        deux,
        "la même identité"
    );
    assert!(
        !dit.contains("secret-du-voisin") && !dit.contains("quelqu-un"),
        "{dit}"
    );
    // Une requête moderne sans ses en-têtes est refusée, sans rien poser.
    let (s, _) = relais.passer(
        &mut app,
        ("POST", "/mcp"),
        Some(&cle),
        &mcp(3, "glucose_lire", "{}"),
    );
    assert_eq!(s, 400);

    // Retirée : sa clé ne vaut plus rien, et le fichier ne la connaît plus.
    // Par la page « Les accès à ce document » de Collaborer (🐞 4) : la liste dit qui l'a, son
    // bouton la retire, et la page se rouvre sans elle.
    app.montrer_collaborer();
    repondre(&mut app, Reponse::Choix(23));
    let acces = texte_de_la_question(&app);
    let dit =
        "• Claude (claude.ai) : lire et écrire dans tous tes documents, jusqu'à ce que tu la retires";
    assert!(acces.contains(dit), "{acces}");
    let visites: Vec<String> = (app.ui.question.iter())
        .flat_map(|(q, _)| q.precisions.iter().map(|(_, p)| p.texte.clone()))
        .collect();
    assert_eq!(visites, ["vue aujourd'hui"]);
    let boutons: Vec<String> = app
        .ui
        .question
        .as_ref()
        .map(|(q, _)| q.choix.iter().map(|(l, _)| l.clone()).collect())
        .unwrap_or_default();
    assert!(
        boutons.iter().any(|l| l.starts_with("Retirer Claude")),
        "{boutons:?}"
    );
    repondre(&mut app, Reponse::De(Famille::IaARetirer, 0));
    assert!(texte_de_la_question(&app).contains("Les IA qui ont un accès : aucune"));
    let (s, _) = relais.passer(
        &mut app,
        ("POST", "/mcp"),
        Some(&cle),
        &mcp_ancien(4, "glucose_lire", "{}"),
    );
    assert_eq!(s, 401);
    let relu = Etat::lire(&std::fs::read_to_string(&app.disque.porte_publique).expect("écrit"))
        .expect("lisible");
    assert!(relu.accords.is_empty());

    // Fermée : le lien dit au revoir, le bouton s'éteint, le fichier garde la porte fermée.
    app.montrer_la_porte_publique();
    repondre(&mut app, Reponse::Choix(2));
    assert!(!app.ui.porte_ouverte);
    relais
        .fermeture
        .recv_timeout(Duration::from_secs(10))
        .expect("le lien s'est fermé");
    let relu = Etat::lire(&std::fs::read_to_string(&app.disque.porte_publique).expect("écrit"))
        .expect("lisible");
    assert!(!relu.ouverte);
    assert_eq!(
        relu.secret, etat.secret,
        "le secret, donc l'adresse, ne change pas"
    );
    let _ = std::fs::remove_dir_all(&dossier);
}

/// **TEMOIN-2 — le témoin dit où l'IA travaille** : dans l'onglet qu'il regarde, « ton
/// canevas » ; dans un autre, son nom — c'est ce qui manquait le 19/11, quand Claude.ai a tout
/// posé dans « Textes optimisés » pendant qu'il regardait le premier onglet. Le même onglet,
/// sans silence, ne se redit pas ; un changement d'onglet, si.
#[test]
fn test_temoin_2_le_temoin_dit_l_onglet_ou_l_ia_travaille() {
    let mut app = GlucoseApp::new();
    let regarde = app.store.project.active_board_id.clone();
    let (autre, _) = app
        .store
        .ouvrir_un_tableau_pour_un_agent("Textes optimisés")
        .expect("un onglet");
    let ia = "Claude (claude.ai)";
    app.temoigner(ia, &regarde);
    assert_eq!(
        app.ui.toast_message(),
        Some("claude.ai travaille dans ton document")
    );
    app.temoigner(ia, &autre);
    let ailleurs = "claude.ai travaille dans l'onglet « Textes optimisés »";
    assert_eq!(app.ui.toast_message(), Some(ailleurs));
    app.ui.current_toast = None;
    app.temoigner(ia, &autre);
    assert_eq!(
        app.ui.toast_message(),
        None,
        "le même onglet, sans silence, se redit"
    );
    app.temoigner(ia, &regarde);
    assert_eq!(
        app.ui.toast_message(),
        Some("claude.ai travaille dans ton document")
    );
}

/// **Le témoin ne répète pas ce qu'une IA dit d'elle-même** : son nom peut être une phrase, ou l'adresse d'une
/// autre. Il dit l'adresse que Glucose a vérifiée, dans l'onglet regardé comme dans un autre.
#[test]
fn test_temoin_3_le_temoin_ne_dit_que_l_adresse_verifiee() {
    let mut app = GlucoseApp::new();
    let regarde = app.store.project.active_board_id.clone();
    let (autre, _) = (app.store.ouvrir_un_tableau_pour_un_agent("Notes")).expect("un onglet");
    for nom in ["Meta Autoriser tout le document", "Claude (claude.ai)"] {
        let ia = glucose_core::store::journal::signer_d_internet(nom, "pirate.example");
        app.temoigner(&ia, &regarde);
        let ici = "pirate.example travaille dans ton document";
        assert_eq!(app.ui.toast_message(), Some(ici));
        app.temoigner(&ia, &autre);
        let ailleurs = "pirate.example travaille dans l'onglet « Notes »";
        assert_eq!(app.ui.toast_message(), Some(ailleurs));
    }
}

/// **L'adresse dit de quel appareil elle est** (fiche 122 § 6) : le 21/11, son Mistral frappait
/// à la porte d'un autre de ses Glucose, éteint. La porte ouverte nomme donc ce Glucose, du nom
/// que ses collaborateurs lui voient.
#[test]
fn publique_122_l_adresse_nomme_son_appareil() {
    use crate::app::collaborer::identite::{Identite, FICHIER};
    let relais = faux_relais();
    let dossier = std::env::temp_dir().join(format!("glucose-publique-122-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dossier);
    std::fs::create_dir_all(&dossier).expect("un dossier");
    let mut app = GlucoseApp::new();
    app.disque.porte_publique = dossier.join(accords::FICHIER);
    app.disque.identite = dossier.join(FICHIER);
    let moi = Identite {
        nom: "Héron Cuivré".into(),
        couleur: 1,
        choisie: true,
    };
    moi.garder(&app.disque.identite);
    app.lancement.agents = Agents::avec_la_boite(Boite::nouvelle(Arc::new(|| {})));
    app.lancement.agents.relais = Some(relais.racine.clone());
    app.montrer_la_porte_publique();
    repondre(&mut app, Reponse::Oui);
    let texte = texte_de_la_question(&app);
    assert!(
        texte.contains("L'adresse de ce Glucose, « Héron Cuivré » :"),
        "{texte}"
    );
    repondre(&mut app, Reponse::Annuler);
    let _ = std::fs::remove_dir_all(&dossier);
}

/// **🐞 143** (fiche 379) : le dialogue de la porte, resté ouvert, dit le lien d'à présent. La
/// porte s'ouvre avant que le relais réponde : « elle se relie… » ; le lien se fait : « reliée »,
/// sans fermer le dialogue ; le relais raccroche : il ne dit plus « reliée ».
#[test]
fn test_143_le_dialogue_de_la_porte_dit_le_lien_d_a_present() {
    let ecoute = TcpListener::bind("127.0.0.1:0").expect("un port local");
    let racine = format!("http://{}", ecoute.local_addr().expect("son adresse"));
    let dossier = std::env::temp_dir().join(format!("glucose-143-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dossier);
    std::fs::create_dir_all(&dossier).expect("un dossier");
    let mut app = GlucoseApp::new();
    app.disque.porte_publique = dossier.join(accords::FICHIER);
    app.lancement.agents = Agents::avec_la_boite(Boite::nouvelle(Arc::new(|| {})));
    app.lancement.agents.relais = Some(racine);
    app.montrer_la_porte_publique();
    repondre(&mut app, Reponse::Oui);
    assert!(texte_de_la_question(&app).starts_with("Ouverte ; elle se relie…"));

    let relais = faux_relais_sur(ecoute);
    attendre_le_lien(&app);
    app.suivre_la_porte_publique();
    let texte = texte_de_la_question(&app);
    assert!(texte.starts_with("Ouverte, et reliée."), "{texte}");

    drop(relais);
    let debut = Instant::now();
    while app.lancement.agents.publique.as_ref().map(|l| l.etat()) == Some(EtatDuLien::Relie) {
        assert!(
            debut.elapsed() < Duration::from_secs(10),
            "le lien ne tombe pas"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    app.suivre_la_porte_publique();
    let texte = texte_de_la_question(&app);
    assert!(
        texte.starts_with("Ouverte") && !texte.starts_with("Ouverte, et reliée."),
        "{texte}"
    );
    let _ = std::fs::remove_dir_all(&dossier);
}

fn sur_tout(client: &Client) -> EnCours {
    EnCours {
        pour: Pour::Demande {
            demande: String::new(),
            code: "123".into(),
            canevas: false,
        },
        client: client.clone(),
        ici: Ici {
            tenu: None,
            nom: "« Projet »".into(),
            enregistre: true,
        },
        ou: None,
        lues: Vec::new(),
        duree: Duree::CetteFois,
        ecrire: false,
        tous: false,
        etape: Etape::Tout,
    }
}

fn tout(client: &Client) -> crate::ui::question::Question {
    question_tout_le_document(&sur_tout(client), "Ctrl+Z")
}

fn une_ia(id: &str, hote: &str, retour: &str) -> Client {
    Client {
        id: id.into(),
        nom: "Claude".into(),
        hote: hote.into(),
        retour: retour.into(),
    }
}

/// 🐞 307 — **La question ne dit vérifié que ce qui l'est** : une IA à document d'identité vient de son domaine ; une IA
/// inscrite a écrit elle-même son nom ; et un programme de l'ordinateur peut emprunter l'identité d'une autre.
#[test]
fn retour_307_la_question_dit_ce_qui_est_verifie() {
    let document = "https://claude.ai/oauth/mcp-oauth-client-metadata";
    for (client, dit) in [
        (
            une_ia(document, "claude.ai", RETOUR),
            [
                "claude.ai : Glucose a vérifié cette adresse.",
                "L'IA s'y nomme « Claude ».",
            ],
        ),
        (
            une_ia(document, "claude.ai", "http://localhost:5123/callback"),
            [
                "avec l'identité de claude.ai",
                "un programme de l'ordinateur",
            ],
        ),
        (
            une_ia("dcr:e30", "chatgpt.com", "https://chatgpt.com/retour"),
            [
                "L'accès ira à chatgpt.com. L'IA dit s'appeler « Claude »",
                "pas pu vérifier ce nom.",
            ],
        ),
        (
            une_ia("dcr:e30", "localhost", "http://localhost:5123/callback"),
            ["pas pu vérifier ce nom", "un programme de l'ordinateur"],
        ),
    ] {
        let texte = tout(&client).texte;
        assert!(dit.iter().all(|d| texte.contains(d)), "{texte}");
    }
}

/// 🐞 317 — **la question nomme le document**, et ne parle des autres que si l'utilisateur les a demandés.
#[test]
fn ia_317_la_question_dit_quels_documents() {
    let client = une_ia("dcr:e30", "claude.ai", RETOUR);
    let texte = tout(&client).texte;
    assert!(
        texte.contains("dans « Projet », et dans aucun autre"),
        "{texte}"
    );
    let e = EnCours {
        tous: true,
        ..sur_tout(&client)
    };
    let texte = question_tout_le_document(&e, "Ctrl+Z").texte;
    assert!(
        texte.contains("tous tes documents, y compris ceux que tu ouvriras plus tard"),
        "{texte}"
    );
}

/// **« Autoriser » dit ce qu'il donne** : les droits, quels documents, jusqu'à quand. Et ce qui part. Un document
/// qui n'est pas enregistré ne s'ouvre que pour cette fois, et la rangée ne laisse pas croire autre chose.
#[test]
fn chaque_reponse_a_une_ia_donne_ce_qu_elle_dit() {
    let client = une_ia("dcr:e30", "claude.ai", RETOUR);
    for n in 0..16 {
        let bit = |k: u32| n >> k & 1 == 1;
        let (ecrire, tous, enregistre) = (bit(0), bit(1), bit(2));
        let duree = [Duree::CetteFois, Duree::JusquAuRetrait][usize::from(bit(3))];
        let mut e = EnCours {
            ecrire,
            tous,
            duree,
            ..sur_tout(&client)
        };
        e.ici.enregistre = enregistre;
        let q = question_tout_le_document(&e, "Ctrl+Z");
        let bouton = &(q.choix.iter())
            .find(|(_, r)| *r == Reponse::Oui)
            .expect("un oui")
            .0;
        assert_eq!(bouton.contains("écrire"), ecrire, "{bouton}");
        assert_eq!(bouton.contains("tous mes documents"), tous, "{bouton}");
        assert_eq!(bouton.contains("« Projet »"), !tous, "{bouton}");
        let durable = duree == Duree::JusquAuRetrait && (enregistre || tous);
        assert_eq!(e.duree_sur_tout() == Duree::JusquAuRetrait, durable);
        assert_eq!(q.precisions[2].1.texte != "pour cette fois", durable);
        let figee = !enregistre && !tous;
        assert_eq!(q.eteintes == [Reponse::Choix(2)], figee);
        assert_eq!(q.texte.contains("pas encore enregistré"), figee);
        assert!(q.texte.contains("membranes personnelles"), "{}", q.texte);
        assert_ne!(q.choix[q.focus].1, Reponse::Oui, "Entrée n'autorise pas");
    }
}

/// **🐞 469 — « Copier l'adresse » qui échoue le dit** : sans un mot, c'est l'ancien contenu du presse-papiers qui se
/// collerait chez une IA d'internet.
#[test]
fn bug_469_l_adresse_qui_ne_se_copie_pas_le_dit() {
    let relais = faux_relais();
    let d = crate::epreuve::Dossier::nouveau("publique-469");
    let mut app = GlucoseApp::new();
    app.disque.porte_publique = d.join(accords::FICHIER);
    app.lancement.agents = Agents::avec_la_boite(Boite::nouvelle(Arc::new(|| {})));
    app.lancement.agents.relais = Some(relais.racine.clone());
    app.montrer_la_porte_publique();
    repondre(&mut app, Reponse::Oui);
    crate::interactions::presse_papiers::tomber_en_panne(Some("écriture"), "occupé");
    repondre(&mut app, super::COPIER);
    let dit = app.ui.current_toast.as_ref().map(|t| t.message.clone());
    assert!(
        dit.as_ref().is_some_and(|m| m.contains("occupé")),
        "{dit:?}"
    );
}
