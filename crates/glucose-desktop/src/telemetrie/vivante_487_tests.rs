//! Deux Glucose ouverts, un seul journal (🐞 487).

use super::envoi::{envoyer_tout, ENVOYEES};
use super::tests::serveur_local;
use crate::persist::verrou::ouvrir_seul;
use std::fs::OpenOptions;
use std::time::Duration;

/// **La session qu'un autre Glucose écrit encore ne part pas** : elle partirait coupée, retenue « partie », et sa suite ne
/// partirait jamais. Finie, elle part entière.
#[test]
fn bug_487_la_session_d_un_autre_glucose_ne_part_pas_coupee() {
    let d = crate::epreuve::Dossier::nouveau("journal-487");
    let journal = d.join(crate::boite_noire::DOSSIER);
    std::fs::create_dir_all(&journal).expect("le journal");
    let chemin = journal.join("2026-12-30 17h00m00 (4242).txt");
    let debut = "{\"type\":\"debut\",\"epoque_ms\":1}\n";
    std::fs::write(&chemin, debut).expect("son début");
    let tenue = ouvrir_seul(OpenOptions::new().append(true), &chemin).expect("il l'écrit");
    let (racine, recu) = serveur_local(201);
    assert!(
        envoyer_tout(&racine, &d, &super::tests::oui_ici(&d), None),
        "rien n'a manqué"
    );
    assert!(recu.try_recv().is_err(), "vivante, elle ne part pas");
    assert!(!d.join(ENVOYEES).exists(), "ni ne passe pour partie");
    drop(tenue);
    assert!(envoyer_tout(&racine, &d, &super::tests::oui_ici(&d), None));
    let (_, _, _, corps) = recu
        .recv_timeout(Duration::from_secs(10))
        .expect("finie, elle part");
    assert!(!corps.is_empty());
}
