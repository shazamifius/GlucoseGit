//! Où Glucose va lire l'identité d'une IA : l'adresse vient d'elle, avant tout accord.

use super::*;
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Cette machine, sous des écritures qui ne se ressemblent pas : son adresse, un nom qui y mène, l'adresse en un seul
/// nombre, et abrégée.
pub(super) const LA_MAISON: [&str; 4] = ["127.0.0.1", "localhost", "2130706433", "127.1"];

/// Un appareil de la maison : son port, et combien de fois on a frappé.
fn appareil() -> (u16, Arc<AtomicUsize>) {
    let ecoute = TcpListener::bind("127.0.0.1:0").expect("un port libre");
    let port = ecoute.local_addr().expect("son adresse").port();
    let coups = Arc::new(AtomicUsize::new(0));
    let compte = Arc::clone(&coups);
    std::thread::spawn(move || {
        for client in ecoute.incoming().flatten() {
            compte.fetch_add(1, Ordering::SeqCst);
            drop(client);
        }
    });
    (port, coups)
}

/// **L'identité d'une IA ne se lit jamais sur un appareil de la maison** : il ne reçoit rien, et la
/// réponse est celle d'un document introuvable.
#[test]
fn identite_une_ia_n_envoie_pas_glucose_a_la_maison() {
    let banc = Banc::nouveau("identite-maison");
    let (port, coups) = appareil();
    let id = format!("https://127.0.0.1:{port}/id");
    let (statut, j) = banc.demander(&id, &id);
    assert_eq!(statut, 400);
    assert_eq!(
        j.get("error").and_then(Json::as_str),
        Some("invalid_client")
    );
    assert_eq!(coups.load(Ordering::SeqCst), 0, "l'appareil n'a rien reçu");
}

/// **Un nom qui mène à la maison est jugé sur l'adresse où il mène**, pas sur son écriture : aucune ne passe, et la
/// réponse ne dit pas laquelle a été reconnue.
#[test]
fn identite_une_ia_ne_nomme_pas_la_maison_autrement() {
    let banc = Banc::nouveau("identite-noms");
    let (port, coups) = appareil();
    for hote in LA_MAISON {
        let id = format!("https://{hote}:{port}/id");
        let (statut, j) = banc.demander(&id, &id);
        assert_eq!(statut, 400, "{hote}");
        assert_eq!(
            j.get("error_description").and_then(Json::as_str),
            Some("document d'identité introuvable"),
            "{hote}"
        );
        assert_eq!(
            coups.load(Ordering::SeqCst),
            0,
            "{hote} : l'appareil n'a rien reçu"
        );
    }
}
