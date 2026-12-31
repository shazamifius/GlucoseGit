//! **La porte publique** (fiche 116) : par où une IA du nuage — Claude.ai, ChatGPT, toute IA qui
//! parle MCP sur le web — lit et écrit le document ouvert, sous les yeux de l'utilisateur.
//!
//! # Le chemin d'une demande
//!
//! ```text
//! IA du nuage ──https──► relais (Cloudflare, outils/porte) ──WebSocket sortant──► lien (un fil)
//!                                                                                   │ http (pur)
//!                                        guichet (OAuth) ◄──────────────────────────┤
//!                                        boîte aux lettres ◄── un appel d'outil ────┘
//!                                                │
//!                         boucle de Glucose : l'outil, en un geste du journal, à son nom
//! ```
//!
//! * **Le relais voit passer en clair** ce que l'IA demande et ce que Glucose répond : le chiffrement
//!   du réseau s'arrête chez lui. Son code n'en garde rien : il passe chaque demande au Glucose dont
//!   l'adresse la porte, et sa réponse en retour. Il ne sert qu'une page à lui : celle qui dit « va
//!   dans Glucose », avec un code.
//! * **Chaque Glucose est son propre serveur d'autorisation** ([`oauth`]) : il donne les clés, les
//!   vérifie, et les retire — à la seconde, chez lui.
//! * **Le protocole est celui de la porte locale** ([`super::protocole`]), dans une **portée**
//!   ([`super::outils::Portee`]) : le document ouvert seulement, et ce que l'utilisateur a choisi
//!   — *Lire et écrire* ou *Lire seulement*.
//!
//! # PUBLIQUE-1 — rien ne s'ouvre sans lui
//!
//! La porte est fermée par défaut. Ouverte, une IA n'entre qu'avec une clé que Glucose lui a
//! donnée après **son** clic, dans Glucose, devant le même code que la page de l'IA ; chacun de
//! ses gestes porte son nom vérifié (« Claude (claude.ai) ») ; un clic retire sa clé.

pub mod accords;
pub mod canevas;
pub mod http;
pub mod lien;
pub mod oauth;

/// **Le relais de Glucose**, sur le compte Cloudflare de l'auteur (`outils/porte`). Un fork, une
/// école, peuvent avoir le leur : `GLUCOSE_RELAIS` le nomme — et les épreuves, un relais local.
pub const RELAIS: &str = "https://glucose-porte.telemetrie.workers.dev";

/// **Le relais à employer** : celui de `GLUCOSE_RELAIS`, ou celui de Glucose. Il voit passer ce que les IA lisent, et le secret
/// de la porte : en clair sur le réseau, chacun les verrait. Un relais choisi qui n'est pas en `https://` se refuse donc, avec
/// sa raison, sauf sur cet ordinateur ; et **le nôtre ne prend jamais sa place** : qui a choisi le sien ne veut pas du nôtre
/// (🐞 318).
pub fn relais() -> Result<String, String> {
    relais_choisi(std::env::var("GLUCOSE_RELAIS").ok().as_deref())
}

fn relais_choisi(choisi: Option<&str>) -> Result<String, String> {
    let Some(racine) = choisi.map(str::trim).filter(|r| !r.is_empty()) else {
        return Ok(RELAIS.to_string());
    };
    let sur = crate::plateforme::sources::decouper(racine).is_some_and(|a| {
        a.securise || matches!(a.hote.as_str(), "localhost" | "127.0.0.1" | "[::1]")
    });
    match sur && !racine.contains(['?', '#']) {
        true => Ok(racine.to_string()),
        false => Err(format!(
            "le serveur choisi par GLUCOSE_RELAIS, « {racine} », n'est pas une adresse https:// : rien ne part"
        )),
    }
}

/// **Les adresses d'un Glucose** sur son relais — toutes tirées de deux choses : le relais, et
/// l'identifiant de ce Glucose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adresses {
    racine: String,
    id: String,
}

impl Adresses {
    pub fn nouvelles(racine: &str, id: &str) -> Self {
        Self {
            racine: racine.trim_end_matches('/').to_string(),
            id: id.to_string(),
        }
    }

    /// La base de ce Glucose : l'émetteur de ses clés (RFC 8414 `issuer`).
    pub fn base(&self) -> String {
        format!("{}/g/{}", self.racine, self.id)
    }

    /// **L'adresse à donner à une IA** : celle de sa porte MCP.
    pub fn mcp(&self) -> String {
        format!("{}/mcp", self.base())
    }

    /// Le WebSocket par lequel Glucose se relie.
    pub fn websocket(&self) -> String {
        let racine = self
            .racine
            .replacen("https://", "wss://", 1)
            .replacen("http://", "ws://", 1);
        format!("{racine}/g/{}/glucose", self.id)
    }
}

#[cfg(test)]
mod tests;
