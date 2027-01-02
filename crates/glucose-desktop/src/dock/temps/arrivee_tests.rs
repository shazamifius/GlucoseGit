//! Dans un canevas rejoint, un geste d'avant l'arrivée ne se dit jamais fait à l'heure où on l'a reçu.

use super::super::*;

/// Trois gestes reçus en arrivant, deux faits depuis.
fn rejoint() -> TempsUi {
    TempsUi {
        gestes: vec![9_000, 9_500, 10_000, 10_001, 60_000],
        maintenant: 60_000,
        arrivee: Some(10_000),
        ..TempsUi::default()
    }
}

#[test]
fn arrivee_1_un_geste_d_avant_ne_dit_pas_une_fausse_heure() {
    let mut u = rejoint();
    let au = |u: &mut TempsUi, k| {
        u.regarde = Some(k);
        (u.de_quand(), u.detail().concat())
    };
    for k in 0..=3 {
        let (quand, detail) = au(&mut u, k);
        assert_eq!(quand, "avant ton arrivée", "au point {k}");
        let dit = detail.contains("avant ton arrivée, le ");
        assert_eq!(dit, k > 0, "au point {k} : « {detail} »");
    }
    let (quand, detail) = au(&mut u, 4);
    assert_eq!(quand, "il y a 49 s", "un geste d'après a la sienne");
    assert_eq!(detail, "Geste 4 · par toi");

    u.arrivee = None;
    assert_eq!(au(&mut u, 0).0, "au début", "né ici, rien ne change");
    assert_eq!(
        au(&mut u, 1),
        ("il y a 51 s".into(), "Geste 1 · par toi".into())
    );
}

/// **L'histoire ne se relit plus**, le disque plein, pendant qu'on regarde le passé : le panneau se dessine (fiche 759).
#[test]
fn relecture_759_une_histoire_perdue_ne_fait_pas_tomber() {
    let u = TempsUi {
        regarde: Some(2),
        ..TempsUi::default()
    };
    assert_eq!(u.de_quand(), "geste 2");
}
