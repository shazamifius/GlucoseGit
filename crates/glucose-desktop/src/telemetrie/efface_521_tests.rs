//! 🐞 521 — « ce qui est parti s'efface » : jamais abandonné, et dit quand ce n'est pas fait.

use super::effacement::{en_attente, retenir};
use super::envoi::envoyer_tout;
use super::tests::serveur_local;
use super::{accord, Accord, Telemetrie, PAS_ENCORE_EFFACE};
use crate::app::GlucoseApp;
use crate::epreuve::Dossier;
use std::io::{Read, Write};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

const UN_PEU: Duration = Duration::from_millis(400);
const LONGTEMPS: Duration = Duration::from_secs(20);

fn une_app(d: &Dossier, serveur: String) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let ici = Some(d.join("ici.txt"));
    app.lancement.telemetrie = Telemetrie::habiter_avec(d.to_path_buf(), ici, Some(serveur));
    app
}

fn menu(app: &mut GlucoseApp) -> String {
    app.ui.question = None;
    app.revoir_la_telemetrie();
    let (question, _) = app.ui.question.take().expect("la question");
    question.texte
}

/// **« Trop de demandes » après un « non »** : la demande reste, l'écran le dit une fois, et la question le redit tant que ce
/// n'est pas fait. Le lancement suivant redemande sans un mot, et une fois effacé, plus rien n'en parle.
#[test]
fn bug_521_un_effacement_refuse_reste_et_se_dit() {
    let d = Dossier::nouveau("efface-521");
    let (trop, _recu) = serveur_local(429);
    let mut app = une_app(&d, trop);
    app.lancement.telemetrie.repondre(true).expect("écrit");
    assert!(!menu(&mut app).contains(PAS_ENCORE_EFFACE));
    app.repondre_a_la_telemetrie(false);
    // Le mot de bienvenue occupe la place.
    app.ui.current_toast = None;
    let debut = Instant::now();
    while app.ui.toast_message().is_none() {
        assert!(debut.elapsed() < LONGTEMPS, "rien ne se dit");
        std::thread::sleep(Duration::from_millis(5));
        app.dire_l_effacement_manque();
    }
    let dit = app.ui.toast_message().expect("dit").to_string();
    assert!(dit.contains(PAS_ENCORE_EFFACE), "{dit}");
    app.ui.current_toast = None;
    app.dire_l_effacement_manque();
    assert_eq!(app.ui.toast_message(), None, "une seule fois");
    assert_eq!(en_attente(&d).len(), 1, "la demande reste");
    assert!(menu(&mut app).contains(PAS_ENCORE_EFFACE));

    let (encore, recu) = serveur_local(429);
    let mut app = une_app(&d, encore);
    assert!(recu.recv_timeout(LONGTEMPS).is_ok(), "il redemande");
    std::thread::sleep(UN_PEU);
    app.dire_l_effacement_manque();
    let dit = app.ui.toast_message().unwrap_or_default();
    assert!(!dit.contains(PAS_ENCORE_EFFACE), "au lancement, en silence");

    let (racine, _recu) = serveur_local(200);
    let mut app = une_app(&d, racine);
    let debut = Instant::now();
    while app.lancement.telemetrie.reste_a_effacer() {
        assert!(debut.elapsed() < LONGTEMPS, "jamais effacé");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!menu(&mut app).contains(PAS_ENCORE_EFFACE));
}

/// Un serveur qui répond à chacun sur son fil, et retient les dépôts jusqu'à ce qu'on les lâche.
fn serveur_qui_retient() -> (String, Receiver<String>, Sender<()>) {
    let ecoute = std::net::TcpListener::bind("127.0.0.1:0").expect("un port libre");
    let racine = format!("http://{}", ecoute.local_addr().expect("port"));
    let (vers, recu) = channel();
    let (lacher, lache) = channel::<()>();
    let lache = std::sync::Arc::new(std::sync::Mutex::new(lache));
    std::thread::spawn(move || {
        for mut flux in ecoute.incoming().flatten() {
            let (vers, lache) = (vers.clone(), lache.clone());
            std::thread::spawn(move || {
                let mut lu = [0; 4096];
                let n = flux.read(&mut lu).unwrap_or(0);
                let verbe = String::from_utf8_lossy(&lu[..n]);
                let verbe = verbe.split(' ').next().unwrap_or_default().to_string();
                let depot = verbe == "POST";
                let _ = vers.send(verbe);
                if depot {
                    let _ = lache.lock().map(|l| l.recv());
                }
                let reponse = "HTTP/1.1 200 X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                let _ = flux.write_all(reponse.as_bytes());
                while flux.read(&mut lu).is_ok_and(|n| n > 0) {}
            });
        }
    });
    (racine, recu, lacher)
}

/// **« Non » pendant qu'une session part** : l'effacement attend qu'elle soit arrivée, sinon elle resterait ; celle d'après ne
/// part plus.
#[test]
fn bug_521_un_non_pendant_un_envoi_efface_aussi_ce_qui_partait() {
    let d = Dossier::nouveau("efface-521-envoi");
    let journal = d.join(crate::boite_noire::DOSSIER);
    std::fs::create_dir_all(&journal).expect("le journal");
    for n in 1..=2 {
        let debut = format!("{{\"type\":\"debut\",\"instant_ms\":0,\"epoque_ms\":{n}}}\n");
        let nom = format!("2026-12-30 17h00m0{n} ({n}).txt");
        std::fs::write(journal.join(nom), debut).expect("une session");
    }
    let donne = Accord {
        envoyer: Some(true),
        installation: accord::nouvel_identifiant(),
        depuis: 0,
    };
    donne.retenir(&d).expect("écrit");
    let (racine, recu, lacher) = serveur_qui_retient();
    let mut t = Telemetrie::habiter_avec(d.to_path_buf(), None, Some(racine.clone()));
    let verbe = |attente| recu.recv_timeout(attente).ok();
    assert_eq!(verbe(LONGTEMPS).as_deref(), Some("POST"));
    t.repondre(false).expect("écrit");
    assert_eq!(verbe(UN_PEU), None, "l'effacement attend son arrivée");
    let _ = (lacher.send(()), lacher.send(()));
    assert_eq!(verbe(LONGTEMPS).as_deref(), Some("DELETE"));
    assert_eq!(verbe(UN_PEU), None, "la seconde ne part plus");
    assert!(envoyer_tout(&racine, &d, &donne, None));
    assert_eq!(verbe(UN_PEU), None, "ni sous l'ancien accord");
}

/// **Une réponse que le disque refuse ne change rien, et se dit** ; après un « non », la session en cours ne part pas.
#[test]
fn bug_521_une_reponse_qui_ne_s_ecrit_pas_se_dit() {
    for (avant, reponse) in [(None, true), (Some(true), false)] {
        let d = Dossier::nouveau(&format!("efface-521-disque-{reponse}"));
        let mut app = une_app(&d, "http://127.0.0.1:9".into());
        if avant.is_some() {
            app.lancement.telemetrie.repondre(true).expect("écrit");
            std::fs::remove_file(d.join(accord::FICHIER)).expect("là");
        }
        std::fs::create_dir(d.join(accord::FICHIER)).expect("un dossier à sa place");
        app.repondre_a_la_telemetrie(reponse);
        assert_eq!(app.lancement.telemetrie.accorde(), avant, "comme avant");
        let dit = app.ui.toast_message().expect("dit").to_string();
        assert!(dit.contains("n'a pas pu s'écrire"), "{dit}");
        assert_eq!(app.lancement.telemetrie.a_envoyer_en_partant(), None);
    }
}

/// **Seul « effacé » règle la demande** : aucun refus, aucune panne.
#[test]
fn bug_521_seul_efface_regle_la_demande() {
    let d = Dossier::nouveau("efface-521-codes");
    retenir(&d, &accord::nouvel_identifiant()).expect("retenu");
    for code in [400, 403, 404, 410, 429, 503, 200] {
        let (racine, _recu) = serveur_local(code);
        super::effacement::effacer_ce_qui_attend(&racine, &d);
        assert_eq!(en_attente(&d).is_empty(), code == 200, "{code}");
    }
}
