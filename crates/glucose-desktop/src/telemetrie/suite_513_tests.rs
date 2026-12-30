//! 🐞 513 — un « oui » ne vaut que pour la suite.

use super::envoi::{envoyer_tout, envoyer_une, ENVOYEES};
use super::tests::serveur_local;
use super::{Accord, Telemetrie};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn session(d: &Path, n: u32) -> PathBuf {
    let journal = d.join(crate::boite_noire::DOSSIER);
    std::fs::create_dir_all(&journal).expect("le journal");
    let chemin = journal.join(format!("2026-12-30 17h00m0{n} ({n}).txt"));
    let debut = format!("{{\"type\":\"debut\",\"instant_ms\":0,\"epoque_ms\":{n}}}\n");
    std::fs::write(&chemin, debut).expect("une session");
    chemin
}

fn parties(d: &Path) -> Vec<String> {
    let lues = std::fs::read_to_string(d.join(ENVOYEES)).unwrap_or_default();
    lues.lines().map(str::to_string).collect()
}

/// **Non, trois sessions, oui : rien de ces trois ne part**, ni tout de suite, ni au lancement suivant, ni nommée. Celle où l'on
/// a dit oui part, et celle d'après aussi.
#[test]
fn bug_513_un_oui_ne_vaut_que_pour_la_suite() {
    for refuse in [true, false] {
        let d = crate::epreuve::Dossier::nouveau(&format!("suite-513-{refuse}"));
        let avant = [1, 2, 3].map(|n| session(&d, n));
        let ici = session(&d, 4);
        let (racine, recu) = serveur_local(201);
        let mut t = Telemetrie::habiter_avec(d.to_path_buf(), Some(ici.clone()), Some(racine));
        if refuse {
            t.repondre(false).expect("écrit");
        }
        t.repondre(true).expect("écrit");
        assert!(
            recu.recv_timeout(Duration::from_millis(400)).is_err(),
            "rien ne part au premier oui"
        );
        let accord = Accord::charger(&d);
        let nommee = |s: &Path| {
            let (racine, _recu) = serveur_local(201);
            let nom = s.file_name().unwrap().to_string_lossy().into_owned();
            envoyer_une(&racine, &d, &accord, &nom);
            parties(&d).len()
        };
        assert_eq!(avant.each_ref().map(|s| nommee(s)), [0; 3]);
        assert_eq!(nommee(&ici), 1, "celle où l'on a dit oui");
        session(&d, 5);
        let (racine, _recu) = serveur_local(201);
        assert!(envoyer_tout(&racine, &d, &accord, None));
        let parties = parties(&d);
        assert_eq!(parties.len(), 2, "{parties:?}");
        assert!(parties[1].contains("5-5.jsonl"), "{parties:?}");
    }
}

/// **Le réseau manque sous un « oui »** : la session attend, et un « oui » redit ne l'oublie pas. Un « non » entre les deux, si.
#[test]
fn bug_513_ce_qui_attendait_sous_un_oui_part_encore() {
    let d = crate::epreuve::Dossier::nouveau("suite-513-attente");
    let mut t = Telemetrie::habiter_avec(d.to_path_buf(), Some(session(&d, 1)), None);
    t.repondre(true).expect("écrit");
    let mut suivante = Telemetrie::habiter_avec(d.to_path_buf(), Some(session(&d, 2)), None);
    assert!(!envoyer_tout(
        "http://127.0.0.1:9",
        &d,
        &Accord::charger(&d),
        None
    ));
    suivante.repondre(true).expect("écrit");
    let couvre = |n| Accord::charger(&d).couvre(&crate::boite_noire::fichiers::cle(n, 7));
    assert!(couvre(1) && couvre(2), "elles attendent toujours");
    suivante.repondre(false).expect("écrit");
    assert!(!couvre(1) && !couvre(2), "non");
    suivante.repondre(true).expect("écrit");
    assert!(
        !couvre(1) && couvre(2),
        "la session en cours, pas celle d'avant"
    );
}
