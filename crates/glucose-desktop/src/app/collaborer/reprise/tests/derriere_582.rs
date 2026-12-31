//! 🐞 582 — **Derrière une autre application, Glucose note encore ce qu'il a reçu.** Une lettre arrive et réveille la boucle ; le disque
//! répond après ce tour-là, et plus rien ne la réveillait pour l'apprendre. Fermé d'un geste une heure plus tard, il ne savait pas
//! qu'il avait cette lettre.

use super::*;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Deux lettres, la seconde pendant que le disque écrit la première ; ensuite, la boucle ne tourne que réveillée.
#[test]
fn derriere_582_la_derniere_lettre_recue_se_note_sans_autre_nouvelle() {
    let d = dossier("canevas-derriere-582");
    let (mut app, chemin, _) = document_partage(&d);
    let (reveille, reveils) = channel();
    let reveille = Mutex::new(reveille);
    crate::persist::scribe::brancher(Arc::new(move || {
        let _ = reveille.lock().map(|r| r.send(()));
    }));
    let relacher = app.disque.ecriture.as_ref().expect("le scribe").retenir();
    for (n, id) in [(2, "b0b-1"), (3, "b0b-2")] {
        arrive(&mut app, n, id);
        app.tenir_la_borne();
    }
    relacher.send(()).expect("le scribe attend");
    let retenu = || souvenir(&d, &chemin).map(|s| s.retenu);
    while retenu() != Some(3) {
        let reveil = reveils.recv_timeout(Duration::from_secs(10));
        assert!(reveil.is_ok(), "il dort, et n'a noté que {:?}", retenu());
        app.tenir_la_borne();
    }
}
