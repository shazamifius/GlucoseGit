//! 🐞 437 — un appel se commence ou s'abandonne, jamais les deux, et l'IA lit lequel.

use super::*;
use crate::agents::outils::Portee;

fn appel(nom: &str) -> Appel {
    Appel {
        id: Json::Nombre(7.0),
        nom: nom.into(),
        arguments: Json::Nul,
        client: "Une IA".into(),
        moderne: false,
        portee: Portee::publique(true),
    }
}

#[test]
fn sort_1_abandonne_d_abord_il_ne_se_commence_plus() {
    let sort = Sort::default();
    assert!(sort.attendu());
    let dit = sort.abandonner(&appel("glucose_poser_texte"));
    assert!(
        dit.contains("n'est pas faite") && dit.contains("\"id\":7"),
        "{dit}"
    );
    assert!(!sort.attendu() && !sort.commencer());
}

#[test]
fn sort_1_commence_d_abord_l_ia_regarde_avant_de_refaire() {
    let sort = Sort::default();
    assert!(sort.commencer());
    let dit = sort.abandonner(&appel("glucose_poser_texte"));
    assert!(dit.contains("regarde d'abord"), "{dit}");
    // Relire ne fait rien deux fois.
    let dit = sort.abandonner(&appel("glucose_lire"));
    assert!(
        dit.contains("cette lecture") && !dit.contains("regarde"),
        "{dit}"
    );
}

#[test]
fn sort_1_une_connexion_coupee_n_attend_plus_rien() {
    let coupee = Arc::default();
    let (en_route, dans_la_file) = (Sort::par(&coupee), Sort::par(&coupee));
    assert!(en_route.commencer());
    coupee.store(true, Ordering::SeqCst);
    assert!(!dans_la_file.commencer(), "il attendait son tour");
    assert!(
        Sort::default().commencer(),
        "une autre connexion n'y perd rien"
    );
}
