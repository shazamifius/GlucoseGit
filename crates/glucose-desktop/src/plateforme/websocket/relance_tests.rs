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

fn arretes() -> Signaux {
    let s = Signaux::default();
    s.arreter();
    s
}

/// La pause double à chaque échec, jusqu'à la minute ; une connexion la ramène à une seconde.
#[test]
fn relance_371_la_pause_double_puis_repart() {
    let arret = arretes();
    let mut r = Relance::default();
    let mut vues = Vec::new();
    for _ in 0..8 {
        r.patienter(&arret);
        vues.push(r.pause.as_secs());
    }
    assert_eq!(vues, [2, 4, 8, 16, 32, 60, 60, 60]);
    r.relie();
    assert_eq!(r.pause, PAUSE_MIN);
}

/// Un essai pressé coupe la pause, et la série repart de la plus courte.
#[test]
fn relance_371_un_essai_presse_repart_de_la_plus_courte() {
    let arret = arretes();
    let mut r = Relance::default();
    r.patienter(&arret);
    r.patienter(&arret);
    let signaux = Signaux::default();
    signaux.presser();
    r.patienter(&signaux);
    assert_eq!(r.pause, PAUSE_MIN);
    assert!(!signaux.prendre_la_presse(), "le drapeau pris");
}

/// **Un signal réveille la pause qui dort** (fiche 383) : levé par un autre fil pendant une
/// pause de cinq secondes, l'arrêt comme l'essai pressé la finissent avant son terme. Sans
/// réveil, elle irait jusqu'au bout.
#[test]
fn relance_383_un_signal_reveille_la_pause() {
    for signal in [Signaux::arreter as fn(&Signaux), Signaux::presser] {
        let signaux = std::sync::Arc::new(Signaux::default());
        let mut r = Relance {
            pause: Duration::from_secs(5),
        };
        let autre = std::sync::Arc::clone(&signaux);
        let fil = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            signal(&autre);
        });
        let debut = Instant::now();
        r.patienter(&signaux);
        assert!(debut.elapsed() < Duration::from_secs(5), "réveillée");
        fil.join().expect("le fil");
    }
}

/// **Plus aucun guet** : la pause ne dort plus par tranches.
#[test]
fn relance_383_la_pause_ne_guette_plus() {
    let source = include_str!("relance.rs");
    for guet in ["const GUET", "thread::sleep"] {
        assert!(!source.contains(guet), "« {guet} »");
    }
}
