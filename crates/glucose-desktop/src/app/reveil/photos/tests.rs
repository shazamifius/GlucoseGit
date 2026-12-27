//! **Attendre une photo ne redessine rien, et ce qui arrive se montre** — une fois, au balayage.

use super::*;
use crate::app::reveil::Raison;
use crate::renderer::atelier::Atelier;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::Arc;
use std::time::Duration;

fn au_calme() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.ui.current_toast = None;
    app
}

/// Un fichier qui n'existe pas : le décoder rend tout de suite, et c'est du neuf — son cadre le dit.
const PHOTO: &str = "/nulle-part/une-photo-qui-n-existe-pas.png";

/// Ce que la boucle fait en s'endormant : l'image a-t-elle été demandée pour une photo, et dans
/// combien de temps revenir.
fn s_endormir(app: &mut GlucoseApp) -> (bool, Option<u64>) {
    let avant = app.provenance.demandes();
    let delai = app.prochain_reveil();
    let pour_une_photo = app.provenance.raisons & Raison::Decodage.bit() != 0;
    assert_eq!(pour_une_photo, app.provenance.demandes() != avant);
    (pour_une_photo, delai)
}

fn attendre_l_arrivee(app: &GlucoseApp) {
    let debut = Instant::now();
    while !app.renderer.magasin.atelier.du_neuf() {
        assert!(debut.elapsed() < Duration::from_secs(30), "rien n'arrive");
        std::thread::yield_now();
    }
}

/// Mille images par seconde pendant l'attente : la boucle redemandait une image tant qu'une photo
/// était en chemin, qu'elle soit arrivée ou non.
#[test]
fn test_393_attendre_une_photo_ne_demande_aucune_image() {
    let mut app = au_calme();
    app.renderer.magasin.atelier = Atelier::sans_ouvriers();
    app.renderer.magasin.atelier.demander(PHOTO);
    for _ in 0..3 {
        let _ = app.prendre_la_salissure();
        assert_eq!(s_endormir(&mut app), (false, None));
    }
    // La main qui survole, elle, en demande une ; la sonde ne verrait pas la photo qu'elle prend.
    assert!(!app.prendre_la_salissure().est_propre());
}

#[test]
fn test_393_une_photo_arrivee_demande_son_image_puis_le_repos() {
    let mut app = au_calme();
    app.renderer.magasin.atelier.demander(PHOTO);
    attendre_l_arrivee(&app);
    assert_eq!(s_endormir(&mut app), (true, None));
    app.renderer.magasin.recolter();
    // L'image a tout pris : une autre photo en chemin, pas encore arrivée, n'en demande pas.
    assert!(!app.renderer.magasin.atelier.du_neuf());
    let _ = app.prendre_la_salissure();
    assert_eq!(s_endormir(&mut app), (false, None));
    assert!(
        app.prendre_la_salissure().est_propre(),
        "plus rien à montrer"
    );
}

#[test]
fn test_393_derriere_une_autre_application_une_photo_ne_reveille_personne() {
    let mut app = au_calme();
    let surface = crate::app::vie::tests::Temoin(Arc::new(AtomicUsize::new(0)), true);
    app.presenter = Some(Box::new(surface));
    app.renderer.magasin.atelier.demander(PHOTO);
    attendre_l_arrivee(&app);
    app.suspendre();
    let _ = app.prendre_la_salissure();
    assert_eq!(app.attente_du_decodage(), None);
    assert!(app.prendre_la_salissure().est_propre(), "rien ne se salit");
    assert!(
        app.renderer.magasin.atelier.du_neuf(),
        "elle attend le retour"
    );
}

/// **Un ouvrier réveille la boucle une fois** jusqu'à ce qu'une image ait pris ce qu'il a rendu,
/// et le second rendu — la bande des rideaux — réveille la même.
#[test]
fn test_393_l_ouvrier_reveille_la_boucle_une_fois_par_image() {
    let reveils = Arc::new(AtomicUsize::new(0));
    let compte = Arc::clone(&reveils);
    let mut scene = crate::renderer::magasin::Magasin::nouveau();
    scene.brancher_le_reveil(Arc::new(move || {
        compte.fetch_add(1, SeqCst);
    }));
    let mut bande = Atelier::nouveau();
    bande.partager_avec(scene.atelier.a_partager());
    for (tour, atelier) in [&mut scene.atelier, &mut bande].into_iter().enumerate() {
        for i in 0..20 {
            atelier.demander(&format!("{PHOTO}-{i}"));
        }
        let debut = Instant::now();
        let mut rendues = 0;
        // Regarder sans prendre : tant qu'aucune image ne passe, un seul réveil suffit.
        while !atelier.du_neuf() || reveils.load(SeqCst) == tour {
            assert!(debut.elapsed() < Duration::from_secs(30), "aucun réveil");
            std::thread::yield_now();
        }
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(reveils.load(SeqCst), tour + 1);
        while rendues < 20 {
            assert!(
                debut.elapsed() < Duration::from_secs(30),
                "{rendues} rendues"
            );
            rendues += atelier.recolter().len();
        }
        reveils.store(tour + 1, SeqCst);
    }
}
