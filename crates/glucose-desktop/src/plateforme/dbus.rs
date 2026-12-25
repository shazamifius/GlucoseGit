//! **Un petit client D-Bus à nous** (decisions/23) : le bus de session, sans caisse — `zbus`,
//! que tiraient `ashpd` et `rfd`, pesait près de la moitié des dépendances de Linux. Il parle le
//! protocole filaire de la spécification D-Bus : l'authentification `EXTERNAL` (l'identité de ce
//! compte, que le noyau garantit sur une prise locale), `Hello`, puis des appels de méthode dont il
//! attend la réponse. Il lit des octets venus d'un autre programme : chaque longueur se vérifie
//! avant d'être crue (`valeur.rs`), et une réponse qui tarde est un échec, jamais une attente
//! sans fin.

pub mod selecteur;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod tests_selecteur;
pub mod valeur;

use std::io::{ErrorKind, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::UnixStream;
use std::time::Duration;
use valeur::{signature_de, Ecrivain, Lecteur, Valeur};

/// La longueur maximale d'un message, selon la spécification (2²⁷ octets).
const MESSAGE_MAX: usize = 1 << 27;

/// Ce qu'on attend une réponse : le portail répond en quelques millisecondes.
const ATTENTE: Duration = Duration::from_secs(2);

const APPEL: u8 = 1;
const RETOUR: u8 = 2;
const ERREUR: u8 = 3;
const SIGNAL: u8 = 4;

/// Un message reçu : sa sorte, ce à quoi il répond, son erreur, d'où et ce qu'il dit (un signal :
/// son objet, son interface, son membre), son corps.
#[derive(Debug, Default, PartialEq)]
pub struct Recu {
    pub sorte: u8,
    pub serie: u32,
    pub reponse_a: Option<u32>,
    pub erreur: Option<String>,
    pub chemin: Option<String>,
    pub interface: Option<String>,
    pub membre: Option<String>,
    pub corps: Vec<Valeur>,
}

/// Un appel de méthode à écrire.
pub struct Appel<'a> {
    pub destination: Option<&'a str>,
    pub chemin: &'a str,
    pub interface: Option<&'a str>,
    pub membre: &'a str,
    pub arguments: &'a [Valeur],
}

impl Appel<'_> {
    /// Le message entier, petit-boutiste, numéro `serie`.
    pub fn octets(&self, serie: u32) -> Vec<u8> {
        let mut corps = Ecrivain::default();
        self.arguments.iter().for_each(|a| corps.valeur(a));
        let mut champs = vec![Valeur::Struct(vec![
            Valeur::Octet(1),
            Valeur::Variante(Box::new(Valeur::Chemin(self.chemin.into()))),
        ])];
        let mut champ = |code: u8, v: Valeur| {
            champs.push(Valeur::Struct(vec![
                Valeur::Octet(code),
                Valeur::Variante(Box::new(v)),
            ]));
        };
        if let Some(i) = self.interface {
            champ(2, Valeur::Texte(i.into()));
        }
        champ(3, Valeur::Texte(self.membre.into()));
        if let Some(d) = self.destination {
            champ(6, Valeur::Texte(d.into()));
        }
        if !self.arguments.is_empty() {
            champ(8, Valeur::Signature(signature_de(self.arguments)));
        }
        let mut m = Ecrivain::default();
        m.octets.extend_from_slice(&[b'l', APPEL, 0, 1]);
        m.octets
            .extend_from_slice(&(corps.octets.len() as u32).to_le_bytes());
        m.octets.extend_from_slice(&serie.to_le_bytes());
        m.valeur(&Valeur::Tableau("(yv)".into(), champs));
        m.aligner(8);
        m.octets.extend_from_slice(&corps.octets);
        m.octets
    }
}

/// La longueur entière d'un message, d'après ses 16 premiers octets.
pub fn longueur(debut: &[u8; 16]) -> Result<usize, String> {
    let gros = match debut[0] {
        b'l' => false,
        b'B' => true,
        _ => return Err("un message d'un boutisme inconnu".into()),
    };
    let u32_a = |i: usize| {
        let o: [u8; 4] = debut[i..i + 4].try_into().expect("quatre octets");
        if gros {
            u32::from_be_bytes(o)
        } else {
            u32::from_le_bytes(o)
        }
    };
    let (corps, champs) = (u32_a(4) as usize, u32_a(12) as usize);
    let total = (16usize.saturating_add(champs))
        .next_multiple_of(8)
        .saturating_add(corps);
    if total > MESSAGE_MAX {
        return Err("un message plus long que la spécification ne le permet".into());
    }
    Ok(total)
}

/// Lit un message entier.
pub fn lire(octets: &[u8]) -> Result<Recu, String> {
    let debut: &[u8; 16] = octets
        .get(..16)
        .and_then(|d| d.try_into().ok())
        .ok_or("message tronqué")?;
    if longueur(debut)? != octets.len() {
        return Err("un message qui n'a pas sa longueur".into());
    }
    let mut l = Lecteur {
        octets,
        pos: 4,
        gros: debut[0] == b'B',
    };
    let taille_corps = l.u32()? as usize;
    let serie = l.u32()?;
    let Valeur::Tableau(_, champs) = l.valeurs("a(yv)")?.remove(0) else {
        unreachable!("a(yv) se lit en tableau")
    };
    let mut recu = Recu {
        sorte: debut[1],
        serie,
        ..Recu::default()
    };
    let mut signature = String::new();
    for champ in champs {
        let Valeur::Struct(c) = champ else { continue };
        match (&c[0], c[1].deballee()) {
            (Valeur::Octet(1), Valeur::Chemin(c)) => recu.chemin = Some(c.clone()),
            (Valeur::Octet(2), Valeur::Texte(i)) => recu.interface = Some(i.clone()),
            (Valeur::Octet(3), Valeur::Texte(m)) => recu.membre = Some(m.clone()),
            (Valeur::Octet(4), Valeur::Texte(e)) => recu.erreur = Some(e.clone()),
            (Valeur::Octet(5), Valeur::U32(r)) => recu.reponse_a = Some(*r),
            (Valeur::Octet(8), Valeur::Signature(s)) => signature = s.clone(),
            _ => {}
        }
    }
    l.aligner(8)?;
    if octets.len() - l.pos != taille_corps {
        return Err("un corps qui n'a pas sa longueur".into());
    }
    recu.corps = l.valeurs(&signature)?;
    if l.pos != octets.len() {
        return Err("un corps plus long que sa signature".into());
    }
    Ok(recu)
}

/// **Une connexion au bus**, authentifiée et saluée.
pub struct Bus {
    flux: UnixStream,
    serie: u32,
    /// Le nom unique que le bus nous a donné (`:1.42`).
    pub nom: String,
}

impl Bus {
    /// Le bus de session de ce compte (`DBUS_SESSION_BUS_ADDRESS`, sinon
    /// `$XDG_RUNTIME_DIR/bus`).
    pub fn session() -> Result<Self, String> {
        Self::sur(connecter(&adresse_de_session()?)?)
    }

    /// Sur une prise déjà ouverte : s'authentifie, puis dit `Hello`.
    pub fn sur(flux: UnixStream) -> Result<Self, String> {
        flux.set_read_timeout(Some(ATTENTE))
            .map_err(|e| e.to_string())?;
        flux.set_write_timeout(Some(ATTENTE))
            .map_err(|e| e.to_string())?;
        let mut bus = Self {
            flux,
            serie: 0,
            nom: String::new(),
        };
        bus.authentifier()?;
        let salut = bus.appeler(&Appel {
            destination: Some("org.freedesktop.DBus"),
            chemin: "/org/freedesktop/DBus",
            interface: Some("org.freedesktop.DBus"),
            membre: "Hello",
            arguments: &[],
        })?;
        match salut.first() {
            Some(Valeur::Texte(nom)) => bus.nom = nom.clone(),
            _ => return Err("un bus qui ne dit pas notre nom".into()),
        }
        Ok(bus)
    }

    /// `EXTERNAL` : ce compte, par son numéro écrit en hexadécimal de ses chiffres décimaux.
    fn authentifier(&mut self) -> Result<(), String> {
        // SAFETY: `getuid` ne lit que l'identité du processus ; elle ne peut pas échouer.
        let uid = unsafe { libc::getuid() }.to_string();
        let hexa: String = uid.bytes().map(|o| format!("{o:02x}")).collect();
        let salut = format!("\0AUTH EXTERNAL {hexa}\r\n");
        self.flux
            .write_all(salut.as_bytes())
            .map_err(|e| e.to_string())?;
        let reponse = self.ligne()?;
        if !reponse.starts_with("OK ") {
            return Err(format!("le bus refuse ce compte ({reponse})"));
        }
        self.flux.write_all(b"BEGIN\r\n").map_err(|e| e.to_string())
    }

    /// Une ligne de l'authentification, sans son `\r\n`.
    fn ligne(&mut self) -> Result<String, String> {
        let mut ligne = Vec::new();
        while !ligne.ends_with(b"\r\n") {
            if ligne.len() > 512 {
                return Err("une ligne d'authentification sans fin".into());
            }
            let mut o = [0u8];
            self.flux.read_exact(&mut o).map_err(|e| e.to_string())?;
            ligne.push(o[0]);
        }
        ligne.truncate(ligne.len() - 2);
        String::from_utf8(ligne).map_err(|_| "une réponse qui n'est pas du texte".into())
    }

    /// **Appelle une méthode et rend sa réponse** ; une erreur rend son nom et son message
    /// (`org.freedesktop.DBus.Error.UnknownMethod : …`). Les signaux qui passent entre-temps
    /// s'ignorent.
    pub fn appeler(&mut self, appel: &Appel<'_>) -> Result<Vec<Valeur>, String> {
        self.serie += 1;
        let serie = self.serie;
        self.flux
            .write_all(&appel.octets(serie))
            .map_err(|e| e.to_string())?;
        loop {
            let recu = self.recevoir(false)?;
            if recu.reponse_a != Some(serie) {
                continue;
            }
            return match (recu.sorte, recu.erreur) {
                (RETOUR, _) => Ok(recu.corps),
                (ERREUR, Some(nom)) => Err(match recu.corps.first() {
                    Some(Valeur::Texte(m)) => format!("{nom} : {m}"),
                    _ => nom,
                }),
                _ => Err("une réponse d'une sorte inattendue".into()),
            };
        }
    }

    /// **Un réglage du bureau**, par le portail (`org.freedesktop.portal.Settings`) : `ReadOne`,
    /// ou `Read` sur un portail d'avant sa version 2, qui enveloppe la valeur une fois de plus.
    pub fn reglage(&mut self, espace: &str, cle: &str) -> Result<Valeur, String> {
        let arguments = [Valeur::Texte(espace.into()), Valeur::Texte(cle.into())];
        let mut appel = Appel {
            destination: Some("org.freedesktop.portal.Desktop"),
            chemin: "/org/freedesktop/portal/desktop",
            interface: Some("org.freedesktop.portal.Settings"),
            membre: "ReadOne",
            arguments: &arguments,
        };
        let reponse = match self.appeler(&appel) {
            Err(e) if e.starts_with("org.freedesktop.DBus.Error.UnknownMethod") => {
                appel.membre = "Read";
                self.appeler(&appel)?
            }
            autre => autre?,
        };
        match reponse.first() {
            Some(v) => Ok(v.deballee().clone()),
            None => Err("une réponse sans valeur".into()),
        }
    }

    /// **S'abonne aux signaux que décrit `regle`** (`AddMatch`) : le bus ne nous envoie que ceux-là.
    pub fn abonner(&mut self, regle: &str) -> Result<(), String> {
        self.appeler(&Appel {
            destination: Some("org.freedesktop.DBus"),
            chemin: "/org/freedesktop/DBus",
            interface: Some("org.freedesktop.DBus"),
            membre: "AddMatch",
            arguments: &[Valeur::Texte(regle.into())],
        })
        .map(drop)
    }

    /// **Attend le signal que `retenir` reconnaît**, et rend ce qu'il en tire — aussi longtemps
    /// qu'il le faut : c'est une personne qui choisit. L'attente n'est pourtant jamais aveugle : le
    /// bus qui se ferme la finit, et un message commencé doit arriver entier à temps.
    pub fn attendre<T>(
        &mut self,
        mut retenir: impl FnMut(&Recu) -> Option<T>,
    ) -> Result<T, String> {
        loop {
            let recu = self.recevoir(true)?;
            if recu.sorte != SIGNAL {
                continue;
            }
            if let Some(t) = retenir(&recu) {
                return Ok(t);
            }
        }
    }

    /// Le message suivant ; `patient`, son premier octet s'attend sans limite.
    fn recevoir(&mut self, patient: bool) -> Result<Recu, String> {
        let mut debut = [0u8; 16];
        if patient {
            loop {
                match self.flux.read(&mut debut[..1]) {
                    Ok(0) => return Err("le bus s'est fermé".into()),
                    Ok(_) => break,
                    Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                    Err(e) if e.kind() == ErrorKind::Interrupted => {}
                    Err(e) => return Err(e.to_string()),
                }
            }
        }
        let deja = usize::from(patient);
        self.flux
            .read_exact(&mut debut[deja..])
            .map_err(|e| e.to_string())?;
        let mut message = debut.to_vec();
        message.resize(longueur(&debut)?, 0);
        self.flux
            .read_exact(&mut message[16..])
            .map_err(|e| e.to_string())?;
        lire(&message)
    }
}

/// Où ce compte dit que son bus de session écoute.
fn adresse_de_session() -> Result<String, String> {
    let adresse = std::env::var("DBUS_SESSION_BUS_ADDRESS").ok().or_else(|| {
        let dossier = std::env::var("XDG_RUNTIME_DIR").ok()?;
        Some(format!("unix:path={dossier}/bus"))
    });
    adresse.ok_or_else(|| "aucun bus de session".to_string())
}

/// Ouvre la première adresse `unix:` qu'on sait joindre (`path=`, ou `abstract=` sous Linux).
fn connecter(adresses: &str) -> Result<UnixStream, String> {
    for adresse in adresses.split(';') {
        let Some(cles) = adresse.strip_prefix("unix:") else {
            continue;
        };
        for cle in cles.split(',') {
            let (nom, valeur) = cle.split_once('=').unwrap_or((cle, ""));
            let valeur = desechapper(valeur);
            let flux = match nom {
                "path" => UnixStream::connect(std::ffi::OsStr::from_bytes(&valeur)),
                #[cfg(target_os = "linux")]
                "abstract" => {
                    use std::os::linux::net::SocketAddrExt;
                    std::os::unix::net::SocketAddr::from_abstract_name(&valeur)
                        .and_then(|a| UnixStream::connect_addr(&a))
                }
                _ => continue,
            };
            if let Ok(flux) = flux {
                return Ok(flux);
            }
        }
    }
    Err(format!("aucune adresse du bus ne répond ({adresses})"))
}

/// Une valeur d'adresse, dont les octets hors de l'ASCII simple s'écrivent `%xx`.
pub(crate) fn desechapper(valeur: &str) -> Vec<u8> {
    let o = valeur.as_bytes();
    let mut sortie = Vec::with_capacity(o.len());
    let mut i = 0;
    while i < o.len() {
        let hexa = (o[i] == b'%').then(|| valeur.get(i + 1..i + 3)).flatten();
        match hexa.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(octet) => {
                sortie.push(octet);
                i += 3;
            }
            None => {
                sortie.push(o[i]);
                i += 1;
            }
        }
    }
    sortie
}
