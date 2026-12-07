//! RIDEAU-2 — les languettes des rideaux (fiche 277).

use super::*;

const ECRAN: (f32, f32) = (1600.0, 900.0);

fn ui_avec(r: Rideaux) -> UiState {
    UiState {
        rideaux: Some(r),
        ..UiState::default()
    }
}

/// **Les languettes collent au bord droit**, l'une sous l'autre ; un clic sur chacune dit son
/// geste, à côté d'elles le clic continue sa descente.
#[test]
fn rideau_2_les_languettes_au_bord_droit_repondent_au_clic() {
    let ui = ui_avec(Rideaux::d_une_membrane(vec![(
        "tableau-r".into(),
        Some((255, 0, 0)),
    )]));
    let p = places(&ui, ECRAN);
    assert_eq!(p.len(), 2, "le rideau, puis « + »");
    assert!(
        p.iter().all(|b| (b.0 + b.2 - ECRAN.0).abs() < 0.01),
        "collées au bord droit"
    );
    assert!(
        p[1].1 > p[0].1 + p[0].3,
        "l'une sous l'autre, sans se toucher"
    );
    let centre = |b: Boite| (b.0 + b.2 / 2.0, b.1 + b.3 / 2.0);
    assert_eq!(
        clic(centre(p[0]), ECRAN, &ui),
        Some(UiAction::OuvrirLeRideau("tableau-r".into()))
    );
    assert_eq!(
        clic(centre(p[1]), ECRAN, &ui),
        Some(UiAction::CreerUnRideau)
    );
    assert_eq!(clic((p[0].0 - 5.0, p[0].1 + 5.0), ECRAN, &ui), None);
    let retour = ui_avec(Rideaux::d_un_rideau());
    let b = places(&retour, ECRAN)[0];
    assert_eq!(
        clic(centre(b), ECRAN, &retour),
        Some(UiAction::RevenirALaMembrane)
    );
    assert_eq!(
        clic(centre(b), ECRAN, &UiState::default()),
        None,
        "sans rideaux, rien"
    );
}
