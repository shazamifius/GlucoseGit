//! **Télécharger une adresse hors de Windows** : `ureq`, `rustls` et les racines de Mozilla
//! (note [`decisions/05`](../../../../docs/carnet/decisions/05-LE-RESEAU-HORS-DE-WINDOWS.md)).
//!
//! # Pourquoi une pile embarquée ici, et pas sous Windows
//!
//! Windows porte une pile HTTPS que tous ses programmes partagent, WinHTTP, et Glucose s'en sert
//! (note 02). Linux n'en a pas : chaque distribution a sa bibliothèque TLS, dans sa version, et
//! un AppImage ne peut compter sur aucune. `rustls` est écrite en Rust, les racines de Mozilla
//! voyagent avec le programme — et les mises à jour les renouvellent.
//!
//! Ce module ne décide de rien, comme celui de Windows : il reçoit une adresse déjà découpée et
//! jugée par [`super::sources`], et rend des octets ou la raison de n'en pas rendre.

use super::piste::{redirige, Etape};
use super::sources::Adresse;
use super::{DELAI, NAVIGATEUR};

/// **Les octets que cette adresse rend**, au plus `limite`, ou la raison de n'en pas rendre.
///
/// Seul un `200` compte : une redirection se rend à [`super::piste`], qui juge où elle mène (🐞 220), et tout le reste —
/// une page introuvable, un refus — n'est pas ce qu'on demandait.
pub(super) fn telecharger(adresse: &Adresse, limite: usize) -> Result<Etape, super::Refus> {
    let mut reponse = agent()
        .get(&url(adresse))
        .config()
        .max_redirects(0)
        .build()
        .call()
        .map_err(|e| format!("requete : {e}"))?;
    let statut = reponse.status().as_u16();
    let vers = reponse.headers().get("location");
    if let (true, Some(vers)) = (redirige(statut), vers) {
        let vers = String::from_utf8_lossy(vers.as_bytes()).into_owned();
        return Ok(Etape::Ailleurs(vers));
    }
    if statut != 200 {
        return Err(super::Refus::Statut(statut));
    }
    let octets = reponse
        .body_mut()
        .with_config()
        .limit(limite as u64)
        .read_to_vec()
        .map_err(|e| match e {
            ureq::Error::BodyExceedsLimit(_) => format!("plus de {} Mo", limite / (1024 * 1024)),
            autre => format!("lecture : {autre}"),
        })?;
    Ok(Etape::Octets(octets))
}

/// L'adresse entière, telle qu'`ureq` la prend.
fn url(adresse: &Adresse) -> String {
    let schema = if adresse.securise { "https" } else { "http" };
    format!(
        "{schema}://{}:{}{}",
        adresse.hote, adresse.port, adresse.chemin
    )
}

/// Un agent, avec les délais de chaque étape ; un code de réponse n'est jamais une erreur ici.
fn agent() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_resolve(Some(DELAI))
        .timeout_connect(Some(DELAI))
        .timeout_send_request(Some(DELAI))
        .timeout_recv_response(Some(DELAI))
        .user_agent(NAVIGATEUR)
        .http_status_as_error(false)
        .build();
    ureq::Agent::new_with_config(config)
}

/// **Pose une question à cette adresse et rend la réponse entière** (fiche 129) : son code et
/// son corps, au plus `limite` octets ; la réponse s'attend `requete.attente`.
pub(super) fn echanger(
    adresse: &Adresse,
    requete: &super::Requete,
    limite: usize,
) -> Result<super::Reponse, String> {
    let config = ureq::Agent::config_builder()
        .timeout_resolve(Some(DELAI))
        .timeout_connect(Some(DELAI))
        .timeout_send_request(Some(DELAI))
        .timeout_recv_response(Some(requete.attente))
        .timeout_recv_body(Some(requete.attente))
        .user_agent(NAVIGATEUR)
        .http_status_as_error(false)
        .build();
    let agent = ureq::Agent::new_with_config(config);
    let url = url(adresse);
    let mut reponse = match requete.verbe {
        "GET" => avec(agent.get(&url), requete.en_tetes).call(),
        "POST" => avec(agent.post(&url), requete.en_tetes).send(requete.corps),
        autre => return Err(format!("verbe inconnu : {autre}")),
    }
    .map_err(|e| format!("requete : {e}"))?;
    let statut = reponse.status().as_u16();
    let corps = reponse
        .body_mut()
        .with_config()
        .limit(limite as u64)
        .read_to_vec()
        .map_err(|e| format!("lecture : {e}"))?;
    Ok(super::Reponse { statut, corps })
}

/// La requête, avec ses en-têtes.
fn avec<B>(
    mut requete: ureq::RequestBuilder<B>,
    en_tetes: &[(&str, &str)],
) -> ureq::RequestBuilder<B> {
    for (nom, valeur) in en_tetes {
        requete = requete.header(*nom, *valeur);
    }
    requete
}

/// **Envoie `corps` à cette adresse** (`POST`, en JSON) ou l'efface (`DELETE`), et rend le code
/// de la réponse — la boîte noire qui voyage (fiche 54).
pub(super) fn envoyer(adresse: &Adresse, verbe: &str, corps: &[u8]) -> Result<u16, String> {
    let reponse = match verbe {
        "POST" => agent()
            .post(&url(adresse))
            .header("content-type", "application/json")
            .send(corps),
        "DELETE" => agent().delete(&url(adresse)).call(),
        autre => return Err(format!("verbe inconnu : {autre}")),
    }
    .map_err(|e| format!("requete : {e}"))?;
    Ok(reponse.status().as_u16())
}
