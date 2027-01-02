//! « Coller » paraît, disparaît, et rien d'autre ne bouge.

use super::super::{covers, layout_context_menu, ContextMenu, MenuAction, MenuRow};
use crate::typography::Typography;
use crate::ui::onglets::MenuDesOnglets;
use crate::ui::UiState;
use glucose_core::store::Store;
use glucose_core::types::Annotation;

type Rect = (f32, f32, f32, f32);

/// Un tableau où rien n'est choisi, et de quoi annuler.
fn tableau() -> Store {
    let mut store = Store::new("coller");
    let b = store.project.active_board_id.clone();
    store.add_annotation(&b, Annotation::text("t", 0.0, 0.0, "x"));
    store.clear_selection();
    store
}

fn lignes(m: &ContextMenu) -> Vec<(MenuAction, Rect)> {
    let item = |r: &MenuRow| match r {
        MenuRow::Item { action, rect, .. } => Some((*action, *rect)),
        MenuRow::Separator { .. } => None,
    };
    m.rows.iter().filter_map(item).collect()
}

/// **Les autres lignes sont à la même place, avec et sans « Coller »** : partout dans l'écran, à la souris comme au doigt, sur un petit
/// téléphone, couché, et sur un bureau. Il est au-dessus d'elles, et rien ne sort de ce que le système laisse.
#[test]
fn coller_744_les_autres_lignes_ne_bougent_pas() {
    let (store, typo) = (tableau(), Typography::new());
    let ecrans = [
        ((720.0, 1_280.0), 2.0),
        ((1_080.0, 2_400.0), 2.625),
        ((2_400.0, 1_080.0), 2.625),
        ((1_440.0, 900.0), 1.0),
    ];
    for ((l, h), echelle) in ecrans {
        for doigt in [false, true] {
            for (i, j) in (0..=4).flat_map(|i| (0..=10).map(move |j| (i, j))) {
                let at = (l * i as f32 / 4.0, h * j as f32 / 10.0);
                let mut ui = UiState {
                    scale_factor: echelle,
                    ..UiState::default()
                };
                (ui.marges.haut, ui.marges.bas) = (40.0, 30.0);
                let mut menu = |a_coller| {
                    ui.a_coller = a_coller;
                    let m = layout_context_menu(
                        &store,
                        (&typo, &ui),
                        (at, None),
                        (l, h),
                        echelle,
                        doigt,
                    );
                    m.expect("un menu")
                };
                let (avec, sans) = (menu(Some(true)), menu(Some(false)));
                let (les_siennes, autres) = (lignes(&avec), lignes(&sans));
                let (coller, reste) = les_siennes.split_first().expect("des lignes");
                let quoi = format!("{l} × {h}, doigt {doigt}, ouvert en {at:?}");
                assert_eq!(coller.0, MenuAction::Paste, "{quoi}");
                assert_eq!(reste, autres, "{quoi}");
                assert!(autres.iter().all(|(a, _)| *a != MenuAction::Paste));
                let bas_de_coller = coller.1 .1 + coller.1 .3;
                for (_, (x, y, w, t)) in &les_siennes {
                    assert!(*y >= 40.0 && y + t <= h - 30.0 + 0.01, "{quoi} : {y} + {t}");
                    assert!(*x >= 0.0 && x + w <= l + 0.01, "{quoi}");
                    assert!(covers(&avec, x + w / 2.0, y + t / 2.0), "{quoi}");
                }
                assert!(autres.iter().all(|(_, r)| r.1 >= bas_de_coller), "{quoi}");
            }
        }
    }
}

/// **Il n'est en tête que dans le menu du vide** : ni sur un choix, ni sur un onglet, ni dans un champ, qui a le sien. Et là où le système
/// ne dit rien, il reste où il était : ce qui marchait ne se retire pas.
#[test]
fn coller_744_en_tete_du_vide_seulement() {
    let (mut store, typo) = (tableau(), Typography::new());
    let lire = |store: &Store, a_coller, menu: Option<&MenuDesOnglets>| {
        let ui = UiState {
            a_coller,
            ..UiState::default()
        };
        let m = layout_context_menu(
            store,
            (&typo, &ui),
            ((400.0, 400.0), menu),
            (1_440.0, 900.0),
            1.0,
            false,
        );
        let actions = lignes(&m.expect("un menu")).into_iter().map(|(a, _)| a);
        actions.collect::<Vec<_>>()
    };
    let rang = |l: Vec<MenuAction>| l.iter().position(|a| *a == MenuAction::Paste);
    assert_eq!(rang(lire(&store, Some(true), None)), Some(0));
    assert_eq!(rang(lire(&store, Some(false), None)), None);
    assert!(rang(lire(&store, None, None)).is_some_and(|r| r > 3));
    let champ = MenuDesOnglets::Champ;
    for a_coller in [None, Some(true), Some(false)] {
        assert_eq!(lire(&store, a_coller, Some(&champ)), [MenuAction::Paste]);
        let onglet = MenuDesOnglets::Sur(store.project.active_board_id.clone());
        assert_eq!(rang(lire(&store, a_coller, Some(&onglet))), None);
    }
    store.select_annotation("t".into(), false);
    for a_coller in [None, Some(true), Some(false)] {
        assert_eq!(rang(lire(&store, a_coller, None)), None);
    }
}
