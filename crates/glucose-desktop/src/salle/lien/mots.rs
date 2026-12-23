//! Ce que le fil dit à la salle en clair, et ce qu'il comprend de son refus (tiré de `lien.rs`).

use crate::agents::json::Json;

pub(super) fn message(paires: Vec<(&str, Json)>) -> String {
    Json::objet(paires).ecrire()
}

/// « Redis-moi tout depuis ce numéro. »
pub(super) fn depuis(n: u64) -> String {
    message(vec![
        ("t", Json::texte("depuis")),
        ("n", Json::Nombre(n as f64)),
    ])
}

/// Un morceau scellé, sous son nom.
pub(super) fn geste(l: &str, o: &str) -> String {
    message(vec![
        ("t", Json::texte("geste")),
        ("l", Json::texte(l)),
        ("o", Json::texte(o)),
    ])
}

/// **Le relais dit que cette salle a été effacée** (fiche 503). Il n'a qu'une façon de le dire : il ferme les
/// connexions, et répond ceci à qui revient — celui qui y était comme l'absent. Le code 410 de HTTP (« parti pour
/// de bon », RFC 9110 § 15.5.11), que lui seul donne en refusant l'ouverture — une panne du réseau
/// dont le texte contiendrait ce nombre n'en est pas une.
pub(super) fn dit_effacee(raison: &str) -> bool {
    raison
        .strip_prefix("le relais refuse l'ouverture : ")
        .is_some_and(|statut| statut.split_whitespace().take(2).any(|mot| mot == "410"))
}
