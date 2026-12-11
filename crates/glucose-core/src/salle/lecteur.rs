//! **Ce qu'un autre appareil sait lire**, appris de ses lettres (🐞 99, fiche 329).
//!
//! Une version plus ancienne saute en silence une lettre d'un schéma qu'elle ne connaît pas : un
//! texte posé ici n'apparaît pas chez elle, et elle ne peut pas le dire (on ne corrige plus une
//! version publiée). C'est donc l'appareil à jour qui doit le savoir, et le dire — jamais à tort.
//!
//! Ce qu'on en sait, des versions publiées (lues à leurs tags) :
//! - la beta.6 lit jusqu'au schéma 6, et ne connaît ni la sélection ni cette annonce ;
//! - de la beta.7 à la beta.12, toutes lisent jusqu'au 15, et envoient leur sélection à leur
//!   arrivée et à chaque bonjour (REGARD-1) ;
//! - depuis la fiche 329, chacune annonce jusqu'où elle lit ([`Corps::Lecture`]) **juste avant**
//!   sa sélection, sur le même fil des curseurs, qui garde l'ordre.
//!
//! D'où : une sélection reçue sans annonce avant elle vient d'une beta.7 à 12 — elle lit
//! exactement jusqu'au 15 ; une annonce dit le reste. Un appareil qui n'a envoyé ni l'une ni
//! l'autre est peut-être une beta.6 : on ne sait que le plancher de toute lettre.

use super::lettre::Corps;
use crate::persist::SCHEMA_ECRIT_AU_MOINS;

/// Jusqu'où lisent toutes les versions de la beta.7 à la beta.12 (`DOCUMENT_VERSION` à leurs tags).
const LES_BETAS_7_A_12_LISENT: u16 = 15;

/// **Ce qu'on sait de ce qu'il lit.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lecteur {
    /// Au moins ce schéma, peut-être plus : il ne s'est pas encore dit.
    AuMoins(u16),
    /// Exactement jusqu'à ce schéma : il l'a annoncé, ou sa sélection sans annonce l'a trahi.
    JusquA(u16),
}

impl Default for Lecteur {
    /// Ce qu'on sait de tout appareil d'une salle : il lit au moins le plancher de toute lettre.
    fn default() -> Self {
        Lecteur::AuMoins(SCHEMA_ECRIT_AU_MOINS)
    }
}

impl Lecteur {
    /// **Ce qu'une de ses lettres apprend en plus.**
    #[must_use]
    pub fn apprendre(self, corps: &Corps) -> Self {
        match (corps, self) {
            (Corps::Lecture { jusqu_au_schema }, _) => Lecteur::JusquA(*jusqu_au_schema),
            (Corps::Selection { .. }, Lecteur::AuMoins(_)) => {
                Lecteur::JusquA(LES_BETAS_7_A_12_LISENT)
            }
            _ => self,
        }
    }

    /// **Lit-il une lettre de ce schéma ?** `Some` quand c'est sûr, `None` quand on ne sait pas.
    pub fn lit(self, schema: u16) -> Option<bool> {
        match self {
            Lecteur::JusquA(n) => Some(schema <= n),
            Lecteur::AuMoins(n) => (schema <= n).then_some(true),
        }
    }
}
