//! 🐞 437 — une IA dont l'attente finit lit si son appel a pu se faire, et rien ne se fait après son départ.

use super::*;
use std::time::Duration;

/// Une IA qui n'attend presque pas appelle cet outil ; `commence` : la boucle a pris l'appel, sans le finir.
fn abandonner(outil: &str, commence: bool) -> (String, Demande) {
    let mut b = Banc::nouveau("abandon");
    let cle = b.obtenir_une_cle(Droits::partout(true));
    b.patience = Duration::from_millis(if commence { 300 } else { 1 });
    let corps = ancien(
        3,
        "tools/call",
        &format!(r#""name":"{outil}","arguments":{{}}"#),
    );
    let boite = b.boite.clone();
    std::thread::scope(|s| {
        let ia = s.spawn(|| b.mcp(&cle, &corps));
        let prise = loop {
            if let Some(d) = boite.relever().pop() {
                break d;
            }
            std::thread::yield_now();
        };
        if commence {
            assert!(prise.sort.commencer(), "l'IA attend encore");
        }
        let (statut, dit) = ia.join().expect("une réponse");
        assert_eq!(statut, 200, "un résultat d'outil, que l'IA lit");
        let resultat = dit.get("result").expect("un résultat");
        assert_eq!(resultat.get("isError").and_then(Json::as_bool), Some(true));
        (dit.ecrire(), prise)
    })
}

#[test]
fn abandon_437_pas_commence_elle_peut_redemander_et_rien_ne_se_fera() {
    let (dit, prise) = abandonner("glucose_poser_texte", false);
    assert!(dit.contains("n'est pas faite"), "{dit}");
    assert!(!prise.sort.commencer());
}

#[test]
fn abandon_437_commence_elle_regarde_d_abord() {
    let (dit, _) = abandonner("glucose_poser_texte", true);
    assert!(dit.contains("regarde d'abord"), "{dit}");
    let (dit, _) = abandonner("glucose_lire", true);
    assert!(dit.contains("cette lecture"), "{dit}");
}
