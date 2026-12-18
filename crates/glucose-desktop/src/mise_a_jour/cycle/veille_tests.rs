//! **La veille de la 14 vers la 15** (🐞 189, fiche 423) : ce qu'elle dit au lancement, au
//! retour au premier plan, et quand la vérification échoue — par un serveur local dont le fichier
//! des versions change pendant que Glucose vit.

use super::*;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

const QUATORZE: &str = "2.0.4-beta.14";
const QUINZE: &str = "2.0.4-beta.15";

/// Le fichier des versions qu'un serveur local sert, à toute adresse : il change quand
/// l'épreuve le change, comme une release qui paraît.
fn serveur(page: &Arc<Mutex<Vec<u8>>>) -> String {
    let ecoute = TcpListener::bind("127.0.0.1:0").expect("un port libre");
    let racine = format!("http://127.0.0.1:{}", ecoute.local_addr().unwrap().port());
    let page = Arc::clone(page);
    std::thread::spawn(move || {
        for flux in ecoute.incoming().flatten() {
            let mut ligne = String::new();
            let mut lecteur = BufReader::new(&flux);
            while lecteur.read_line(&mut ligne).is_ok_and(|n| n > 2) {
                ligne.clear();
            }
            let corps = page.lock().unwrap().clone();
            let tete = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                corps.len()
            );
            let mut flux = &flux;
            let _ = flux
                .write_all(tete.as_bytes())
                .and_then(|()| flux.write_all(&corps));
        }
    });
    format!("{racine}/latest.json")
}

fn manifeste(version: &str) -> Vec<u8> {
    format!(
        "{{\"version\":\"{version}\",\"notes\":\"\",\"platforms\":{{\"{}\":\
         {{\"signature\":\"x\",\"url\":\"http://127.0.0.1:9/glucose.exe\"}}}}}}",
        super::super::plateforme()
    )
    .into_bytes()
}

/// Une veille de la 14 qui lit `adresse`.
fn veille(adresse: String) -> Veille {
    let source = Source {
        adresse,
        courante: Version::lire(QUATORZE).unwrap(),
        cle: CLE.to_string(),
    };
    let dossier = std::env::temp_dir().join("glucose-veille-sans-ecrire");
    Veille::commencer_a(source, dossier, Arc::new(|| {}), Installation::Nsis)
}

/// Ce que la veille dit, attendu au plus cinq secondes.
fn attendre(v: &Veille) -> Nouvelle {
    let fin = Instant::now() + Duration::from_secs(5);
    while Instant::now() < fin {
        if let Some(n) = v.recolter().pop() {
            return n;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("la veille n'a rien dit");
}

/// **La 15 paraît pendant que la 14 vit derrière** : le lancement n'a rien vu de neuf ; un
/// retour au premier plan dans l'heure ne vérifie pas ; après l'heure, il voit la 15.
#[test]
fn bug_189_une_version_parue_derriere_se_voit_au_retour_apres_l_heure() {
    let page = Arc::new(Mutex::new(manifeste(QUATORZE)));
    let v = veille(serveur(&page));
    assert!(matches!(
        attendre(&v),
        Nouvelle::AJour(Declencheur::Lancement)
    ));
    *page.lock().unwrap() = manifeste(QUINZE);
    assert!(!v.revenir(), "dans l'heure, le retour ne vérifie pas");
    std::thread::sleep(Duration::from_millis(50));
    assert!(v.recolter().is_empty());
    v.vieillir();
    assert!(v.revenir(), "après l'heure, il vérifie");
    match attendre(&v) {
        Nouvelle::Proposee(p, Declencheur::PremierPlan) => {
            assert_eq!(p.version.to_string(), QUINZE);
        }
        autre => panic!("la 15 n'est pas proposée au retour : {autre:?}"),
    }
    assert!(
        !v.revenir(),
        "la vérification du retour remet l'heure à zéro"
    );
}

/// **Une vérification qui échoue se dit, avec sa cause** : un serveur muet, c'est le réseau ;
/// un fichier illisible, c'est son contenu. Elle ne se tait plus.
#[test]
fn bug_189_une_verification_qui_echoue_dit_sa_cause() {
    let muet = TcpListener::bind("127.0.0.1:0").expect("un port libre");
    let adresse = format!(
        "http://127.0.0.1:{}/latest.json",
        muet.local_addr().unwrap().port()
    );
    drop(muet);
    match attendre(&veille(adresse)) {
        Nouvelle::Injoignable(Declencheur::Lancement, r) => assert_eq!(r.cause, Cause::Reseau),
        autre => panic!("l'échec du réseau ne s'est pas dit : {autre:?}"),
    }
    let page = Arc::new(Mutex::new(b"<html>une page d'erreur</html>".to_vec()));
    match attendre(&veille(serveur(&page))) {
        Nouvelle::Injoignable(Declencheur::Lancement, r) => assert_eq!(r.cause, Cause::Contenu),
        autre => panic!("un fichier illisible ne s'est pas dit : {autre:?}"),
    }
}
