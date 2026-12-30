//! **Une adresse du dehors ne mène jamais à la maison**.
//!
//! Une page web choisit ce que Glucose va chercher : l'image qu'elle déclare comme la sienne, l'endroit où son serveur
//! redirige. Elle pouvait donc lui faire demander `http://192.168.1.1/…`, une box, une imprimante, un programme de ce
//! PC — ce que Chrome refuse désormais à la page elle-même sans l'accord de l'utilisateur (Local Network Access).
//!
//! **La règle tient en un sens** : une [`Piste`] part de ce que l'utilisateur a désigné, la maison comprise — l'image
//! glissée depuis son NAS arrive —, et suit les redirections et les annonces. Dès qu'elle est passée par le dehors, elle
//! ne rentre plus.
//!
//! Une adresse qu'un inconnu donne ([`Piste::d_un_inconnu`]) est déjà dehors, et ne va que là où elle dit.
//!
//! Le jugement porte sur les adresses où le **nom** mène, pas sur le nom : `localtest.me` est un nom public qui désigne
//! ce PC. **Et l'adresse jugée est celle qu'on joint** (🐞 285) : un nom demandé deux fois, une pour juger et une pour se
//! connecter, pouvait répondre « dehors » puis « maison ». Chaque voie juge donc là où elle se connecte : hors de Windows,
//! dans le résolveur même de la bibliothèque ; sous Windows, qui résout seul, sur l'adresse qui a répondu.
//!
//! Derrière un mandataire, c'est lui qui résout : le nom se juge ici s'il s'y résout, et passe sinon — lui seul le connaît.

use super::politique::Passe;
use super::sources::{self, Adresse};
use super::Refus;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Combien de redirections se suivent, au plus : autant qu'`ureq` et WinHTTP.
const REDIRECTIONS: usize = 10;

/// Ce que dit une adresse du dehors qui voulait rentrer.
const RIEN_A_LA_MAISON: &str = "le site renvoie vers un appareil de chez toi, Glucose n'y va pas";

/// **Par où une recherche est passée.** Ses clones sont la même piste ; [`Self::fourche`] en ouvre une autre.
#[derive(Debug, Clone)]
pub struct Piste {
    sortie: Arc<AtomicBool>,
    /// Combien de redirections elle suit.
    redirections: usize,
}

impl Piste {
    /// Une piste qui part de ce que l'utilisateur a désigné.
    pub fn neuve() -> Self {
        Self {
            sortie: Arc::default(),
            redirections: REDIRECTIONS,
        }
    }

    /// **Une piste qui part d'une adresse qu'un inconnu a donnée** : la maison lui est fermée dès le premier pas, et
    /// aucune redirection ne se suit — la norme des documents d'identité (IETF, Client ID Metadata Document) l'interdit.
    pub fn d_un_inconnu() -> Self {
        Self {
            sortie: Arc::new(AtomicBool::new(true)),
            redirections: 0,
        }
    }

    /// Une piste qui part d'où celle-ci en est, et n'y change plus rien.
    pub fn fourche(&self) -> Self {
        Self {
            sortie: Arc::new(AtomicBool::new(self.sortie.load(Ordering::SeqCst))),
            ..*self
        }
    }

    /// **Peut-elle aller là ?** Et si c'est dehors, elle s'en souvient.
    fn admet(&self, ou: &[SocketAddr]) -> bool {
        let dehors = ou.iter().any(|a| !chez_nous(a));
        let sortie = self.sortie.fetch_or(dehors, Ordering::SeqCst);
        !(sortie && ou.iter().any(chez_nous))
    }

    /// **Juge ces adresses au moment de les joindre** ; le refus est la phrase à montrer.
    pub(super) fn admettre(&self, ou: &[SocketAddr]) -> Result<(), String> {
        match self.admet(ou) {
            true => Ok(()),
            false => Err(RIEN_A_LA_MAISON.into()),
        }
    }

    /// **Juge un nom qu'un autre résoudra** (un mandataire, WinHTTP), d'après ce qu'il dit ici ; inconnu ici, il passe.
    pub(super) fn juger_le_nom(&self, adresse: &Adresse, passe: &Passe) -> Result<(), String> {
        self.admettre(&resoudre(&adresse.hote, adresse.port, passe).unwrap_or_default())
    }
}

/// **Les adresses où mène ce nom**, en ce moment. Demander un nom sort déjà de la machine.
pub(super) fn resoudre(hote: &str, port: u16, _: &Passe) -> std::io::Result<Vec<SocketAddr>> {
    let hote = hote.trim_matches(['[', ']']);
    #[cfg(test)]
    if let Some(faux) = tests::repondre(hote, port) {
        return faux;
    }
    Ok((hote, port).to_socket_addrs()?.collect())
}

/// Ce que rend **une** demande : les octets, ou l'adresse où le serveur renvoie.
pub(super) enum Etape {
    Octets(Vec<u8>),
    Ailleurs(String),
}

/// Ce code est-il une redirection ?
pub(super) fn redirige(statut: u16) -> bool {
    matches!(statut, 301 | 302 | 303 | 307 | 308)
}

/// **Les octets au bout de la piste**, chaque pas demandé par `voie`, qui le juge en s'y connectant.
pub(super) fn suivre(
    depart: Adresse,
    piste: &Piste,
    voie: impl Fn(&Adresse) -> Result<Etape, Refus>,
) -> Result<Vec<u8>, Refus> {
    let mut adresse = depart;
    for _ in 0..=piste.redirections {
        match voie(&adresse)? {
            Etape::Octets(octets) => return Ok(octets),
            Etape::Ailleurs(vers) => {
                // Sans dire où : une redirection aussi peut porter un jeton (🐞 425).
                adresse = sources::suite(&adresse, &vers)
                    .ok_or_else(|| Refus::Autre("redirection refusee".into()))?;
            }
        }
    }
    Err(Refus::Autre("trop de redirections".into()))
}

/// Ce qu'on fait d'une adresse, le long des renvois.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pas<T> {
    /// C'est ce qu'on cherchait : elle ne se demande pas.
    Arrive(T),
    /// Un serveur qui renvoie ailleurs : lui demander où.
    Demander,
    /// Elle ne mène à rien de connu : on ne lui demande rien.
    Assez,
}

/// **Où mènent les renvois de cette adresse**, chaque pas jugé avant d'être fait : aucun serveur que `juger` ne connaît
/// n'est demandé, et ce qu'on trouve au bout n'est pas téléchargé. `voie` juge l'endroit en s'y connectant.
pub(super) fn reconnaitre<T>(
    depart: Adresse,
    piste: &Piste,
    juger: impl Fn(&Adresse) -> Pas<T>,
    voie: impl Fn(&Adresse) -> Result<Etape, Refus>,
) -> Option<T> {
    let mut adresse = depart;
    for _ in 0..=piste.redirections {
        match juger(&adresse) {
            Pas::Arrive(trouve) => return Some(trouve),
            Pas::Assez => return None,
            Pas::Demander => {}
        }
        let Ok(Etape::Ailleurs(vers)) = voie(&adresse) else {
            return None;
        };
        adresse = sources::suite(&adresse, &vers)?;
    }
    None
}

/// Ce serveur est-il de la maison ?
fn chez_nous(ou: &SocketAddr) -> bool {
    #[cfg(test)]
    if tests::joue_le_dehors(ou.port()) {
        return false;
    }
    est_de_la_maison(ou.ip())
}

/// **Cette adresse est-elle de la maison** : ce PC, le réseau local, un réseau privé (Tailscale compris) ? Une IPv4
/// écrite en IPv6 se juge comme l'IPv4 qu'elle porte.
fn est_de_la_maison(ip: IpAddr) -> bool {
    let v6 = match ip {
        IpAddr::V4(v4) => return est_de_la_maison_v4(v4),
        IpAddr::V6(v6) => v6,
    };
    if let Some(v4) = v6.to_ipv4_mapped() {
        return est_de_la_maison_v4(v4);
    }
    let s = v6.segments();
    // Ces trois écritures portent une IPv4, et y mènent : NAT64, l'ancienne écriture `::a.b.c.d`, et 6to4.
    let portee = match s {
        [0x64, 0xff9b, 0, 0, 0, 0, h, b] | [0, 0, 0, 0, 0, 0, h, b] | [0x2002, h, b, ..] => {
            Some((u32::from(h) << 16) | u32::from(b))
        }
        _ => None,
    };
    if let Some(v4) = portee {
        return est_de_la_maison_v4(Ipv4Addr::from(v4));
    }
    // Le préfixe NAT64 qu'un réseau se choisit (RFC 8215) n'a de sens que chez lui.
    if s[..3] == [0x64, 0xff9b, 1] {
        return true;
    }
    v6.is_loopback() || v6.is_unspecified() || s[0] & 0xfe00 == 0xfc00 || s[0] & 0xffc0 == 0xfe80
}

fn est_de_la_maison_v4(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    a == 0
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || (a == 100 && b & 0xc0 == 64)
}

#[cfg(test)]
pub(super) mod tests;
