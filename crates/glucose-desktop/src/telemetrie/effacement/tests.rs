//! 🐞 155 : l'effacement retenu jusqu'à la réponse du serveur — des serveurs locaux, jamais
//! Internet.

use super::{effacer_ce_qui_attend, en_attente, retenir};
use crate::epreuve::Dossier;
use crate::telemetrie::accord::{nouvel_identifiant, Accord};
use crate::telemetrie::tests::serveur_local;
use crate::telemetrie::Telemetrie;
use std::time::{Duration, Instant};

/// Une adresse où personne n'écoute : un port qu'on vient de libérer.
fn hors_ligne() -> String {
    let ecoute = std::net::TcpListener::bind("127.0.0.1:0").expect("un port libre");
    format!(
        "http://127.0.0.1:{}",
        ecoute.local_addr().expect("port").port()
    )
}

/// **« Non » hors ligne n'oublie pas ce qu'il faut effacer** : l'identifiant d'avant reste
/// retenu, et le lancement suivant, le réseau revenu, demande son effacement puis l'oublie.
#[test]
fn test_bug_155_hors_ligne_l_effacement_attend_le_lancement_suivant() {
    let d = Dossier::nouveau("effacer-hors-ligne");
    let mut t = Telemetrie::habiter_avec(d.to_path_buf(), None, Some(hors_ligne()));
    t.repondre(true).expect("écrit");
    let avant = Accord::charger(&d).installation;
    t.repondre(false).expect("écrit");
    assert_eq!(
        en_attente(&d),
        std::slice::from_ref(&avant),
        "l'effacement est retenu"
    );
    assert_ne!(
        Accord::charger(&d).installation,
        avant,
        "un nouvel identifiant"
    );

    let (racine, recu) = serveur_local(200);
    let _relance = Telemetrie::habiter_avec(d.to_path_buf(), None, Some(racine));
    let (verbe, chemin, _, _) = recu
        .recv_timeout(Duration::from_secs(30))
        .expect("l'effacement repart au lancement");
    assert_eq!(verbe, "DELETE");
    assert_eq!(chemin, format!("/v1/installations/{avant}"));
    let debut = Instant::now();
    while !en_attente(&d).is_empty() {
        assert!(
            debut.elapsed() < Duration::from_secs(30),
            "l'effacement fait reste retenu"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// **Seule une réponse du serveur règle la demande** : un serveur en panne (503) la laisse
/// pour la fois suivante ; un refus (400), qu'aucun nouvel essai ne changerait, la règle.
#[test]
fn test_bug_155_seule_une_reponse_du_serveur_regle_l_effacement() {
    let d = Dossier::nouveau("effacer-reponses");
    let id = nouvel_identifiant();
    retenir(&d, &id).expect("retenu");

    effacer_ce_qui_attend(&hors_ligne(), &d);
    assert_eq!(
        en_attente(&d),
        std::slice::from_ref(&id),
        "hors ligne, il reste"
    );

    let (panne, _recu) = serveur_local(503);
    effacer_ce_qui_attend(&panne, &d);
    assert_eq!(
        en_attente(&d),
        std::slice::from_ref(&id),
        "un serveur en panne, il reste"
    );

    let (refus, _recu) = serveur_local(400);
    effacer_ce_qui_attend(&refus, &d);
    assert!(en_attente(&d).is_empty(), "un refus le règle");
}
