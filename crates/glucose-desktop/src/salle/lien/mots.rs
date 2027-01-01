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
    refus(raison) == Some("410")
}

/// **Le relais nous refuse** (403) : banni, ou un code qui n'ouvre plus. Il ne redonnerait plus rien.
pub(crate) fn dit_refuse(raison: &str) -> bool {
    refus(raison) == Some("403")
}

/// Le code que le relais donne en refusant l'ouverture : « HTTP/1.1 410 Gone », ou « 410 Gone ».
fn refus(raison: &str) -> Option<&str> {
    let statut = raison.strip_prefix("le serveur refuse l'ouverture : ")?;
    let mut mots = statut.split_whitespace().take(2);
    mots.find(|m| m.len() == 3 && m.bytes().all(|b| b.is_ascii_digit()))
}
