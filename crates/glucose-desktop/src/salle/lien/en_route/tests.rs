//! Ce qui est en route, et ce qui n'attend plus.

use super::*;

/// Rien en route : tout est là. Une lettre confiée attend ; revenue, c'est la suivante qu'on attend.
#[test]
fn en_route_641_tout_est_arrive_quand_chaque_lettre_est_revenue() {
    let en_route = EnRoute::default();
    assert!(en_route.tout_arrive(Duration::ZERO));
    en_route.confier("a-1");
    en_route.confier("a-2");
    en_route.revenue("a-1");
    assert!(!en_route.tout_arrive(Duration::ZERO));
    let autre = en_route.clone();
    let fil = std::thread::spawn(move || autre.tout_arrive(Duration::from_secs(20)));
    en_route.revenue("a-2");
    assert!(fil.join().expect("fini"), "l'autre l'apprend");
}

/// **Le fil arrêté, plus rien ne reviendra** : celui qui attend l'apprend tout de suite, et sait qu'il en manque.
#[test]
fn en_route_641_le_fil_arrete_n_a_pas_tout_rendu() {
    let en_route = EnRoute::default();
    en_route.confier("a-1");
    let autre = en_route.clone();
    let debut = Instant::now();
    let fil = std::thread::spawn(move || autre.tout_arrive(Duration::from_secs(20)));
    en_route.finir();
    assert!(!fil.join().expect("fini"));
    assert!(
        debut.elapsed() < Duration::from_secs(10),
        "sans attendre son délai"
    );
}
