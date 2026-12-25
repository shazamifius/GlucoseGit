//! Ce qu'on a demandé dans un rideau, et qui arrive après qu'il s'est ouvert ou repris.

use super::super::partager_tests::{
    chez_un_invite, dans_mon_rideau, ici, la_salle_numerote, repondre, MONTRER, REFUS, REPRENDRE,
};
use crate::app::GlucoseApp;
use crate::interactions::endroit::Endroit;
use crate::plateforme::moisson::{Depot, Moisson, Recu};

fn png() -> Vec<u8> {
    let mut pixmap = tiny_skia::Pixmap::new(3, 2).expect("pixmap");
    pixmap.fill(tiny_skia::Color::from_rgba8(30, 200, 30, 255));
    pixmap.encode_png().expect("png")
}

/// Une image du web qu'on vient de lâcher ici, et l'endroit de ce geste.
fn demander(app: &mut GlucoseApp) -> Endroit {
    app.recevoir_le_depot(Depot::EnChemin {
        numero: 7,
        ou: Some((300.0, 400.0)),
        hote: Some("exemple.fr".into()),
    });
    app.endroit((10.0, 10.0))
}

/// Tout arrive : l'image du web, puis un texte collé. Rend combien de lettres partent.
fn tout_arrive(app: &mut GlucoseApp, endroit: &Endroit) -> usize {
    app.store.partager_les_gestes();
    app.store.prendre_les_sortants();
    app.ui.current_toast = None;
    let moisson = Moisson {
        recus: vec![Recu::nouveau("photo.png", png()).expect("un reçu")],
        ..Moisson::default()
    };
    app.recevoir_le_depot(Depot::Pose {
        numero: Some(7),
        moisson: moisson.into(),
    });
    app.poser_a(endroit, |app, board, ou| {
        app.coller_un_texte(board, ou, "un mot à moi");
    });
    app.store.partager_les_gestes();
    app.store.prendre_les_sortants().len()
}

/// Combien de nœuds porte le document, tous tableaux compris.
fn noeuds(app: &GlucoseApp) -> usize {
    let boards = app.store.project.boards.iter();
    boards.map(|b| b.images.len() + b.annotations.len()).sum()
}

/// **Demandé dans un rideau fermé, arrivé quand il est ouvert : rien ne se pose, rien ne part**, et cela se dit. La
/// question a compté ce qui partirait ; ce qui était en chemin n'y était pas.
#[test]
fn endroit_un_rideau_ouvert_entre_temps_ne_recoit_rien() {
    let mut app = dans_mon_rideau(true);
    let endroit = demander(&mut app);
    repondre(&mut app, MONTRER);
    la_salle_numerote(&mut app);
    let avant = noeuds(&app);
    assert!(app.marqueurs_d_arrivee().is_empty(), "aucun marqueur");
    assert_eq!(tout_arrive(&mut app, &endroit), 0, "rien ne part");
    assert_eq!(noeuds(&app), avant);
    let dit = app.ui.toast_message().unwrap_or_default();
    assert!(dit.contains("ouvert aux autres"), "{dit}");
    // Le témoin : la même chose, demandée une fois ouvert, part.
    let endroit = demander(&mut app);
    assert_eq!(tout_arrive(&mut app, &endroit), 2, "aveugle");
}

/// **Demandé dans un rideau ouvert, arrivé quand il est repris : cela s'y pose, et reste ici.** Pendant que la reprise
/// est en route, rien ne s'y pose.
#[test]
fn endroit_un_rideau_repris_entre_temps_garde_ce_qui_arrive() {
    let mut app = dans_mon_rideau(true);
    repondre(&mut app, MONTRER);
    la_salle_numerote(&mut app);
    let ouvert = ici(&app);
    let endroit = demander(&mut app);
    repondre(&mut app, REPRENDRE);
    let en_route = noeuds(&app);
    let essai = app.poser_a(&endroit, |app, board, ou| {
        app.coller_un_texte(board, ou, "trop tôt");
    });
    // Le noyau refuserait aussi, mais après que l'écran a cru poser.
    assert!(essai.is_none(), "rien ne s'essaie pendant la reprise");
    assert_eq!(noeuds(&app), en_route, "la reprise est en route");
    la_salle_numerote(&mut app);
    let ferme = app.store.nom_d_aujourd_hui(&ouvert).expect("repris");
    assert_eq!(app.marqueurs_d_arrivee().len(), 1, "son marqueur le suit");
    let avant = noeuds(&app);
    assert_eq!(tout_arrive(&mut app, &endroit), 0, "rien ne part");
    assert_eq!(noeuds(&app), avant + 2);
    let b = app.store.board(&ferme).expect("le rideau");
    assert_eq!((b.images.len(), b.annotations.len()), (1, 1));
}

/// **Dans le rideau qu'un autre montre, ce qui arrive ne se pose pas**, et la phrase nomme à qui il est.
#[test]
fn endroit_le_rideau_d_un_autre_ne_recoit_rien() {
    let (_rose, mut app, _) = chez_un_invite();
    let endroit = demander(&mut app);
    let avant = app.store.project.clone();
    assert_eq!(tout_arrive(&mut app, &endroit), 0);
    assert_eq!(app.store.project, avant);
    let essai = app.poser_a(&endroit, |_, _, _| ());
    assert!(
        essai.is_none(),
        "rien ne s'essaie dans le rideau d'un autre"
    );
    assert_eq!(app.dire_les_rideaux().as_deref(), Some(REFUS));
}
