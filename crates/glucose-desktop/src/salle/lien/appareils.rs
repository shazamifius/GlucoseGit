//! **Les appareils d'une salle, côté fil** (fiche 262) : le secret que cet appareil prouve à
//! l'entrée, le nom qu'il s'y donne (scellé : la salle ne le lit pas), et la liste que
//! l'administrateur demande. La loi de la porte vit dans le serveur (`outils/porte/src/appareils.js`).

use crate::agents::json::Json;
use glucose_core::salle::morceaux;

/// **Cet appareil**, tel qu'il se présente à une salle. Sans graine : un appareil anonyme.
#[derive(Clone, Default)]
pub struct Moi {
    /// Le secret de la machine, dont chaque salle reçoit un dérivé différent.
    pub graine: Option<[u8; 32]>,
    pub nom: String,
    pub couleur: u8,
}

/// Un appareil que la salle a vu entrer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Appareil {
    /// Son nom public dans la salle, celui qu'on bannit.
    pub id: String,
    /// `admin`, `ecrit` ou `lit`.
    pub grade: String,
    /// La dernière fois, en millisecondes Unix.
    pub vu: u64,
    pub banni: bool,
    pub en_ligne: bool,
    /// Le nom qu'il s'est donné, descellé ; `None` s'il n'en a pas donné ou s'il ne se lit pas.
    pub nom: Option<String>,
}

/// La liste, et si la porte laisse entrer des appareils jamais vus.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Liste {
    pub nouveaux: bool,
    /// Les connexions ouvertes sans appareil : un Glucose d'avant, sans nom ni bouton.
    pub anonymes: u64,
    pub appareils: Vec<Appareil>,
}

fn message(paires: Vec<(&str, Json)>) -> String {
    super::message(paires)
}

pub fn dire_qui() -> String {
    message(vec![("t", Json::texte("qui"))])
}

pub fn dire_bannir(id: &str) -> String {
    message(vec![("t", Json::texte("bannir")), ("i", Json::texte(id))])
}

pub fn dire_pardonner(id: &str) -> String {
    message(vec![
        ("t", Json::texte("pardonner")),
        ("i", Json::texte(id)),
    ])
}

pub fn dire_ouvrir_aux_nouveaux() -> String {
    message(vec![
        ("t", Json::texte("nouveaux")),
        ("ouvert", Json::Bool(true)),
    ])
}

/// « Voici mon nom » : la couleur puis le nom, scellés par la clé de la salle.
pub fn dire_moi(moi: &Moi, cle: &[u8; 32], salle: &str, nonce: [u8; 12]) -> String {
    let clair = format!("{}\n{}", moi.couleur, moi.nom);
    let o = morceaux::sceller_curseur(cle, salle, clair.as_bytes(), nonce);
    message(vec![("t", Json::texte("moi")), ("o", Json::texte(o))])
}

/// **La réponse « qui »** de la salle.
pub fn lire(m: &Json, cle: &[u8; 32], salle: &str) -> Option<Liste> {
    let nom = |o: &str| {
        let clair = morceaux::ouvrir_curseur(cle, salle, o)?;
        let texte = String::from_utf8(clair).ok()?;
        crate::app::collaborer::identite::nom_propre(texte.split_once('\n')?.1)
    };
    let un = |a: &Json| {
        let champ = |c: &str| a.get(c).and_then(Json::as_str);
        let oui = |c: &str| a.get(c).and_then(Json::as_bool) == Some(true);
        Some(Appareil {
            id: champ("i")?.to_string(),
            grade: champ("grade")?.to_string(),
            vu: a.get("vu").and_then(Json::as_f64).map_or(0, |v| v as u64),
            banni: oui("banni"),
            en_ligne: oui("ligne"),
            nom: champ("o").and_then(nom),
        })
    };
    Some(Liste {
        anonymes: m
            .get("anonymes")
            .and_then(Json::as_f64)
            .map_or(0, |n| n as u64),
        nouveaux: m.get("nouveaux").and_then(Json::as_bool)?,
        appareils: m.get("a")?.as_liste()?.iter().filter_map(un).collect(),
    })
}
