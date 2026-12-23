//! **Le mandataire (proxy) d'une entreprise**, hors de Windows (fiche 523) — qui, là, suit celui du système.
//!
//! **Une seule loi pour tout ce qui sort** : les demandes web et les deux liaisons continues (le partage, la porte aux
//! IA). Les liaisons l'ignoraient, et ne marchaient pas là où l'on ne sort que par lui ; les demandes web le lisaient
//! par leur bibliothèque, qui ne comprend de `NO_PROXY` que les noms entiers.
//!
//! Les règles sont celles de `curl` : pour `https` et `wss`, `https_proxy` ou `HTTPS_PROXY` ; pour `http` et `ws`,
//! `http_proxy` en minuscules seulement (`HTTP_PROXY` peut venir d'un en-tête, dans un programme CGI) ; sinon `all_proxy` ou
//! `ALL_PROXY`. Les minuscules passent devant ; une valeur vide veut dire « aucun ». Cette machine se joint toujours en
//! direct.
//!
//! **Ce qui ne se comprend pas ferme** : un mandataire qu'on ne sait pas suivre est une erreur, jamais une sortie en
//! direct — l'entreprise ne la verrait pas passer. Le réglage de l'administrateur passe devant : rien n'arrive ici sans son
//! [`super::politique::Passe`]. **Le mot de passe ne s'écrit nulle part** : ni journal, ni message, ni `Debug`.

use super::sources::Adresse;
use std::io::{Read, Write};
use std::net::IpAddr;

/// La réponse d'un mandataire tient en quelques lignes ; au-delà, ce n'en est pas un.
const REPONSE_MAX: usize = 16 << 10;

/// Par où passer.
#[derive(Clone, PartialEq, Eq)]
pub struct Mandataire {
    /// On lui parle en `https`.
    pub securise: bool,
    pub hote: String,
    pub port: u16,
    identite: Option<(String, String)>,
}

impl std::fmt::Debug for Mandataire {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.hote, self.port)
    }
}

/// **Le mandataire de cette adresse**, d'après l'environnement ; `None` : en direct.
pub fn pour(adresse: &Adresse) -> Result<Option<Mandataire>, String> {
    choisir(adresse, |nom| std::env::var(nom).ok())
}

/// [`pour`], l'environnement donné.
fn choisir(
    adresse: &Adresse,
    lire: impl Fn(&str) -> Option<String>,
) -> Result<Option<Mandataire>, String> {
    let premiere = |noms: &[&str]| noms.iter().find_map(|n| lire(n));
    let siennes: &[&str] = match adresse.securise {
        true => &["https_proxy", "HTTPS_PROXY", "all_proxy", "ALL_PROXY"],
        false => &["http_proxy", "all_proxy", "ALL_PROXY"],
    };
    let valeur = premiere(siennes).unwrap_or_default();
    let sauf = premiere(&["no_proxy", "NO_PROXY"]).unwrap_or_default();
    if valeur.trim().is_empty() || est_ici(&adresse.hote) || exclu(&sauf, adresse) {
        return Ok(None);
    }
    lire_une_adresse(valeur.trim()).map(Some)
}

/// `[http[s]://][nom[:mot de passe]@]hôte[:port]`. La valeur ne se redit jamais : elle peut porter un mot de passe.
fn lire_une_adresse(valeur: &str) -> Result<Mandataire, String> {
    let (schema, reste) = valeur.split_once("://").unwrap_or(("http", valeur));
    let (securise, port) = match schema.to_ascii_lowercase().as_str() {
        "http" => (false, 1080),
        "https" => (true, 443),
        autre => {
            return Err(format!(
                "le mandataire réglé est de type « {autre} » : Glucose ne suit que http et https"
            ))
        }
    };
    let illisible = || "l'adresse du mandataire ne se comprend pas (HTTPS_PROXY)".to_string();
    let autorite = reste.split(['/', '?', '#']).next().unwrap_or_default();
    let (identite, lieu) = match autorite.rsplit_once('@') {
        Some((qui, lieu)) => {
            let (nom, mot) = qui.split_once(':').unwrap_or((qui, ""));
            let lus = decoder(nom).zip(decoder(mot)).ok_or_else(illisible)?;
            (Some(lus), lieu)
        }
        None => (None, autorite),
    };
    let (hote, port) = hote_et_port(lieu).ok_or_else(illisible)?.map_port(port);
    let propre = |c: char| c.is_ascii_graphic() && c != '\\';
    if hote.is_empty() || !hote.chars().all(propre) {
        return Err(illisible());
    }
    Ok(Mandataire {
        securise,
        hote,
        port,
        identite,
    })
}

/// Un hôte, et son port s'il est dit.
struct Lieu(String, Option<u16>);

impl Lieu {
    fn map_port(self, defaut: u16) -> (String, u16) {
        (self.0, self.1.unwrap_or(defaut))
    }
}

/// `hôte`, `hôte:port`, `[::1]:port`, `::1`.
fn hote_et_port(lieu: &str) -> Option<Lieu> {
    let (hote, port) = if let Some(reste) = lieu.strip_prefix('[') {
        let (ip, apres) = reste.split_once(']')?;
        match apres {
            "" => (ip, None),
            _ => (ip, Some(apres.strip_prefix(':')?)),
        }
    } else {
        match lieu.rsplit_once(':') {
            Some((h, p)) if !h.contains(':') => (h, Some(p)),
            _ => (lieu, None),
        }
    };
    let port = match port {
        Some(p) => Some(p.parse().ok()?),
        None => None,
    };
    Some(Lieu(hote.to_ascii_lowercase(), port))
}

/// Les `%XX` d'un nom ou d'un mot de passe.
fn decoder(texte: &str) -> Option<String> {
    let mut octets = Vec::with_capacity(texte.len());
    let mut suite = texte.bytes();
    while let Some(o) = suite.next() {
        if o != b'%' {
            octets.push(o);
            continue;
        }
        let paire = [suite.next()?, suite.next()?];
        octets.push(u8::from_str_radix(std::str::from_utf8(&paire).ok()?, 16).ok()?);
    }
    String::from_utf8(octets).ok()
}

/// Cette machine : son nom convenu, ou une adresse de boucle.
fn est_ici(hote: &str) -> bool {
    let nom = hote.trim_end_matches('.');
    nom == "localhost" || nom.ends_with(".localhost") || ip(hote).is_some_and(|i| i.is_loopback())
}

fn ip(hote: &str) -> Option<IpAddr> {
    let nu = hote.strip_prefix('[').and_then(|h| h.strip_suffix(']'));
    nu.unwrap_or(hote).parse().ok()
}

/// **`NO_PROXY` nomme-t-il cette adresse ?** Des noms séparés par des virgules ou des blancs ; un nom vaut pour lui et ce
/// qu'il contient, avec ou sans point devant ; une adresse, une plage (`10.0.0.0/8`), un port en plus ; `*`, tout.
fn exclu(liste: &str, adresse: &Adresse) -> bool {
    let hote = adresse.hote.trim_end_matches('.');
    let mots = liste.split(|c: char| c == ',' || c.is_whitespace());
    mots.filter(|m| !m.is_empty()).any(|mot| {
        if mot == "*" {
            return true;
        }
        if let (Some((reseau, taille)), Some(cible)) = (mot.split_once('/'), ip(hote)) {
            return dans_la_plage(cible, reseau, taille);
        }
        let Some(Lieu(nom, port)) = hote_et_port(mot) else {
            return false;
        };
        if port.is_some_and(|p| p != adresse.port) {
            return false;
        }
        if let (Some(a), Some(b)) = (ip(&nom), ip(hote)) {
            return a == b;
        }
        let nom = nom.trim_start_matches("*.").trim_matches('.');
        let avant = hote.strip_suffix(nom);
        !nom.is_empty() && avant.is_some_and(|a| a.is_empty() || a.ends_with('.'))
    })
}

fn dans_la_plage(cible: IpAddr, reseau: &str, taille: &str) -> bool {
    let (Some(reseau), Ok(taille)) = (ip(reseau), taille.parse::<u32>()) else {
        return false;
    };
    let (a, b, bits) = match (cible, reseau) {
        (IpAddr::V4(a), IpAddr::V4(b)) => (u32::from(a).into(), u32::from(b).into(), 32),
        (IpAddr::V6(a), IpAddr::V6(b)) => (u128::from(a), u128::from(b), 128),
        _ => return false,
    };
    // Une plage de taille nulle contient tout ; plus longue que l'adresse, elle ne veut rien dire.
    taille <= bits && (a ^ b).checked_shr(bits - taille).unwrap_or(0) == 0
}

impl Mandataire {
    /// Son nom et son mot de passe, pour la seule voie qui les envoie elle-même.
    pub(super) fn identite(&self) -> Option<&(String, String)> {
        self.identite.as_ref()
    }

    /// **Demande un tunnel** vers `hote:port` (RFC 9110, `CONNECT`), sur une connexion ouverte jusqu'à lui.
    pub fn percer(
        &self,
        flux: &mut (impl Read + Write + ?Sized),
        vers: (&str, u16),
    ) -> Result<(), String> {
        flux.write_all(self.demande(vers).as_bytes())
            .and_then(|()| flux.flush())
            .map_err(|e| format!("le mandataire {self:?} ne répond pas : {e}"))?;
        // Octet par octet : ce qui suit les en-têtes appartient déjà au tunnel.
        let (mut recu, mut un) = (Vec::new(), [0u8; 1]);
        while !recu.ends_with(b"\r\n\r\n") {
            match flux.read(&mut un) {
                Ok(1) if recu.len() < REPONSE_MAX => recu.push(un[0]),
                Ok(1) => return Err(format!("le mandataire {self:?} répond sans fin")),
                Ok(_) => return Err(format!("le mandataire {self:?} a raccroché")),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => return Err(format!("le mandataire {self:?} ne répond pas : {e}")),
            }
        }
        self.juger(&String::from_utf8_lossy(&recu))
    }

    fn demande(&self, (hote, port): (&str, u16)) -> String {
        let mut d = format!("CONNECT {hote}:{port} HTTP/1.1\r\nHost: {hote}:{port}\r\n");
        if let Some((nom, mot)) = &self.identite {
            let cle = glucose_core::encodage::base64_ecrire(format!("{nom}:{mot}").as_bytes());
            d.push_str(&format!("Proxy-Authorization: Basic {cle}\r\n"));
        }
        d + "\r\n"
    }

    /// Un `2xx` ouvre le tunnel ; le reste se dit en clair, avec ce qu'il faut faire.
    fn juger(&self, reponse: &str) -> Result<(), String> {
        let mut lignes = reponse.lines();
        let mut premiere = lignes.next().unwrap_or_default().split_whitespace();
        let http = premiere.next().is_some_and(|v| v.starts_with("HTTP/1."));
        let code: Option<u16> = premiere
            .next()
            .and_then(|c| c.parse().ok())
            .filter(|_| http);
        match code {
            Some(200..=299) => Ok(()),
            Some(407) if self.identite.is_some() => Err(format!(
                "le mandataire {self:?} refuse ce nom ou ce mot de passe"
            )),
            Some(407) => {
                let sortes = lignes.filter_map(|l| l.split_once(':'));
                let basique = sortes
                    .filter(|(n, _)| n.eq_ignore_ascii_case("proxy-authenticate"))
                    .any(|(_, v)| v.trim().to_ascii_lowercase().starts_with("basic"));
                Err(match basique {
                    true => format!(
                        "le mandataire {self:?} demande un nom et un mot de passe : à écrire dans HTTPS_PROXY, \
                         http://nom:motdepasse@{self:?}"
                    ),
                    false => format!(
                        "le mandataire {self:?} demande une identité que Glucose ne sait pas donner (NTLM ou Kerberos)"
                    ),
                })
            }
            Some(403) => Err(format!(
                "le mandataire {self:?} interdit cette adresse (403)"
            )),
            Some(autre) => Err(format!("le mandataire {self:?} refuse ({autre})")),
            None => Err(format!("{self:?} ne répond pas comme un mandataire")),
        }
    }
}

#[cfg(test)]
mod tests;
