//! La boîte noire qui voyage : l'accord, ce qui part et sous quelle forme — sans
//! réseau, et dans un dossier d'épreuve, jamais celui de l'utilisateur.

use super::accord::{est_un_identifiant, nouvel_identifiant, Accord};
use super::envoi::{a_envoyer, corps, identifiant_de_session, POIDS_MAX};
use super::Telemetrie;
use crate::epreuve::Dossier;
use glucose_core::persist::tauri::json;

const INSTALLATION: &str = "0123456789abcdef0123456789abcdef";

/// Un accord donné, qui vaut pour toute session.
pub(super) fn oui(installation: &str) -> Accord {
    Accord {
        envoyer: Some(true),
        installation: installation.into(),
        depuis: 0,
    }
}

/// [`oui`], écrit dans ce dossier : une session n'en part que s'il y tient encore (🐞 521).
pub(super) fn oui_ici(d: &std::path::Path) -> Accord {
    let accord = oui(INSTALLATION);
    accord.retenir(d).expect("écrit");
    accord
}

/// **L'accord se relit tel qu'il s'écrit** ; sans fichier, personne n'a répondu ; un identifiant
/// qui manque ou ne se reconnaît pas se tire au hasard.
#[test]
fn test_l_accord_se_relit_et_personne_n_a_repondu_sans_fichier() {
    let a = Accord {
        envoyer: Some(true),
        installation: INSTALLATION.into(),
        depuis: 1_798_660_000_000,
    };
    assert_eq!(Accord::lire(&a.ecrire()), a);
    let vide = Accord::lire("");
    assert_eq!(vide.envoyer, None);
    assert!(est_un_identifiant(&vide.installation));
    let abime = Accord::lire("envoyer=peut-etre\ninstallation=marie\n");
    assert_eq!(abime.envoyer, None);
    assert!(est_un_identifiant(&abime.installation));
}

/// **Deux identifiants tirés ne se ressemblent pas**, et le serveur accepte leur forme.
#[test]
fn test_deux_identifiants_tires_different() {
    let (a, b) = (nouvel_identifiant(), nouvel_identifiant());
    assert!(est_un_identifiant(&a) && est_un_identifiant(&b), "{a} {b}");
    assert_ne!(a, b);
}

/// **Ce qui part** : les sessions du journal, sauf celle qui s'écrit et celles déjà parties —
/// reconnues par leur **clé**, que le renommage des fichiers ne change pas : une liste
/// écrite avant lui, qui porte les anciens noms, vaut telle quelle.
#[test]
fn test_ce_qui_part_sauf_la_courante_et_les_parties() {
    let session = |nom: &str, cle: &str| (nom.to_string(), cle.to_string());
    let sessions = [
        session(
            "2026-10-08 20h51m03 (3).txt",
            "session-00000000000000000003-3.jsonl",
        ),
        session(
            "2026-10-08 20h51m01 (1).txt",
            "session-00000000000000000001-1.jsonl",
        ),
        session(
            "2026-10-08 20h51m02 (2).txt",
            "session-00000000000000000002-2.jsonl",
        ),
        session(
            "2026-10-08 20h51m04 (4).txt",
            "session-00000000000000000004-4.jsonl",
        ),
    ];
    let restent = a_envoyer(
        &sessions,
        (Some("2026-10-08 20h51m04 (4).txt"), "2.0.3"),
        "session-00000000000000000002-2.jsonl\n",
        |_| false,
    );
    let noms: Vec<&str> = restent.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        noms,
        ["2026-10-08 20h51m01 (1).txt", "2026-10-08 20h51m03 (3).txt"]
    );
}

/// **Le corps porte les lignes entières, et rien du nom du fichier** : une ligne déchirée par un
/// plantage reste en arrière (le serveur refuserait tout le reste), et l'identifiant de la
/// session est une empreinte — ni l'heure ni le processus que le nom portait.
#[test]
fn test_le_corps_porte_les_lignes_entieres_et_rien_du_nom() {
    let texte = "{\"type\":\"debut\",\"epoque_ms\":1,\"version\":\"2.0.2-dev\",\"systeme\":\"windows\",\"architecture\":\"x86_64\",\"demarrage_appareil_ms\":null}\n\
                 {\"type\":\"pave\",\"instant_ms\":5,\"quoi\":\"contact\",\"valeur\":0}\n\
                 {\"type\":\"episode\",\"instant_ms\":9,\"dur";
    let nom = "session-00000001791386404045-29380.jsonl";
    let c = corps(INSTALLATION, nom, texte).expect("un corps");
    let v = json::lire(&c).expect("du JSON");
    assert_eq!(v.texte("installation"), Some(INSTALLATION));
    let session = v.texte("session").expect("une session");
    assert!(est_un_identifiant(session), "{session}");
    assert_eq!(session, identifiant_de_session(INSTALLATION, nom));
    assert!(!c.contains("1791386404045") && !c.contains("29380"), "{c}");
    let lignes = v.texte("lignes").expect("les lignes");
    assert_eq!(
        lignes.lines().count(),
        2,
        "la ligne déchirée reste : {lignes}"
    );
    assert!(lignes.lines().all(|l| json::lire(l).is_ok()));
}

/// **Une session sans début ne part pas** : le serveur la refuserait.
#[test]
fn test_une_session_sans_debut_ne_part_pas() {
    let texte = "{\"type\":\"fin\",\"instant_ms\":3}\n";
    assert_eq!(corps(INSTALLATION, "s.jsonl", texte), None);
}

/// **Une vraie session de la boîte noire fait un corps** dont chaque ligne est d'un type que le
/// serveur connaît — écrite par la boîte noire elle-même, pas recopiée à la main.
#[test]
fn test_une_vraie_session_fait_un_corps() {
    let d = Dossier::nouveau("vraie");
    let (mut b, _) = crate::boite_noire::BoiteNoire::ouvrir(&d).expect("ouverte");
    b.image(crate::chronique::Geste::Zoomer, 900, (&[], &[]));
    b.image(crate::chronique::Geste::Repos, 100, (&[], &[]));
    let chemin = b.chemin().to_path_buf();
    b.clore();
    let texte = std::fs::read_to_string(&chemin).expect("la session");
    let c = corps(INSTALLATION, "s.jsonl", &texte).expect("un corps");
    let lignes = json::lire(&c)
        .ok()
        .and_then(|v| v.texte("lignes").map(str::to_string))
        .expect("les lignes");
    let serveur = include_str!("../../../../outils/telemetrie/src/valider.js");
    for l in lignes.lines() {
        let t = json::lire(l)
            .ok()
            .and_then(|v| v.texte("type").map(str::to_string));
        let t = t.expect("un type");
        assert!(
            serveur.contains(&format!("  {t}: {{")),
            "type inconnu du serveur : {t}"
        );
    }
}

/// **La réponse se retient, et « non » après « oui » change d'identifiant** : ce qui partira un
/// jour ne se reliera plus à ce qui a été effacé.
#[test]
fn test_la_reponse_se_retient_et_non_change_d_identifiant() {
    let d = Dossier::nouveau("reponse");
    let mut t = Telemetrie::habiter(d.to_path_buf(), None);
    assert_eq!(t.accorde(), None, "personne n'a répondu");
    t.repondre(true).expect("écrit");
    let premier = Accord::charger(&d);
    assert_eq!(premier.envoyer, Some(true));
    t.repondre(false).expect("écrit");
    let second = Accord::charger(&d);
    assert_eq!(second.envoyer, Some(false));
    assert_ne!(second.installation, premier.installation);
    assert_eq!(
        Telemetrie::habiter(d.to_path_buf(), None).accorde(),
        Some(false)
    );
}

/// **Par le menu, à la vraie souris** : la question se dessine, et la réponse se retient ; une
/// application d'épreuve, sans dossier, ne retient rien.
#[test]
fn test_par_le_menu_la_reponse_se_retient() {
    use crate::interactions::question::tests::repondre;
    use crate::ui::question::Reponse;
    let d = Dossier::nouveau("menu");
    let mut app = crate::app::GlucoseApp::new();
    app.lancement.telemetrie = Telemetrie::habiter(d.to_path_buf(), None);
    app.revoir_la_telemetrie();
    repondre(&mut app, Reponse::Oui);
    assert_eq!(app.lancement.telemetrie.accorde(), Some(true));
    app.revoir_la_telemetrie();
    repondre(&mut app, Reponse::Non);
    assert_eq!(Accord::charger(&d).envoyer, Some(false));

    let mut sans = crate::app::GlucoseApp::new();
    sans.revoir_la_telemetrie();
    repondre(&mut sans, Reponse::Oui);
    assert_eq!(sans.lancement.telemetrie.accorde(), None);
}

/// Ce qu'un serveur local a reçu : le verbe, le chemin, le type, le corps.
type Recu = (String, String, String, Vec<u8>);

/// **Un serveur local d'une requête** : il note ce qu'il reçoit et répond `code`. Jamais
/// Internet : 127.0.0.1, sur un port libre.
pub(super) fn serveur_local(code: u16) -> (String, std::sync::mpsc::Receiver<Recu>) {
    use std::io::{BufRead, BufReader, Read, Write};
    let ecoute = std::net::TcpListener::bind("127.0.0.1:0").expect("un port libre");
    let racine = format!(
        "http://127.0.0.1:{}",
        ecoute.local_addr().expect("port").port()
    );
    let (vers, recu) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let Some(Ok(flux)) = ecoute.incoming().next() else {
            return;
        };
        let mut lecteur = BufReader::new(&flux);
        let mut premiere = String::new();
        let _ = lecteur.read_line(&mut premiere);
        let (mut longueur, mut genre) = (0usize, String::new());
        let mut ligne = String::new();
        while lecteur.read_line(&mut ligne).is_ok_and(|n| n > 2) {
            let (cle, valeur) = ligne.split_once(':').unwrap_or(("", ""));
            match cle.to_ascii_lowercase().as_str() {
                "content-length" => longueur = valeur.trim().parse().unwrap_or(0),
                "content-type" => genre = valeur.trim().to_string(),
                _ => {}
            }
            ligne.clear();
        }
        let mut corps = vec![0u8; longueur];
        let _ = lecteur.read_exact(&mut corps);
        let mut mots = premiere.split_whitespace();
        let (verbe, chemin) = (mots.next().unwrap_or(""), mots.next().unwrap_or(""));
        let _ = vers.send((verbe.into(), chemin.into(), genre, corps));
        let _ = (&flux).write_all(
            format!("HTTP/1.1 {code} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .as_bytes(),
        );
    });
    (racine, recu)
}

/// **L'envoi atteint le serveur tel qu'il l'attend**, par la vraie porte réseau —
/// WinHTTP sous Windows, `ureq` ailleurs : `POST` du corps en JSON, et le code rendu ; puis
/// `DELETE` d'une installation.
#[test]
fn test_l_envoi_atteint_le_serveur_tel_qu_il_l_attend() {
    use crate::plateforme::{envoyer, politique::Sortie, Verbe};
    let (racine, recu) = serveur_local(201);
    let corps = br#"{"installation":"x"}"#;
    let code = envoyer(
        Sortie::Journal,
        &format!("{racine}/v1/sessions"),
        Verbe::Deposer,
        corps,
    );
    assert_eq!(code, Ok(201));
    let (verbe, chemin, genre, recu_corps) = recu.recv().expect("une requête");
    assert_eq!((verbe.as_str(), chemin.as_str()), ("POST", "/v1/sessions"));
    assert_eq!(genre, "application/json");
    assert_eq!(recu_corps, corps);

    let (racine, recu) = serveur_local(200);
    let url = format!("{racine}/v1/installations/{INSTALLATION}");
    assert_eq!(envoyer(Sortie::Journal, &url, Verbe::Effacer, &[]), Ok(200));
    let (verbe, chemin, _, _) = recu.recv().expect("une requête");
    assert_eq!(verbe, "DELETE");
    assert_eq!(chemin, format!("/v1/installations/{INSTALLATION}"));
}

/// **« Non » après « oui » efface ce qui est parti, sur le serveur** : la requête d'effacement
/// part vers lui, pour l'identifiant d'avant — un serveur local, jamais Internet.
#[test]
fn test_non_apres_oui_efface_sur_le_serveur() {
    let d = Dossier::nouveau("effacer");
    let (racine, recu) = serveur_local(200);
    let mut t = Telemetrie::habiter_avec(d.to_path_buf(), None, Some(racine));
    t.repondre(true).expect("écrit");
    let avant = Accord::charger(&d).installation;
    t.repondre(false).expect("écrit");
    let (verbe, chemin, _, _) = recu
        .recv_timeout(std::time::Duration::from_secs(30))
        .expect("l'effacement est parti");
    assert_eq!(verbe, "DELETE");
    assert_eq!(chemin, format!("/v1/installations/{avant}"));
}

/// **Une épreuve n'a jamais le serveur du programme** : aucune n'atteint Internet.
#[test]
fn test_une_epreuve_n_a_jamais_le_serveur_du_programme() {
    assert_eq!(super::serveur(), None);
    assert!(super::ADRESSE.starts_with("https://"));
}

/// **VUE-1 : une réponse que personne n'a donnée n'en est pas une.** L'ancien Glucose, sous
/// Android, écrivait « non » sans rien demander ; ce refus-là ne compte pas, et la question se
/// repose. Au bureau, la même ligne était une vraie réponse, donnée au dialogue du système.
#[test]
fn test_vue_1_une_reponse_que_personne_n_a_vue_ne_compte_pas_au_telephone() {
    let ancien = "envoyer=non\ninstallation=0123456789abcdef0123456789abcdef\n";
    assert_eq!(
        Accord::lire_ici(ancien, true).envoyer,
        None,
        "au téléphone, à redemander"
    );
    assert_eq!(
        Accord::lire_ici(ancien, false).envoyer,
        Some(false),
        "au bureau, un vrai refus"
    );
    // Une réponse donnée désormais porte sa marque, et compte partout.
    let mut a = Accord::lire_ici(ancien, false);
    a.envoyer = Some(false);
    assert_eq!(Accord::lire_ici(&a.ecrire(), true).envoyer, Some(false));
}

/// **La question ne passe pas pour la liste de ce qui part** (🐞 442) : c'est elle qu'on lit avant de dire oui. Elle nomme la page
/// qui dit tout, et cette page se trouve là où elle l'annonce ; au téléphone, elle se lit d'un coup, sans tourner de page.
#[test]
fn bug_442_la_question_dit_ou_est_la_liste_complete() {
    use crate::ui::question::placer;
    assert!(super::QUESTION.contains("des mesures, surtout"));
    let (_, apres) = (super::QUESTION.split_once("La liste complète : ")).expect("où tout lire");
    let page = apres.split(',').next().expect("un nom");
    let racine = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let liste = std::fs::read_to_string(racine.join(page)).expect("la page annoncée existe");
    assert!(liste.contains("## Ce qui part"));
    let typo = crate::typography::Typography::new();
    let placee = placer(
        &super::question(super::QUESTION),
        &typo,
        (720.0, 1600.0),
        2.0,
    );
    let lu: Vec<&str> = placee.texte.iter().map(|(l, _)| l.as_str()).collect();
    assert!(
        lu.join(" ").ends_with("ce qui est parti s'efface."),
        "{lu:?}"
    );
}

/// **QUESTION-1, au doigt** : la question se dessine — partout, désormais (POPUP-1) — et
/// attend ; ce qui touche à côté n'y répond pas ; « Oui », touché, l'accorde — et la question
/// s'en va. C'est le chemin d'un téléphone, joué par la vraie souris de Glucose.
#[test]
fn test_question_1_la_question_dessinee_repond_au_toucher() {
    use crate::ui::question::{placer, Reponse};
    let d = Dossier::nouveau("dessinee");
    let mut app = crate::app::GlucoseApp::new();
    app.lancement.telemetrie = Telemetrie::habiter(d.to_path_buf(), None);
    app.revoir_la_telemetrie();
    assert!(
        app.ui.question.is_some(),
        "la question est posée, et attend"
    );
    assert_eq!(
        app.lancement.telemetrie.accorde(),
        None,
        "rien n'est répondu"
    );

    let (w, h) = app.taille_de_la_fenetre();
    let toucher = |app: &mut crate::app::GlucoseApp, (x, y): (f32, f32)| {
        app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(
            f64::from(x),
            f64::from(y),
        ));
        app.handle_mouse_down(winit::event::MouseButton::Left, w, h);
        app.handle_mouse_up(winit::event::MouseButton::Left);
    };
    // À côté de la carte : rien ne répond, la question reste.
    toucher(&mut app, (2.0, 2.0));
    assert!(app.ui.question.is_some(), "un toucher à côté ne répond pas");

    let (question, _) = app.ui.question.clone().expect("la question");
    let placee = placer(
        &question,
        &app.renderer.typography,
        (w, h),
        app.ui.scale_factor,
    );
    let ((x, y, bw, bh), _, _) = placee
        .boutons
        .iter()
        .find(|(_, _, r)| *r == Reponse::Oui)
        .expect("un « Oui »")
        .clone();
    toucher(&mut app, (x + bw / 2.0, y + bh / 2.0));
    assert!(app.ui.question.is_none(), "répondue, elle s'en va");
    assert_eq!(app.lancement.telemetrie.accorde(), Some(true));
    assert_eq!(
        Accord::charger(&d).envoyer,
        Some(true),
        "et la réponse se retient"
    );
}

// ── POIDS-1 : une longue session part toujours ────────────────────────────────

/// Une session de `episodes` épisodes, qui commence et finit comme une vraie : son début, sa
/// précédente, un record de mémoire, puis ses mesures, et sa fin.
fn session_de(episodes: u64) -> String {
    let mut t = String::from(
        "{\"type\":\"debut\",\"epoque_ms\":1,\"version\":\"2.0.3-dev\",\"systeme\":\"android\",\"architecture\":\"aarch64\",\"demarrage_appareil_ms\":null}\n\
         {\"type\":\"precedente\",\"instant_ms\":0,\"fin\":\"interrompue\",\"appareil_redemarre\":false,\"duree_ms\":5,\"batterie_pct\":null,\"en_charge\":null}\n\
         {\"type\":\"memoire\",\"instant_ms\":2,\"processus_mo\":900,\"disponible_mo\":100,\"images_mo\":1,\"offerts_mo\":2,\"decodages_mo\":3,\"carte_mo\":4}\n",
    );
    for i in 0..episodes {
        t.push_str(&format!(
            "{{\"type\":\"episode\",\"instant_ms\":{},\"duree_ms\":25,\"geste\":\"zoomer\",\"images\":1,\"median_us\":58277,\"p99_us\":58277,\"pire_us\":58277}}\n\
             {{\"type\":\"poste\",\"instant_ms\":{},\"geste\":\"zoomer\",\"nom\":\"soumettre\",\"median_us\":28175,\"p99_us\":28175}}\n",
            10 + i,
            10 + i
        ));
    }
    t.push_str(&format!(
        "{{\"type\":\"fin\",\"instant_ms\":{}}}\n",
        10 + episodes
    ));
    t
}

fn lignes_du_corps(c: &str) -> String {
    json::lire(c)
        .ok()
        .and_then(|v| v.texte("lignes").map(str::to_string))
        .expect("les lignes")
}

/// **Une session trop lourde part sans ses plus anciennes mesures** : elle tient dans le poids
/// du serveur, garde son début, sa précédente, sa mémoire, sa dernière mesure et sa fin — ce
/// qui précède une mort —, et dit ce qu'elle a perdu juste après son début.
#[test]
fn test_poids_1_une_session_trop_lourde_perd_ses_plus_anciennes_mesures() {
    let texte = session_de(5_000);
    assert!(
        super::envoi::poids_entier(&texte) > POIDS_MAX,
        "l'épreuve doit peser"
    );
    let lignes = lignes_du_corps(&corps(INSTALLATION, "s.jsonl", &texte).expect("un corps"));
    assert!(lignes.len() <= POIDS_MAX, "{} octets", lignes.len());
    let types: Vec<String> = lignes
        .lines()
        .map(|l| json::lire(l).unwrap().texte("type").unwrap().to_string())
        .collect();
    assert_eq!(&types[..4], ["debut", "coupee", "precedente", "memoire"]);
    assert_eq!(types.last().map(String::as_str), Some("fin"));
    assert!(
        lignes.contains("\"instant_ms\":5009,"),
        "la dernière mesure reste"
    );
    assert!(
        !lignes.contains("\"instant_ms\":10,"),
        "la première est partie"
    );
    let coupee = json::lire(lignes.lines().nth(1).unwrap()).unwrap();
    let gardees = types
        .iter()
        .filter(|t| *t == "episode" || *t == "poste")
        .count();
    assert_eq!(
        coupee.entier("lignes").unwrap() as usize + gardees,
        10_000,
        "chaque mesure est partie ou comptée"
    );
    // Au plus près du poids : retirer une mesure de moins l'aurait dépassé.
    assert!(lignes.len() + 400 > POIDS_MAX, "{} octets", lignes.len());
}

/// **Une session qui tient part entière**, sans ligne `coupee`.
#[test]
fn test_poids_1_une_session_qui_tient_part_entiere() {
    let texte = session_de(10);
    let lignes = lignes_du_corps(&corps(INSTALLATION, "s.jsonl", &texte).expect("un corps"));
    assert_eq!(lignes, texte);
}

/// **Le poids est celui du serveur**, lu dans sa loi : deux nombres recopiés finissent par
/// diverger, et chaque longue session serait refusée en silence.
#[test]
fn test_poids_1_le_poids_est_celui_du_serveur() {
    let serveur = include_str!("../../../../outils/telemetrie/src/valider.js");
    let ligne = serveur
        .lines()
        .find(|l| l.starts_with("export const POIDS_MAX = "))
        .expect("le poids du serveur");
    let facteurs: usize = ligne
        .trim_start_matches("export const POIDS_MAX = ")
        .trim_end_matches(';')
        .split('*')
        .map(|n| n.trim().parse::<usize>().expect("un nombre"))
        .product();
    assert_eq!(facteurs, POIDS_MAX);
    assert!(
        serveur.contains("  coupee: {"),
        "le serveur connaît la ligne coupee"
    );
}

/// **Une session qu'un Glucose d'avant s'est vu refuser pour son poids repart, une fois** : sa
/// clé seule, sans verdict, et lourde. Retenue avec un verdict, ou légère, elle ne repart pas.
#[test]
fn test_poids_1_une_session_refusee_pour_son_poids_repart_une_fois() {
    let s = |n: &str| (format!("{n}.txt"), format!("session-{n}.jsonl"));
    let sessions = [s("1"), s("2"), s("3"), s("4")];
    let envoyees = "session-1.jsonl\n\
                    session-2.jsonl\n\
                    session-3.jsonl\n\
                    session-3.jsonl partie\n";
    let lourdes = ["session-2.jsonl", "session-3.jsonl"];
    let restent = a_envoyer(&sessions, (None, "2.0.3"), envoyees, |(_, cle)| {
        lourdes.contains(&cle.as_str())
    });
    let cles: Vec<&str> = restent.iter().map(|(_, c)| c.as_str()).collect();
    assert_eq!(cles, ["session-2.jsonl", "session-4.jsonl"]);
}

/// **Une session refusée par une version est retentée une fois par la suivante** : le serveur a
/// peut-être appris la ligne qui la faisait refuser. Refusée par cette version-ci, elle attend la
/// prochaine ; retentée et reçue, elle ne repart plus.
#[test]
fn test_poids_1_une_session_refusee_est_retentee_par_la_version_suivante() {
    let s = |n: &str| (format!("{n}.txt"), format!("session-{n}.jsonl"));
    let sessions = [s("1"), s("2"), s("3")];
    let envoyees = "session-1.jsonl refusee 2.0.3-beta.3\n\
                    session-2.jsonl refusee 2.0.3-beta.4\n\
                    session-3.jsonl refusee 2.0.3-beta.3\n\
                    session-3.jsonl partie\n";
    let restent = a_envoyer(&sessions, (None, "2.0.3-beta.4"), envoyees, |_| false);
    let cles: Vec<&str> = restent.iter().map(|(_, c)| c.as_str()).collect();
    assert_eq!(cles, ["session-1.jsonl"]);
}

/// **Aucun poids ne fait déborder une session** : pour chaque poids, de celui où rien ne tient
/// à celui où tout tient, ce qui part pèse au plus ce poids — la ligne `coupee` comprise, que
/// retirer « juste assez » oublierait une fois sur deux.
#[test]
fn test_poids_1_aucun_poids_ne_fait_deborder() {
    use super::envoi::a_envoyer_dans;
    let texte = session_de(12);
    let entier = super::envoi::poids_entier(&texte);
    let plancher = texte.lines().next().unwrap().len() + 1 + 60;
    for max in plancher..=entier + 5 {
        let lignes = a_envoyer_dans(&texte, max).expect("des lignes");
        assert!(lignes.len() <= max, "poids {max} : {} octets", lignes.len());
        assert_eq!(lignes.contains("\"coupee\""), max < entier, "poids {max}");
    }
}

/// **Un verdict se retient avec son mot, et la liste rangée le garde** : une session partie ne
/// repart pas au lancement suivant — la liste, rangée à chaque lancement, ne doit pas oublier
/// les lignes qui portent leur verdict.
#[test]
fn test_poids_1_une_session_partie_ne_repart_pas() {
    let d = Dossier::nouveau("poids-verdict");
    let (b, _) = crate::boite_noire::BoiteNoire::ouvrir(&d).expect("ouverte");
    b.clore();
    let (racine, recu) = serveur_local(201);
    super::envoi::envoyer_tout(&racine, &d, &oui_ici(&d), None);
    recu.recv_timeout(std::time::Duration::from_secs(10))
        .expect("la session part");
    let envoyees = std::fs::read_to_string(d.join(super::envoi::ENVOYEES)).expect("la liste");
    assert!(envoyees.trim_end().ends_with(" partie"), "{envoyees}");

    let (racine, recu) = serveur_local(201);
    super::envoi::envoyer_tout(&racine, &d, &oui_ici(&d), None);
    assert!(
        recu.recv_timeout(std::time::Duration::from_millis(500))
            .is_err(),
        "elle est partie : elle ne repart pas"
    );
}

/// **Une session refusée se retient avec la version qui l'a envoyée** : c'est ce qui permettra
/// à la suivante de la retenter.
#[test]
fn test_poids_1_un_refus_se_retient_avec_sa_version() {
    let d = Dossier::nouveau("poids-refus");
    let (b, _) = crate::boite_noire::BoiteNoire::ouvrir(&d).expect("ouverte");
    b.clore();
    let (racine, recu) = serveur_local(422);
    super::envoi::envoyer_tout(&racine, &d, &oui_ici(&d), None);
    recu.recv_timeout(std::time::Duration::from_secs(10))
        .expect("la session part");
    let envoyees = std::fs::read_to_string(d.join(super::envoi::ENVOYEES)).expect("la liste");
    let attendu = format!(" refusee {}", env!("CARGO_PKG_VERSION"));
    assert!(envoyees.trim_end().ends_with(&attendu), "{envoyees}");
}

/// **JOURNAL-1 — la session qui finit part une fois, et seulement avec l'accord** : finir deux fois
/// (l'extinction, puis la sortie) ne l'envoie pas deux fois.
#[test]
fn test_journal_1_la_session_qui_finit_part_une_fois_avec_l_accord() {
    let dossier = crate::epreuve::Dossier::nouveau("journal-1");
    let session = dossier.join("2026-11-07 12h00m00 (1).txt");
    let serveur = Some("http://127.0.0.1:9".to_string());
    let mut sans_reponse = Telemetrie::habiter_avec(
        dossier.to_path_buf(),
        Some(session.clone()),
        serveur.clone(),
    );
    assert_eq!(
        sans_reponse.a_envoyer_en_partant(),
        None,
        "personne n'a répondu"
    );

    // Il a dit oui : seul l'absence de serveur peut encore la retenir.
    let ailleurs = crate::epreuve::Dossier::nouveau("journal-1-sans-serveur");
    let mut sans_serveur =
        Telemetrie::habiter_avec(ailleurs.to_path_buf(), Some(session.clone()), None);
    sans_serveur.repondre(true).expect("écrit");
    assert_eq!(sans_serveur.a_envoyer_en_partant(), None, "aucun serveur");

    let mut t = Telemetrie::habiter_avec(dossier.to_path_buf(), Some(session.clone()), serveur);
    t.repondre(false).expect("écrit");
    assert_eq!(t.a_envoyer_en_partant(), None, "il a dit non");
    t.accord.as_mut().expect("l'accord").envoyer = Some(true);
    assert_eq!(
        t.a_envoyer_en_partant().as_deref(),
        Some("2026-11-07 12h00m00 (1).txt"),
        "il a dit oui : le nom du fichier, sans son dossier"
    );
    assert_eq!(t.a_envoyer_en_partant(), None, "une seule fois");
}

/// **Le processus de la fin n'envoie que la session qu'on lui nomme** (JOURNAL-1) : un Glucose relancé
/// entre-temps écrit la sienne, et l'envoyer à moitié la marquerait partie pour toujours.
#[test]
fn test_journal_1_seule_la_session_nommee_part() {
    let dossier = crate::epreuve::Dossier::nouveau("journal-1-une");
    let journal = dossier.join(crate::boite_noire::DOSSIER);
    std::fs::create_dir_all(&journal).expect("le journal");
    let nom = |n: u32| format!("2026-11-07 12h00m0{n} ({n}).txt");
    for n in 1..=2 {
        let debut = format!("{{\"type\":\"debut\",\"instant_ms\":0,\"epoque_ms\":{n}}}\n");
        std::fs::write(journal.join(nom(n)), debut).expect("une session");
    }
    let (racine, recu) = serveur_local(201);
    super::envoi::envoyer_une(&racine, &dossier, &oui_ici(&dossier), &nom(1));
    assert!(
        recu.recv_timeout(std::time::Duration::from_secs(5)).is_ok(),
        "elle part"
    );
    assert!(
        recu.recv_timeout(std::time::Duration::from_millis(300))
            .is_err(),
        "et aucune autre"
    );
    let retenues = std::fs::read_to_string(dossier.join(super::envoi::ENVOYEES)).expect("retenue");
    assert_eq!(retenues.lines().count(), 1);
    // Une seconde fois : elle est retenue, rien ne repart.
    let (racine, recu) = serveur_local(201);
    super::envoi::envoyer_une(&racine, &dossier, &oui_ici(&dossier), &nom(1));
    assert!(recu
        .recv_timeout(std::time::Duration::from_millis(300))
        .is_err());
}

/// **Coupé par l'administrateur** : la question ne se pose pas, un accord déjà donné ne fait plus rien
/// partir, et une demande d'effacement attend qu'il le rouvre.
#[test]
fn test_journal_501_coupe_rien_ne_se_demande_ni_ne_part() {
    use crate::plateforme::politique::tests::jouer;
    let d = Dossier::nouveau("journal-501");
    let (serveur, recu) = serveur_local(200);
    let habiter = || {
        Telemetrie::habiter_avec(
            d.to_path_buf(),
            Some(d.join("a.jsonl")),
            Some(serveur.clone()),
        )
    };
    assert!(habiter().a_demander(), "permis, il se demande");
    jouer("journal=coupe", || assert!(!habiter().a_demander()));
    let accord = Accord {
        envoyer: Some(true),
        installation: nouvel_identifiant(),
        depuis: 0,
    };
    accord.retenir(&d).expect("retenu");
    super::effacement::retenir(&d, &nouvel_identifiant()).expect("retenu");
    jouer("journal=coupe", || {
        assert_eq!(habiter().a_envoyer_en_partant(), None)
    });
    let rien = recu.recv_timeout(std::time::Duration::from_millis(500));
    assert!(rien.is_err(), "rien n'est venu au serveur");
    assert_eq!(
        super::effacement::en_attente(&d).len(),
        1,
        "la demande attend"
    );
    let mut permis = habiter();
    assert!(permis.a_envoyer_en_partant().is_some());
    assert!(
        recu.recv_timeout(std::time::Duration::from_secs(10))
            .is_ok(),
        "rouvert, elle part"
    );
}
