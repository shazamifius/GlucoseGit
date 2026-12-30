//! **CODE-1 — un code, deux pouvoirs** (fiche 117).
//!
//! Le code « écrire » est trente-deux octets du hasard ; **tout en découle par empreinte** :
//!
//! ```text
//!   écrire E ──► lire L = H(« lire » ‖ E) ──► la salle   H(« identite » ‖ L)
//!            │                            └─► la clé     H(« chiffre » ‖ L)
//!            └─► le secret d'écriture  H(« ecrire » ‖ E)  — dont la salle ne garde que l'empreinte
//! ```
//!
//! Qui a le code « lire » trouve la salle et ouvre ses gestes ; il ne retrouve jamais le code
//! « écrire » ni le secret d'écriture (une empreinte ne se remonte pas). La salle ne voit que son
//! identité et l'empreinte du secret : ni la clé, ni le code. **Rien ne se garde** : le code est
//! tout ce qu'il faut — le relais n'a aucune clé à perdre, Glucose aucun trousseau à tenir.
//!
//! **Le code « administrateur » porte aussi la porte du canevas** (fiche 625 § 6), par où ses IA entrent :
//!
//! ```text
//!   administrer A ──► le secret de la porte P = H(« porte/secret » ‖ A) ──► son adresse H(P)
//!                 └─► la clé du registre des accès  H(« porte/registre » ‖ A)
//! ```
//!
//! Chaque administrateur les calcule seul. L'IA ne connaît que l'adresse, le relais que `P` : ni l'un ni l'autre ne remonte
//! au code, ni au registre.
//!
//! Chaque dérivée a son étiquette, écrite **avant** le secret : deux usages ne partagent jamais une
//! empreinte (la séparation des domaines d'une dérivation de clé par hachage, NIST SP 800-56C).

use crate::encodage::{base64, base64_adresse};
use crate::hash::{hex_of, sha256};

const ECRIRE: &str = "glucose-ecrire-";
const LIRE: &str = "glucose-lire-";
const ADMIN: &str = "glucose-admin-";

/// **Un code d'invitation** : ce qu'on copie pour qu'un autre rejoigne le canevas.
#[derive(Clone, PartialEq, Eq)]
pub struct Code {
    lire: [u8; 32],
    ecrire: Option<[u8; 32]>,
    /// Le code « administrateur », s'il est en main : il est au sommet de la chaîne (fiche 255).
    admin: Option<[u8; 32]>,
}

/// Un code ne s'écrit jamais dans un journal : `{:?}` ne dit que son pouvoir.
impl std::fmt::Debug for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let pouvoir = if self.admin.is_some() {
            "administrer"
        } else if self.ecrire.is_some() {
            "écrire"
        } else {
            "lire"
        };
        write!(f, "Code({pouvoir})")
    }
}

fn deriver(etiquette: &str, secret: &[u8; 32]) -> [u8; 32] {
    let mut m = Vec::with_capacity(etiquette.len() + 32);
    m.extend_from_slice(etiquette.as_bytes());
    m.extend_from_slice(secret);
    sha256(&m)
}

impl Code {
    /// **Un canevas qu'on partage** : un code neuf, de trente-deux octets du hasard du système que
    /// l'appelant tire (le noyau n'a ni hasard ni horloge).
    pub fn neuf(hasard: [u8; 32]) -> Self {
        Self {
            lire: deriver("glucose/salle/lire", &hasard),
            ecrire: Some(hasard),
            admin: None,
        }
    }

    /// **Un canevas dont on est l'administrateur** : le code « administrateur » est au sommet, et le
    /// code « écrire » en découle par empreinte (comme « lire » en découle de « écrire ») — un
    /// administrateur donne « écrire » ou « lire » sans rien perdre ; qui les a ne remonte jamais.
    /// Les salles d'avant n'ont pas d'administrateur et ne changent pas.
    pub fn neuf_administre(hasard: [u8; 32]) -> Self {
        let mut c = Self::neuf(deriver("glucose/salle/ecrire-d-admin", &hasard));
        c.admin = Some(hasard);
        c
    }

    /// Le code qui administre, s'il est en main.
    pub fn texte_admin(&self) -> Option<String> {
        self.admin.map(|a| format!("{ADMIN}{}", base64_adresse(&a)))
    }

    pub fn peut_administrer(&self) -> bool {
        self.admin.is_some()
    }

    /// **Le secret d'administration**, présenté à la salle, qui n'en garde que l'empreinte.
    pub fn secret_d_admin(&self) -> Option<String> {
        self.admin
            .map(|a| base64_adresse(&deriver("glucose/salle/admin", &a)))
    }

    /// **Lit un code collé** : `glucose-ecrire-…` ou `glucose-lire-…`, quarante-trois signes ; les
    /// blancs autour se pardonnent (un copier-coller), rien d'autre.
    pub fn lire_le_texte(texte: &str) -> Option<Self> {
        let t = texte.trim();
        let (admin, ecrire, reste) = if let Some(r) = t.strip_prefix(ADMIN) {
            (true, true, r)
        } else if let Some(r) = t.strip_prefix(ECRIRE) {
            (false, true, r)
        } else {
            (false, false, t.strip_prefix(LIRE)?)
        };
        // L'alphabet seul : trente-deux octets exactement font la longueur (quarante-trois signes).
        let propre = reste
            .bytes()
            .all(|o| o.is_ascii_alphanumeric() || o == b'-' || o == b'_');
        if !propre {
            return None;
        }
        let octets: [u8; 32] = base64(reste)?.try_into().ok()?;
        // Un seul texte par code : le dernier signe de quarante-trois porte deux bits qui ne
        // servent à rien, et le décodeur les oublie — deux textes ouvriraient la même salle, et
        // « le même code » ne se reconnaîtrait plus en comparant ce qu'on a collé.
        if crate::encodage::base64_adresse(&octets) != reste {
            return None;
        }
        Some(if admin {
            Self::neuf_administre(octets)
        } else if ecrire {
            Self::neuf(octets)
        } else {
            Self {
                lire: octets,
                ecrire: None,
                admin: None,
            }
        })
    }

    /// Le code qui écrit, s'il est en main.
    pub fn texte_ecrire(&self) -> Option<String> {
        self.ecrire
            .map(|e| format!("{ECRIRE}{}", base64_adresse(&e)))
    }

    /// Le code qui ne fait que lire — toujours en main.
    pub fn texte_lire(&self) -> String {
        format!("{LIRE}{}", base64_adresse(&self.lire))
    }

    pub fn peut_ecrire(&self) -> bool {
        self.ecrire.is_some()
    }

    /// **L'identité de la salle** : trente-deux chiffres hexadécimaux, ce que son adresse porte
    /// (`/s/<identité>/salle`).
    pub fn salle(&self) -> String {
        deriver("glucose/salle/identite", &self.lire)[..16]
            .iter()
            .map(|o| format!("{o:02x}"))
            .collect()
    }

    /// La clé du chiffre des gestes (ChaCha20-Poly1305).
    pub fn cle(&self) -> [u8; 32] {
        deriver("glucose/salle/chiffre", &self.lire)
    }

    /// **Le secret d'écriture**, présenté à la salle (`Authorization: Bearer …`), qui n'en garde que
    /// l'empreinte, fixée par le premier écrivain.
    pub fn secret_d_ecriture(&self) -> Option<String> {
        self.ecrire
            .map(|e| base64_adresse(&deriver("glucose/salle/ecrire", &e)))
    }

    /// **Le secret d'un appareil pour cette salle** (fiche 262) : dérivé de la graine de la
    /// machine, différent d'une salle à l'autre — deux salles ne peuvent pas reconnaître le même
    /// appareil.
    pub fn secret_d_appareil(&self, graine: &[u8; 32]) -> String {
        let etiquette = format!("glucose/salle/appareil/{}", self.salle());
        base64_adresse(&deriver(&etiquette, graine))
    }

    /// **La porte de ce canevas**, pour qui l'administre.
    pub fn porte(&self) -> Option<Porte> {
        self.admin.map(|a| Porte {
            secret: deriver("glucose/porte/secret", &a),
            registre: deriver("glucose/porte/registre", &a),
        })
    }
}

/// **La porte d'un canevas partagé**, par où ses IA entrent : la même pour chacun de ses administrateurs.
#[derive(Clone, PartialEq, Eq)]
pub struct Porte {
    secret: [u8; 32],
    registre: [u8; 32],
}

/// Elle ne s'écrit pas plus qu'un code dans un journal.
impl std::fmt::Debug for Porte {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Porte")
    }
}

impl Porte {
    /// Le secret, tel qu'il se présente au relais.
    pub fn secret(&self) -> String {
        base64_adresse(&self.secret)
    }

    /// **Son adresse** : le relais refait le calcul depuis le secret, sans rien garder.
    pub fn adresse(&self) -> String {
        hex_of(&sha256(&self.secret))[..32].to_string()
    }

    /// La clé qui scelle le registre des accès.
    pub fn cle_du_registre(&self) -> [u8; 32] {
        self.registre
    }

    /// **Le secret d'un appareil pour cette porte**, tiré de sa graine, qui ne sort jamais de la machine. Tiré de celui de la
    /// salle, il ne cacherait rien : le relais reçoit celui-là, et referait le calcul.
    pub fn secret_d_appareil(&self, graine: &[u8; 32]) -> String {
        let etiquette = format!("glucose/porte/appareil/{}", self.adresse());
        base64_adresse(&deriver(&etiquette, graine))
    }
}
