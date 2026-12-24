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

use super::mandataire::{self, Mandataire};
use super::piste::{redirige, Etape};
use super::politique::Passe;
use super::sources::Adresse;
use super::{DELAI, NAVIGATEUR};

/// **Les octets que cette adresse rend**, au plus `limite`, ou la raison de n'en pas rendre.
///
/// Seul un `200` compte : une redirection se rend à [`super::piste`], qui juge où elle mène (🐞 220), et tout le reste —
/// une page introuvable, un refus — n'est pas ce qu'on demandait.
pub(super) fn telecharger(
    adresse: &Adresse,
    limite: usize,
    passe: &Passe,
) -> Result<Etape, super::Refus> {
    let mut reponse = agent(adresse, DELAI, passe)?
        .get(&url(adresse))
        .config()
        .max_redirects(0)
        .build()
        .call()
        .map_err(|e| raison(&e, adresse, passe))?;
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

/// Ce mandataire, tel que la bibliothèque le prend : la décision est déjà prise.
pub(super) fn relayer(m: &Mandataire) -> Result<ureq::Proxy, String> {
    let sorte = match m.securise {
        true => ureq::ProxyProtocol::Https,
        false => ureq::ProxyProtocol::Http,
    };
    let mut p = ureq::Proxy::builder(sorte).host(&m.hote).port(m.port);
    if let Some((nom, mot)) = m.identite() {
        p = p.username(nom).password(mot);
    }
    p.build()
        .map_err(|_| format!("le mandataire {m:?} ne se règle pas"))
}

/// Un agent pour cette adresse, par le mandataire du poste s'il y en a un, avec les délais de chaque étape — la réponse
/// s'attend `attente` ; un code de réponse n'est jamais une erreur ici.
fn agent(
    adresse: &Adresse,
    attente: std::time::Duration,
    _: &Passe,
) -> Result<ureq::Agent, String> {
    let par = mandataire::pour(adresse)?;
    let config = ureq::Agent::config_builder()
        .timeout_resolve(Some(DELAI))
        .timeout_connect(Some(DELAI))
        .timeout_send_request(Some(DELAI))
        .timeout_recv_response(Some(attente))
        .user_agent(NAVIGATEUR)
        .http_status_as_error(false)
        // Toujours dit, même sans mandataire : sinon la bibliothèque relit l'environnement à sa façon.
        .proxy(par.as_ref().map(relayer).transpose()?)
        .tls_config(confiance())
        .build();
    Ok(ureq::Agent::new_with_config(config))
}

/// **Qui l'on croit** : Mozilla ; sous Linux, les certificats de cet ordinateur s'il l'a choisi. Relu à chaque demande.
fn confiance() -> ureq::tls::TlsConfig {
    #[cfg(target_os = "linux")]
    if let Some(racines) = super::certificats::choisies() {
        let certificats = racines.certificats().iter();
        let siens = certificats.map(|c| ureq::tls::Certificate::from_der(c).to_owned());
        return ureq::tls::TlsConfig::builder()
            .root_certs(siens.into())
            .build();
    }
    ureq::tls::TlsConfig::default()
}

/// **Pourquoi la demande n'a pas abouti** ; une autorité inconnue se signale d'abord.
fn raison(e: &ureq::Error, adresse: &Adresse, passe: &Passe) -> String {
    #[cfg(target_os = "linux")]
    if autorite_inconnue(e) {
        super::certificats::signaler(adresse, passe);
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (adresse, passe);
    format!("requete : {e}")
}

#[cfg(target_os = "linux")]
fn autorite_inconnue(e: &ureq::Error) -> bool {
    match e {
        ureq::Error::Io(e) => super::certificats::autorite_inconnue(e),
        ureq::Error::Rustls(e) => super::certificats::autorite_inconnue(e),
        _ => false,
    }
}

/// **Pose une question à cette adresse et rend la réponse entière** : son code et
/// son corps, au plus `limite` octets ; la réponse s'attend `requete.attente`.
pub(super) fn echanger(
    adresse: &Adresse,
    requete: &super::Requete,
    limite: usize,
    passe: &Passe,
) -> Result<super::Reponse, String> {
    let agent = agent(adresse, requete.attente, passe)?;
    let url = url(adresse);
    let mut reponse = match requete.verbe {
        "GET" => avec(agent.get(&url), requete.en_tetes).call(),
        "POST" => avec(agent.post(&url), requete.en_tetes).send(requete.corps),
        autre => return Err(format!("verbe inconnu : {autre}")),
    }
    .map_err(|e| raison(&e, adresse, passe))?;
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
/// de la réponse — la boîte noire qui voyage.
pub(super) fn envoyer(
    adresse: &Adresse,
    verbe: &str,
    corps: &[u8],
    passe: &Passe,
) -> Result<u16, String> {
    let reponse = match verbe {
        "POST" => agent(adresse, DELAI, passe)?
            .post(&url(adresse))
            .header("content-type", "application/json")
            .send(corps),
        "DELETE" => agent(adresse, DELAI, passe)?.delete(&url(adresse)).call(),
        autre => return Err(format!("verbe inconnu : {autre}")),
    }
    .map_err(|e| raison(&e, adresse, passe))?;
    Ok(reponse.status().as_u16())
}
