//! 🐞 437 — la boucle ne fait pas ce que plus personne n'attend.

use super::*;
use crate::agents::outils::Portee;
use crate::agents::sort::Sort;

/// Une IA du nuage demande à écrire pendant un geste de la main ; rend le sort de son appel.
fn demander(boite: &Boite, id: &str) -> (Sort, Receiver<String>) {
    let (envoi, attente) = channel();
    let sort = Sort::default();
    boite.deposer(Demande {
        appel: appel(id),
        reponse: envoi,
        cle: None,
        sort: sort.clone(),
    });
    (sort, attente)
}

fn appel(id: &str) -> Appel {
    Appel {
        id: Json::Nombre(1.0),
        nom: "glucose_poser_texte".into(),
        arguments: Json::objet([("id", Json::from(id)), ("texte", Json::from("x"))]),
        client: "Une IA".into(),
        moderne: false,
        portee: Portee::publique(true),
    }
}

#[test]
fn abandon_437_un_appel_que_plus_personne_n_attend_ne_se_fait_pas() {
    let (mut app, boite) = app_et_boite();
    app.store.begin_live_edit();
    let (parti, _) = demander(&boite, "parti");
    let (reste, reponse) = demander(&boite, "reste");
    app.suivre_les_agents();
    assert!(
        reste.attendu() && app.lancement.agents.attente.len() == 2,
        "le geste les retient"
    );
    parti.abandonner(&appel("parti"));
    app.suivre_les_agents();
    assert_eq!(
        app.lancement.agents.attente.len(),
        1,
        "il sort de la file sans attendre le relâcher"
    );
    app.store.end_live_edit();
    app.suivre_les_agents();
    assert!(!existe(&app, "parti") && existe(&app, "reste"));
    assert!(!en_erreur(&reponse.try_recv().expect("répondu")));
    assert!(
        reste
            .abandonner(&appel("reste"))
            .contains("regarde d'abord"),
        "il a commencé"
    );
}
