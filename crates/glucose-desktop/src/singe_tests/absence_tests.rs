//! **Le singe s'absente d'une salle, et y revient** (🐞 421, fiche 617) : ce qu'un autre a fait pendant ce temps se pose geste par
//! geste, et l'écran doit le voir. La salle est ici, en mémoire : une base, puis les gestes de l'autre, tels qu'il les enverrait.

use crate::app::GlucoseApp;
use glucose_core::hasard::Hasard;
use glucose_core::store::journal::par_propriete::Lecture;
use glucose_core::store::journal::partage::GestePartage;
use glucose_core::store::journal::Main;
use glucose_core::store::participation::Envoi;
use glucose_core::store::{CeQueLaSalleGarde, Manquee, Store};
use glucose_core::types::{Annotation, BoardImage, Project};
use std::cell::{Cell, RefCell};

thread_local! {
    /// La salle quittée : le document qui y était, et sa base.
    static QUITTEE: RefCell<Option<(String, Project)>> = const { RefCell::new(None) };
    /// Il vient d'entrer dans une salle, ou d'y revenir.
    static VOYAGE: Cell<bool> = const { Cell::new(false) };
}

/// Vient-il de partir ou de revenir ? Son histoire a changé de départ : `Ctrl+Z` n'y rend plus celui d'avant.
pub(super) fn a_voyage() -> bool {
    VOYAGE.take()
}

/// Une partie neuve n'a quitté aucune salle.
pub(super) fn oublier() {
    QUITTEE.set(None);
}

/// Un geste ouvert, une saisie, le passé : le document ne change pas de lieu à ce moment-là.
fn occupe(app: &GlucoseApp) -> bool {
    app.store.in_live_edit() || app.editing_session.is_some() || app.disque.voyage.is_some()
}

/// Le document entre dans une salle neuve, et s'en va : ce que les autres y feront l'attend.
pub(super) fn partir(app: &mut GlucoseApp) {
    if occupe(app) || !app.store.partager_ce_canevas("a1") {
        return;
    }
    let base = (app.store.prendre_les_sortants().into_iter()).find_map(|s| match s.envoi {
        Envoi::Base(b) => Some(*b),
        _ => None,
    });
    app.store.quitter_le_partage();
    VOYAGE.set(true);
    QUITTEE.set(base.map(|b| (app.store.identite.clone(), b)));
}

/// **Il revient** dans la salle quittée, où un autre a travaillé. Rend vrai s'il est revenu.
pub(super) fn revenir(app: &mut GlucoseApp, graine: u64) -> bool {
    let quittee = QUITTEE.with_borrow(Clone::clone);
    let Some((_, base)) = quittee.filter(|(id, _)| *id == app.store.identite && !occupe(app))
    else {
        return false;
    };
    let gestes = d_un_autre(&base, graine);
    let manquees: Vec<Manquee> = (gestes.iter())
        .map(|(n, _)| Manquee {
            n: *n,
            id: format!("b1-{n}"),
            main: Main::Participant {
                nom: "Un autre".into(),
                marque: "b1".into(),
            },
        })
        .collect();
    let salle = CeQueLaSalleGarde {
        base: &base,
        gestes: &gestes,
        n: gestes.last().map_or(1, |g| g.0),
        manquees: &manquees,
        deja: &[],
        miennes: &[],
    };
    let retenu = Some((1, Lecture::ParChamp));
    let revenu = app.store.revenir_dans_la_salle(salle, retenu, "a1", true);
    app.sonder();
    // Il en repart aussitôt : la partie continue seule, et peut repartir d'ici.
    app.store.quitter_le_partage();
    oublier();
    VOYAGE.set(true);
    revenu.is_some()
}

/// Ce qu'un autre a fait dans la salle, un à six gestes, tels qu'il les enverrait.
fn d_un_autre(base: &Project, graine: u64) -> Vec<(u64, GestePartage)> {
    let mut autre = Store::new("autre");
    autre.appareil = "appareilb1".into();
    autre.load_project(base.clone());
    assert!(autre.rejoindre("b1", true, 1), "l'autre entre");
    let mut h = Hasard::de(graine);
    for n in 0..1 + h.sous(6) {
        un_geste(&mut autre, &mut h, n);
        autre.partager_les_gestes();
    }
    let partis = autre.prendre_les_sortants().into_iter();
    let gestes = partis.filter_map(|s| match s.envoi {
        Envoi::Geste(g) => Some(g),
        _ => None,
    });
    (2..).zip(gestes).collect()
}

fn un_geste(s: &mut Store, h: &mut Hasard, n: usize) {
    let Some(board) = s.active_board() else {
        return;
    };
    let tableau = board.id.clone();
    let textes: Vec<String> = board
        .annotations
        .iter()
        .map(|a| a.id().to_string())
        .collect();
    let photos: Vec<String> = board.images.iter().map(|i| i.id.clone()).collect();
    let (x, y) = (h.reel() * 1600.0 - 800.0, h.reel() * 1200.0 - 600.0);
    match (
        h.sous(6),
        h.choisir(&textes).cloned(),
        h.choisir(&photos).cloned(),
    ) {
        (2, Some(id), _) => s.remove_annotations(&tableau, &[&id]),
        (3, Some(id), _) => {
            s.select_annotation(id, false);
            s.move_selected(&tableau, x, y);
        }
        (4, _, Some(id)) => s.remove_images(&tableau, &[&id]),
        (5, _, _) => s.add_image(
            &tableau,
            BoardImage::new(format!("b1-i{n}"), x, y, 120.0, 90.0),
        ),
        _ => s.add_annotation(
            &tableau,
            Annotation::text(format!("b1-t{n}"), x, y, "un mot d'un autre"),
        ),
    }
}

/// **Le mal du 🐞 419, joué par le singe** : l'autre pose des textes pendant l'absence, et l'index de l'écran les a au retour.
#[test]
fn bug_421_ce_qu_un_autre_a_pose_se_voit_au_retour() {
    use super::gestes_tests::Geste as G;
    let pose = r#"{"id":"m0","texte":"Une note","x":-515,"y":126}"#.to_string();
    let mut revenus = 0;
    for graine in 0..12 {
        let gestes = [
            G::Outil("glucose_poser_texte", pose.clone()),
            G::Partir,
            G::Peindre,
            G::Revenir(graine),
        ];
        // L'épreuve serait aveugle si rien n'arrivait.
        oublier();
        let mut app = GlucoseApp::new();
        gestes[..3].iter().for_each(|g| g.jouer(&mut app));
        assert!(revenir(&mut app, graine), "graine {graine} : il revient");
        let d_un_autre = |a: &Annotation| a.id().starts_with("b1-");
        let board = app.store.active_board().expect("un tableau");
        revenus += board.annotations.iter().filter(|a| d_un_autre(a)).count();
        if let Some(c) = super::jouer(&gestes) {
            panic!("graine {graine} : « {} » — {}", c.regle, c.detail);
        }
    }
    assert!(revenus > 6, "{revenus} textes d'un autre seulement");
}
