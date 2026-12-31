use super::*;

/// Un jour, en millisecondes.
const JOUR: i64 = 86_400_000;

/// Midi, à l'horloge de cette machine : une heure de plus ou de moins n'y change pas la date, l'heure d'été non plus.
fn midi() -> i64 {
    let debut = i64::try_from(minuit(1_798_027_200)).expect("un instant");
    debut * 1000 + JOUR / 2
}

/// Les jours de ces instants, comptés depuis un midi.
fn jours(quand: &[i64]) -> Jours {
    Jours::de(quand.iter().map(|j| midi() + j * JOUR))
}

fn force(j: &Jours, jour: i64) -> f32 {
    j.force(Some(midi() + jour * JOUR))
}

/// Pleine le dernier jour, les trois quarts le jour d'écriture d'avant, et jamais moins de la moitié.
#[test]
fn quand_681_le_dernier_jour_brille_et_le_plus_ancien_garde_la_moitie() {
    let mille: Vec<i64> = (0..1000).collect();
    let j = jours(&mille);
    assert_eq!((force(&j, 999), force(&j, 998)), (1.0, 0.75));
    for i in 1..1000 {
        assert!(
            force(&j, i) > force(&j, i - 1),
            "le jour {i} ne se distingue pas"
        );
    }
    assert!(force(&j, 0) >= 0.5, "{}", force(&j, 0));
    assert!(force(&j, 0) < 0.6, "aveugle : le temps ne se voit pas");
}

/// **Un carnet rouvert après un an** est comme on l'a laissé, et la phrase qu'on y ajoute ne vaut qu'un jour de plus.
#[test]
fn quand_681_une_annee_sans_ecrire_ne_compte_pas() {
    let laisse = jours(&[0, 1, 2]);
    let rouvert = jours(&[0, 1, 2, 400]);
    let suivi = jours(&[0, 1, 2, 3]);
    assert_eq!(force(&laisse, 2), 1.0);
    for jour in [0, 1, 2] {
        assert_eq!(force(&rouvert, jour), force(&suivi, jour), "le jour {jour}");
    }
    assert!(force(&rouvert, 2) > force(&rouvert, 1), "où l'on en était");
}

/// Tout ce qu'on écrit dans une journée brille autant ; l'ordre des nœuds dans le tableau n'y change rien.
#[test]
fn quand_681_une_journee_est_une_journee() {
    let (midi, heure) = (midi(), JOUR / 24);
    let j = Jours::de([midi + heure, midi - JOUR, midi, midi - heure].into_iter());
    assert_eq!(j.0.len(), 2, "{j:?}");
    for t in [midi - heure, midi, midi + heure] {
        assert_eq!(j.force(Some(t)), 1.0);
    }
    assert_eq!(j.force(Some(midi - JOUR)), 0.75);
}

/// Sans date, un texte est d'avant l'histoire ; sans histoire, rien ne pâlit.
#[test]
fn quand_681_sans_date_il_est_le_plus_ancien() {
    let j = jours(&[0, 1]);
    assert!(j.force(None) < force(&j, 0), "plus ancien que tout");
    assert!(j.force(None) >= 0.5);
    assert_eq!(Jours::default().force(None), 1.0);
}
