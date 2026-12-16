use super::*;

/// **Une seule loi pour les deux liens** (fiche 371) : ni la porte publique ni la salle ne
/// gardent leur copie de la relance ou du pouls.
#[test]
fn relance_371_une_seule_loi_pour_les_deux_liens() {
    let liens = [
        (
            "la porte publique",
            include_str!("../../agents/publique/lien.rs"),
        ),
        ("la salle", include_str!("../../salle/lien.rs")),
    ];
    for (nom, source) in liens {
        for copie in [
            "const PING",
            "const PONG_MAX",
            "const PAUSE_MAX",
            "pong_attendu",
            "pause * 2",
        ] {
            assert!(
                !source.contains(copie),
                "{nom} garde sa copie : « {copie} »"
            );
        }
    }
}

/// La pause double à chaque échec, jusqu'à la minute ; une connexion la ramène à une seconde.
#[test]
fn relance_371_la_pause_double_puis_repart() {
    let arret = AtomicBool::new(true);
    let mut r = Relance::default();
    let mut vues = Vec::new();
    for _ in 0..8 {
        r.patienter(&arret, None);
        vues.push(r.pause.as_secs());
    }
    assert_eq!(vues, [2, 4, 8, 16, 32, 60, 60, 60]);
    r.relie();
    assert_eq!(r.pause, PAUSE_MIN);
}

/// Un essai pressé coupe la pause, et la série repart de la plus courte.
#[test]
fn relance_371_un_essai_presse_repart_de_la_plus_courte() {
    let arret = AtomicBool::new(true);
    let mut r = Relance::default();
    r.patienter(&arret, None);
    r.patienter(&arret, None);
    let arret = AtomicBool::new(false);
    let presse = AtomicBool::new(true);
    r.patienter(&arret, Some(&presse));
    assert_eq!(r.pause, PAUSE_MIN);
    assert!(!presse.load(Ordering::Relaxed), "le drapeau pris");
}
