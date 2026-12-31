//! **Le guichet de la porte** : OAuth 2.1, tel que la spécification MCP le demande (fiche 116) —
//! chaque Glucose est **son propre serveur d'autorisation** ; le relais ne fait que passer.
//!
//! # Le chemin d'un accord
//!
//! 1. L'IA ouvre la page d'accord du relais ; la page envoie ses paramètres ici
//!    ([`demander`]) : qui demande — vérifié par son document d'identité (CIMD) ou par son
//!    inscription (DCR) —, et le défi PKCE. Le guichet tire un **code à trois chiffres**, que la
//!    page affiche et que Glucose montre dans sa question.
//! 2. Dans Glucose, l'utilisateur répond : *Lire et écrire*, *Lire seulement*, *Refuser*.
//! 3. La page, qui attend ([`attendre`]), reçoit l'adresse de retour : un code d'autorisation à
//!    usage unique, ou le refus.
//! 4. L'IA échange le code contre une clé d'accès ([`echanger`]), en prouvant qu'elle tient le
//!    secret dont le défi était l'empreinte (PKCE, S256). La clé ne se garde ici que par son
//!    empreinte, et vaut **jusqu'à ce que l'utilisateur la retire** (B1) : ni expiration, ni
//!    clé de rafraîchissement — un Glucose fermé ne pourrait pas en rafraîchir une.
//!
//! Ce module est pur : le temps et le document d'identité lui sont donnés.

use super::accords::{empreinte, Accord, Droits, Duree, Etat, Passage};
use super::Adresses;
use crate::agents::json::Json;
use crate::plateforme::sources::{decouper, Adresse};
use glucose_core::encodage::{base64, base64_adresse};
use glucose_core::hash::sha256;
use std::time::{Duration, Instant};

/// La vie d'une demande d'accès et d'un code d'autorisation : dix minutes au plus (RFC 6749
/// § 4.1.2).
pub const DUREE: Duration = Duration::from_secs(600);
/// Les demandes qui attendent en même temps. Au-delà, la plus vieille **de celles que l'utilisateur n'a pas encore vues** cède
/// sa place : un flot de fausses demandes ne chasse jamais celle qu'il lit, et n'empêche pas la vraie d'entrer (🐞 308).
/// Une demande déjà refusée la cède avant toutes : sa page n'a plus qu'un refus à y lire (TUES-1).
const ATTENTES_MAX: usize = 8;
/// Le nom qu'un client se donne, au plus : il s'affiche dans une question.
const NOM_MAX: usize = 32;
/// Ce que lit une IA dont l'adresse de retour ne convient pas.
const RETOURS: &str = "des adresses de retour https://, ou de cet ordinateur";

/// **Qui demande**, vérifié autant qu'on le peut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    pub id: String,
    pub nom: String,
    /// Le domaine d'où il vient : celui de son document d'identité, ou de son adresse de retour.
    pub hote: String,
    /// L'adresse de retour de cette demande.
    pub retour: String,
}

impl Client {
    /// **Glucose a-t-il vérifié d'où elle vient ?** Son document d'identité a été lu à son domaine ; une inscription,
    /// c'est l'IA qui l'écrit, son nom compris.
    pub fn verifiee(&self) -> bool {
        self.id.starts_with("https://")
    }

    /// L'accord ira-t-il à un programme de l'ordinateur d'où l'utilisateur le demande ?
    pub fn sur_place(&self) -> bool {
        boucle_locale(&self.retour)
    }
}

/// Ce que l'utilisateur a répondu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Issue {
    Attente,
    Accordee(Droits, Duree),
    Refusee,
}

/// **Une demande d'accès** qui attend sa réponse dans Glucose.
#[derive(Debug, Clone)]
pub struct Autorisation {
    pub demande: String,
    /// Ce que montre sa page, et que l'on tape dans Glucose (CODE-TAPE-1).
    pub code_affiche: String,
    pub client: Client,
    defi: String,
    etat_client: Option<String>,
    /// La question est posée dans Glucose (elle ne l'est qu'une fois).
    pub posee: bool,
    pub issue: Issue,
    nee: Instant,
}

/// Un code d'autorisation donné, que l'IA n'a pas encore échangé.
struct Code {
    empreinte: String,
    demande: String,
    client: Client,
    droits: Droits,
    duree: Duree,
    defi: String,
    ne: Instant,
}

/// **Le guichet** : l'état gardé, et ce qui est en route.
pub struct Guichet {
    pub etat: Etat,
    pub autorisations: Vec<Autorisation>,
    codes: Vec<Code>,
    /// Chaque clé donnée ici depuis l'ouverture de la porte, par son empreinte, et la demande qui l'a obtenue.
    pub(super) donnees: Vec<(String, String)>,
    /// Celui d'un canevas partagé lit ses accès dans son registre, et les y inscrit.
    pub(super) canevas: Option<super::canevas::DuCanevas>,
}

/// **Un refus**, à la forme d'OAuth (RFC 6749 § 5.2).
#[derive(Debug, Clone, PartialEq)]
pub struct Refus {
    pub statut: u16,
    pub code: &'static str,
    pub description: String,
}

fn refus(statut: u16, code: &'static str, description: impl Into<String>) -> Refus {
    Refus {
        statut,
        code,
        description: description.into(),
    }
}

impl Guichet {
    pub fn nouveau(etat: Etat) -> Self {
        Self {
            etat,
            autorisations: Vec::new(),
            codes: Vec::new(),
            donnees: Vec::new(),
            canevas: None,
        }
    }

    /// **Retire la porte à cette IA**, et ce qu'elle tient en route : un accord donné, pas encore
    /// échangé, lui rendrait une clé.
    pub fn retirer(&mut self, client_id: &str) -> Option<Accord> {
        self.autorisations
            .retain(|a| a.client.id != client_id || !matches!(a.issue, Issue::Accordee(..)));
        self.codes.retain(|c| c.client.id != client_id);
        self.etat.retirer(client_id)
    }

    fn oublier_le_perime(&mut self, maintenant: Instant) {
        self.autorisations
            .retain(|a| maintenant.duration_since(a.nee) < DUREE);
        self.codes
            .retain(|c| maintenant.duration_since(c.ne) < DUREE);
    }
}

/// **Une adresse qu'une IA donne**, d'elle-même ou de son retour, lue comme le navigateur la suivra ; rien, si elle peut
/// mener ailleurs que là où elle le dit (`https://claude.ai:443@ailleurs.exemple/`, 🐞 307). Un fragment n'y a pas sa
/// place (RFC 6749 § 3.1.2), et un nom de domaine s'y écrit en ASCII : le « с » cyrillique ne passe pas pour un « c ».
fn adresse_d_une_ia(adresse: &str) -> Option<Adresse> {
    let propre = |o: u8| o.is_ascii_graphic() && !b"\\#".contains(&o);
    let d_un_hote = |o: u8| o.is_ascii_alphanumeric() || b"-._[:]".contains(&o);
    let lue = adresse.bytes().all(propre).then(|| decouper(adresse))??;
    lue.hote.bytes().all(d_un_hote).then_some(lue)
}

/// Le domaine d'une adresse `http(s)://domaine[:port]/…`.
fn hote_de(adresse: &str) -> Option<String> {
    adresse_d_une_ia(adresse).map(|a| a.hote)
}

/// Une adresse de retour sur cet ordinateur (RFC 8252 § 7.3) : `http`, un hôte de boucle.
fn boucle_locale(adresse: &str) -> bool {
    adresse_d_une_ia(adresse).is_some_and(|a| {
        !a.securise && matches!(a.hote.as_str(), "localhost" | "127.0.0.1" | "[::1]")
    })
}

/// **Où un accord a le droit d'aller** : à une adresse chiffrée, ou à cet ordinateur. L'inscription le vérifie, et chaque
/// demande de nouveau : c'est l'IA qui écrit son inscription, elle ne prouve rien.
fn retour_valable(adresse: &str) -> bool {
    adresse_d_une_ia(adresse).is_some_and(|a| a.securise) || boucle_locale(adresse)
}

fn exiger_un_retour_valable(adresse: &str) -> Result<(), Refus> {
    let bon = retour_valable(adresse).then_some(());
    bon.ok_or_else(|| refus(400, "invalid_request", RETOURS))
}

/// L'adresse sans son port : deux retours de boucle locale se comparent ainsi.
fn sans_port(adresse: &str) -> Option<(String, String)> {
    adresse_d_une_ia(adresse).map(|a| (a.hote, a.chemin))
}

/// **Le retour demandé est-il celui que le client a déclaré ?** Exactement — ou, sur cet
/// ordinateur, au port près (Claude Code tire le sien à chaque session).
fn retour_permis(declare: &str, demande: &str) -> bool {
    declare == demande
        || (boucle_locale(declare)
            && boucle_locale(demande)
            && sans_port(declare) == sans_port(demande))
}

/// **Un nom venu d'ailleurs, tel qu'une phrase de Glucose peut le dire** : ni guillemet, qui le ferait finir avant
/// l'heure et continuer la phrase, ni caractère invisible, qui la ferait lire à l'envers. D'un seul espace.
pub(crate) fn lisible(nom: &str) -> String {
    const INVISIBLES: [std::ops::RangeInclusive<char>; 11] = [
        '\u{ad}'..='\u{ad}',
        '\u{61c}'..='\u{61c}',
        '\u{115f}'..='\u{1160}',
        '\u{180b}'..='\u{180e}',
        '\u{200b}'..='\u{200f}',
        '\u{2028}'..='\u{202e}',
        '\u{2060}'..='\u{206f}',
        '\u{3164}'..='\u{3164}',
        '\u{feff}'..='\u{feff}',
        '\u{ffa0}'..='\u{ffa0}',
        '\u{e0000}'..='\u{e0fff}',
    ];
    let invisible = |c: char| INVISIBLES.iter().any(|r| r.contains(&c));
    let lisible: String = (nom.chars())
        .filter(|c| !"«»".contains(*c) && !invisible(*c))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let mots: Vec<&str> = lisible.split_whitespace().collect();
    mots.join(" ")
}

/// **Le nom qu'une IA se donne** : lisible, et sans parenthèse. L'adresse que Glucose a vérifiée s'écrit entre les
/// siennes, « Claude (claude.ai) » s'inventerait la sienne. Court : un long nom cachait l'adresse qui le suit
/// (fiche 560).
fn nom_borne(nom: &str) -> String {
    let nom = lisible(nom).replace('(', "[").replace(')', "]");
    let court: String = nom.chars().take(NOM_MAX).collect();
    court.trim_end().to_string()
}

/// **Qui demande** : son identité, vérifiée par son document (CIMD) ou par l'inscription que ce
/// guichet lui a donnée (DCR). `chercher` rend le document d'une adresse.
pub fn client_de(
    params: &Json,
    chercher: &dyn Fn(&str) -> Result<String, String>,
) -> Result<Client, Refus> {
    let texte = |c: &str| params.get(c).and_then(Json::as_str);
    let (Some(id), Some(retour)) = (texte("client_id"), texte("redirect_uri")) else {
        return Err(refus(
            400,
            "invalid_request",
            "client_id et redirect_uri sont requis",
        ));
    };
    exiger_un_retour_valable(retour)?;
    let (nom, hote, retours) = if id.starts_with("https://") {
        // La raison ne repart pas : l'adresse vient du client, et ce que Glucose a vu en la
        // suivant ne le regarde pas.
        let document = chercher(id)
            .map_err(|_| refus(400, "invalid_client", "document d'identité introuvable"))?;
        let d = Json::lire(&document)
            .map_err(|_| refus(400, "invalid_client", "document d'identité illisible"))?;
        if d.get("client_id").and_then(Json::as_str) != Some(id) {
            return Err(refus(
                400,
                "invalid_client",
                "le document ne dit pas ce client_id",
            ));
        }
        let hote =
            hote_de(id).ok_or_else(|| refus(400, "invalid_client", "client_id sans domaine"))?;
        let nom = d
            .get("client_name")
            .and_then(Json::as_str)
            .unwrap_or(&hote)
            .to_string();
        (nom, hote, textes(d.get("redirect_uris")))
    } else if let Some(charge) = id.strip_prefix("dcr:") {
        let inscrit = base64(charge)
            .and_then(|o| String::from_utf8(o).ok())
            .and_then(|t| Json::lire(&t).ok())
            .ok_or_else(|| refus(400, "invalid_client", "inscription illisible"))?;
        let nom = inscrit
            .get("nom")
            .and_then(Json::as_str)
            .unwrap_or("une IA")
            .to_string();
        let hote = hote_de(retour).unwrap_or_default();
        (nom, hote, textes(inscrit.get("retours")))
    } else {
        return Err(refus(
            400,
            "invalid_client",
            "client inconnu : ni document d'identité, ni inscription",
        ));
    };
    if !retours.iter().any(|r| retour_permis(r, retour)) {
        return Err(refus(
            400,
            "invalid_request",
            "adresse de retour non déclarée par ce client",
        ));
    }
    // Un document d'identité ne renvoie que chez lui (ou sur la machine de l'utilisateur).
    if id.starts_with("https://")
        && !boucle_locale(retour)
        && hote_de(retour).as_deref() != Some(&hote)
    {
        return Err(refus(
            400,
            "invalid_request",
            "adresse de retour hors du domaine du client",
        ));
    }
    Ok(Client {
        id: id.to_string(),
        nom: nom_borne(&nom),
        hote,
        retour: retour.to_string(),
    })
}

fn textes(j: Option<&Json>) -> Vec<String> {
    j.and_then(Json::as_liste)
        .unwrap_or_default()
        .iter()
        .filter_map(|r| r.as_str().map(str::to_string))
        .collect()
}

/// **L'inscription d'un client** (RFC 7591) : rien ne se garde — son identifiant **est** son
/// inscription, son nom et ses adresses de retour, écrits dedans. Un client qui s'inscrit mille
/// fois ne remplit rien.
pub fn inscrire(corps: &Json) -> Result<Json, Refus> {
    let retours = textes(corps.get("redirect_uris"));
    if retours.is_empty() || !retours.iter().all(|r| retour_valable(r)) {
        return Err(refus(400, "invalid_redirect_uri", RETOURS));
    }
    let nom = nom_borne(
        corps
            .get("client_name")
            .and_then(Json::as_str)
            .unwrap_or("une IA"),
    );
    let liste = || Json::Liste(retours.iter().map(|r| Json::from(r.as_str())).collect());
    let inscrit = Json::objet([("nom", Json::from(nom.as_str())), ("retours", liste())]);
    let id = format!("dcr:{}", base64_adresse(inscrit.ecrire().as_bytes()));
    if id.len() > 4096 {
        return Err(refus(
            400,
            "invalid_client_metadata",
            "inscription trop longue",
        ));
    }
    Ok(Json::objet([
        ("client_id", Json::from(id)),
        ("client_name", Json::from(nom)),
        ("redirect_uris", liste()),
        ("token_endpoint_auth_method", Json::from("none")),
        (
            "grant_types",
            Json::Liste(vec![Json::from("authorization_code")]),
        ),
        ("response_types", Json::Liste(vec![Json::from("code")])),
    ]))
}

/// Un texte du hasard, sûr pour une adresse.
fn au_hasard<const N: usize>() -> Result<String, Refus> {
    crate::plateforme::hasard::octets::<N>()
        .map(|o| base64_adresse(&o))
        .map_err(|e| refus(500, "server_error", e))
}

/// **Tout ce qui se juge sans aller nulle part** : avant de lire le document d'identité, que la demande fait chercher sur le
/// réseau (🐞 308).
pub fn juger(params: &Json, adresses: &Adresses) -> Result<(), Refus> {
    let texte = |c: &str| params.get(c).and_then(Json::as_str);
    if texte("response_type") != Some("code") {
        return Err(refus(
            400,
            "unsupported_response_type",
            "seul response_type=code",
        ));
    }
    let defi = texte("code_challenge").unwrap_or_default();
    let defi_valable = (43..=128).contains(&defi.len())
        && defi
            .bytes()
            .all(|o| o.is_ascii_alphanumeric() || o == b'-' || o == b'_');
    if texte("code_challenge_method") != Some("S256") || !defi_valable {
        return Err(refus(
            400,
            "invalid_request",
            "un défi PKCE S256 est requis",
        ));
    }
    if texte("resource").is_some_and(|r| r != adresses.mcp()) {
        return Err(refus(
            400,
            "invalid_target",
            "cette ressource n'est pas ce Glucose",
        ));
    }
    Ok(())
}

/// **Une demande d'accès arrive** de la page : elle attendra la réponse de l'utilisateur.
pub fn demander(
    g: &mut Guichet,
    params: &Json,
    client: Client,
    adresses: &Adresses,
    maintenant: Instant,
) -> Result<Json, Refus> {
    juger(params, adresses)?;
    g.oublier_le_perime(maintenant);
    if g.autorisations.len() >= ATTENTES_MAX {
        let pas_vue = |a: &Autorisation| !a.posee && a.issue == Issue::Attente;
        let refusee = |a: &Autorisation| a.issue == Issue::Refusee;
        let rang =
            |laquelle: &dyn Fn(&Autorisation) -> bool| g.autorisations.iter().position(laquelle);
        let cedee = rang(&refusee).or_else(|| rang(&pas_vue)).ok_or_else(|| {
            refus(
                503,
                "temporarily_unavailable",
                "d'autres demandes attendent déjà une réponse dans ce Glucose : réessaie dans un instant",
            )
        })?;
        g.autorisations.remove(cedee);
    }
    let texte = |c: &str| params.get(c).and_then(Json::as_str);
    let tirage =
        crate::plateforme::hasard::octets::<2>().map_err(|e| refus(500, "server_error", e))?;
    let code_affiche = format!("{:03}", u16::from_be_bytes(tirage) % 1000);
    let demande = au_hasard::<16>()?;
    let reponse = Json::objet([
        ("demande", Json::from(demande.as_str())),
        ("code", Json::from(code_affiche.as_str())),
        (
            "client",
            Json::objet([
                ("nom", Json::from(client.nom.as_str())),
                ("hote", Json::from(client.hote.as_str())),
            ]),
        ),
    ]);
    g.autorisations.push(Autorisation {
        demande,
        code_affiche,
        client,
        defi: texte("code_challenge").unwrap_or_default().to_string(),
        etat_client: texte("state").map(str::to_string),
        posee: false,
        issue: Issue::Attente,
        nee: maintenant,
    });
    Ok(reponse)
}

/// L'adresse de retour, ses paramètres ajoutés (RFC 9207 : `iss` dit quel serveur répond).
fn retour_avec(
    client: &Client,
    etat: Option<&str>,
    paires: &[(&str, &str)],
    adresses: &Adresses,
) -> String {
    let mut adresse = client.retour.clone();
    let mut sep = if adresse.contains('?') { '&' } else { '?' };
    let iss = adresses.base();
    let tout = paires
        .iter()
        .copied()
        .chain(etat.map(|e| ("state", e)))
        .chain([("iss", iss.as_str())]);
    for (cle, valeur) in tout {
        adresse.push(sep);
        adresse.push_str(&format!("{cle}={}", super::http::pourcent(valeur)));
        sep = '&';
    }
    adresse
}

/// **La page demande où en est sa demande.** Accordée : un code d'autorisation, à usage unique.
pub fn attendre(
    g: &mut Guichet,
    params: &Json,
    adresses: &Adresses,
    maintenant: Instant,
) -> Result<Json, Refus> {
    g.oublier_le_perime(maintenant);
    let demande = params
        .get("demande")
        .and_then(Json::as_str)
        .unwrap_or_default();
    let Some(i) = g.autorisations.iter().position(|a| a.demande == demande) else {
        return Err(refus(
            404,
            "demande_inconnue",
            "cette demande n'existe plus : recommence depuis ton IA",
        ));
    };
    if g.autorisations[i].issue == Issue::Attente {
        return Ok(Json::objet([("etat", Json::from("attente"))]));
    }
    let a = g.autorisations.remove(i);
    let etat_client = a.etat_client.as_deref();
    let Issue::Accordee(droits, duree) = a.issue else {
        let r = retour_avec(
            &a.client,
            etat_client,
            &[("error", "access_denied")],
            adresses,
        );
        return Ok(Json::objet([
            ("etat", Json::from("refuse")),
            ("redirection", Json::from(r)),
        ]));
    };
    let code = au_hasard::<32>()?;
    let r = retour_avec(&a.client, etat_client, &[("code", &code)], adresses);
    g.codes.push(Code {
        empreinte: empreinte(&code),
        demande: a.demande,
        client: a.client,
        droits,
        duree,
        defi: a.defi,
        ne: maintenant,
    });
    Ok(Json::objet([
        ("etat", Json::from("accorde")),
        ("redirection", Json::from(r)),
    ]))
}

/// **L'IA échange son code contre une clé d'accès** (RFC 6749 § 4.1.3, RFC 7636 § 4.6). Rend la
/// réponse et l'accord neuf, déjà inscrit dans l'état — à enregistrer.
pub fn echanger(
    g: &mut Guichet,
    form: &[(String, String)],
    adresses: &Adresses,
    maintenant: Instant,
    depuis: u64,
) -> Result<(Json, Accord), Refus> {
    let champ = |c: &str| form.iter().find(|(k, _)| k == c).map(|(_, v)| v.as_str());
    if champ("grant_type") != Some("authorization_code") {
        return Err(refus(
            400,
            "unsupported_grant_type",
            "seul authorization_code",
        ));
    }
    g.oublier_le_perime(maintenant);
    let voulu = empreinte(champ("code").unwrap_or_default());
    // À usage unique : retiré avant toute vérification, il ne se rejoue pas.
    let Some(i) = g.codes.iter().position(|c| c.empreinte == voulu) else {
        return Err(refus(
            400,
            "invalid_grant",
            "code inconnu, déjà servi ou périmé",
        ));
    };
    let c = g.codes.remove(i);
    let preuve = champ("code_verifier").map(|v| base64_adresse(&sha256(v.as_bytes())));
    let bon = champ("client_id") == Some(c.client.id.as_str())
        && champ("redirect_uri") == Some(c.client.retour.as_str())
        && preuve.as_deref() == Some(c.defi.as_str())
        && champ("resource").is_none_or(|r| r == adresses.mcp());
    if !bon {
        return Err(refus(
            400,
            "invalid_grant",
            "le code ne va pas avec ce client, ce retour ou cette preuve",
        ));
    }
    let cle = au_hasard::<32>()?;
    let accord = Accord {
        client_id: c.client.id,
        nom: c.client.nom,
        hote: c.client.hote,
        droits: c.droits,
        empreinte: empreinte(&cle),
        depuis,
        duree: c.duree,
        servi: Passage::Jamais,
        retraits: 0,
    };
    g.inscrire_l_accord(&accord, &cle)?;
    g.donnees.push((accord.empreinte.clone(), c.demande));
    let reponse = Json::objet([
        ("access_token", Json::from(cle)),
        ("token_type", Json::from("Bearer")),
    ]);
    Ok((reponse, accord))
}
