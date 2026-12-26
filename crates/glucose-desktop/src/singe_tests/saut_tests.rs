//! **La règle du saut** (🐞 369) : retirer une membrane minimisée ne fait sauter aucun nœud sous les yeux. Le coin de ce qu'elle
//! portait se voit encore au même endroit du canevas.
//!
//! Elle ne juge que les gestes qui retirent : un `Ctrl+Z` qui défait la membrane rend ses nœuds à leur place d'avant elle.

use super::gestes_tests::Geste;
use crate::app::GlucoseApp;
use crate::commandes::Commande;
use glucose_core::geometry::Rect;
use glucose_core::membrane_reduite::{boite_dessinee, carte_des_reductions};
use glucose_core::types::{Annotation, Board, MembraneMode};
use winit::keyboard::{Key, NamedKey};

/// Une minimisée, ce qu'elle porte, et le coin où cela se voit.
pub(super) struct Portee {
    membrane: String,
    porte: Vec<String>,
    coin: (f64, f64),
}

fn retire(g: &Geste) -> bool {
    match g {
        Geste::Touche(Key::Named(NamedKey::Delete | NamedKey::Backspace)) => true,
        Geste::Outil(nom, _) => *nom == "glucose_retirer",
        Geste::Commande(n) => {
            let toutes = Commande::toutes();
            toutes.get(n % toutes.len().max(1)) == Some(&Commande::Supprimer)
        }
        _ => false,
    }
}

/// Où se voit du monde le coin de ces nœuds ; rien si l'un d'eux n'est plus là. **Entré dans la minimisée** (`focus`), on les
/// voyait à leur place vraie (🐞 378).
fn coin(b: &Board, ids: &[String], focus: Option<&str>) -> Option<(f64, f64)> {
    let carte = carte_des_reductions(b, focus);
    let boite = |id: &String| -> Option<Rect> {
        let note = b.annotation(id).and_then(|a| Some((a.rect()?, a.encre())));
        let vraie = note
            .map(|(_, encre)| encre)
            .or_else(|| b.image(id).map(|i| i.bounds()))?;
        Some(boite_dessinee(carte.as_ref(), id, vraie))
    };
    let boites: Option<Vec<Rect>> = ids.iter().map(boite).collect();
    let tout = boites?.into_iter().reduce(|a, b| a.union(b))?;
    Some((tout.left, tout.top))
}

/// Ce que portent les minimisées du tableau regardé, avant un geste qui retire.
pub(super) fn avant(app: &GlucoseApp, g: &Geste) -> Vec<Portee> {
    let Some(b) = app.store.active_board().filter(|_| retire(g)) else {
        return Vec::new();
    };
    let minimisee = |a: &&Annotation| matches!(a, Annotation::Membrane { mode, .. } if *mode == MembraneMode::Minimized);
    let portee = |m: &Annotation| {
        // Portée par une autre minimisée, de près ou de loin, celle-ci remet tout à son échelle quand ce qu'elle tient grandit.
        let porteuse = |a: &Annotation| a.membrane_id().and_then(|id| b.annotation(id));
        let mut porteuses = std::iter::successors(porteuse(m), |a| porteuse(a));
        if (porteuses.by_ref().take(b.annotations.len())).any(|a| minimisee(&a)) {
            return None;
        }
        let a_elle = |de: Option<&str>| de == Some(m.id());
        let notes = (b.annotations.iter())
            .filter(|a| a.rect().is_some() && a_elle(a.membrane_id()))
            .map(|a| a.id().to_string());
        let photos = b.images.iter().filter(|i| a_elle(i.membrane_id.as_deref()));
        // Une photo verrouillée ne bouge pas : le reste non plus ne se juge plus d'un bloc.
        if photos.clone().any(|i| i.locked) {
            return None;
        }
        let porte: Vec<String> = notes.chain(photos.map(|i| i.id.clone())).collect();
        let coin = coin(b, &porte, app.store.focus.as_deref())?;
        Some(Portee {
            membrane: m.id().to_string(),
            porte,
            coin,
        })
    };
    (b.annotations.iter().filter(minimisee))
        .filter_map(portee)
        .collect()
}

/// Le premier saut, s'il y en a un.
pub(super) fn un_noeud_saute(app: &GlucoseApp, avant: &[Portee]) -> Option<String> {
    let b = app.store.active_board()?;
    (avant.iter())
        .filter(|p| b.annotation(&p.membrane).is_none())
        .find_map(|p| {
            let (x, y) = coin(b, &p.porte, app.store.focus.as_deref())?;
            let saut = (x - p.coin.0).hypot(y - p.coin.1);
            (saut > 0.5).then(|| {
                format!(
                    "{} partie, {:?} passe de {:?} à {:?}",
                    p.membrane,
                    p.porte,
                    p.coin,
                    (x, y)
                )
            })
        })
}

/// La scène la plus simple : une note loin du coin de sa minimisée, qu'on supprime au clavier.
#[test]
fn singe_369_retirer_une_minimisee_ne_fait_rien_sauter() {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&b, &["welcome-card"]);
    let mut m = Annotation::membrane("m", 100.0, 300.0, 300.0, 300.0);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Minimized;
    }
    app.store.add_annotation(&b, m);
    let mut dedans = Annotation::sticky("dedans", 1500.0, 1200.0, "dedans");
    dedans.set_membrane_id(Some("m".into()));
    app.store.add_annotation(&b, dedans);
    app.store.clear_selection();
    app.store.select_annotation("m".into(), false);
    let g = Geste::Touche(Key::Named(NamedKey::Delete));
    let portees = avant(&app, &g);
    assert_eq!(portees.len(), 1, "la règle la voit");
    g.jouer(&mut app);
    let reste = app.store.active_board().expect("le tableau");
    assert!(reste.annotation("m").is_none(), "partie");
    assert_eq!(un_noeud_saute(&app, &portees), None);
}

/// **Portée de loin** (graine 91496) : une minimisée, une membrane ordinaire, une minimisée. Retirer celle du dedans fait grandir
/// l'ordinaire, et celle du dehors remet tout à son échelle : la règle ne juge que celle du dehors.
#[test]
fn singe_599_une_minimisee_portee_de_loin_ne_se_juge_pas() {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    let membrane = |id: &str, x: f64, dans: Option<&str>, reduite: bool| {
        let mut m = Annotation::membrane(id, x, x, 300.0, 300.0);
        if let Annotation::Membrane { mode, .. } = &mut m {
            *mode = match reduite {
                true => MembraneMode::Minimized,
                false => MembraneMode::Stretched,
            };
        }
        m.set_membrane_id(dans.map(String::from));
        m
    };
    let mut note = Annotation::sticky("note", 1500.0, 1200.0, "note");
    note.set_membrane_id(Some("dedans".into()));
    // Posés tels quels : la porte du document rattacherait « dedans » à celle du dehors.
    let tableau = (app.store.project.boards.iter_mut()).find(|x| x.id == b);
    tableau.expect("le tableau").annotations = vec![
        membrane("dehors", 100.0, None, true),
        membrane("entre", 150.0, Some("dehors"), false),
        membrane("dedans", 200.0, Some("entre"), true),
        note,
    ];
    let g = Geste::Outil("glucose_retirer", r#"{"ids":["dedans"]}"#.into());
    let jugees: Vec<String> = (avant(&app, &g).into_iter()).map(|p| p.membrane).collect();
    assert_eq!(jugees, ["dehors"]);
}
