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
    /// Les IA : 0 rien, 1 il demande, 2 accordées.
    pub ia: u8,
    /// Le nom qu'il s'est donné, descellé ; `None` s'il n'en a pas donné ou s'il ne se lit pas.
    pub nom: Option<String>,
}

/// La liste, et si la porte laisse entrer des appareils jamais vus.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Liste {
    pub nouveaux: bool,
    /// Les connexions ouvertes sans appareil : un Glucose d'avant, sans nom ni bouton.
    pub anonymes: u64,
    /// Les IA des invités sont libres, sans demande.
    pub ia_libre: bool,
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

pub fn dire_ia_demande() -> String {
    message(vec![("t", Json::texte("ia_demande"))])
}

pub fn dire_ia_accord(id: &str, oui: bool) -> String {
    message(vec![
        ("t", Json::texte("ia_accord")),
        ("i", Json::texte(id)),
        ("oui", Json::Bool(oui)),
    ])
}

pub fn dire_ia_libre(libre: bool) -> String {
    message(vec![
        ("t", Json::texte("ia_libre")),
        ("libre", Json::Bool(libre)),
    ])
}

/// Ce que la salle dit, hors de la liste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mot {
    /// À chaque entrée : a-t-elle un administrateur, cet appareil peut-il brancher une IA,
    /// combien d'autres le demandent (dit au seul administrateur), et sait-elle s'effacer (une salle
    /// d'avant la fiche 503 n'en dit rien : elle ne sait pas).
    Etat {
        administree: bool,
        ia: bool,
        demandes: u64,
        efface: bool,
    },
    /// L'accord vient de changer.
    Droit(bool),
    /// Un appareil demande à brancher une IA.
    Demande,
}

/// Lit « à jour », « ia » ou « ia demandée » ; une salle d'avant ne dit rien.
pub fn mot(m: &Json) -> Option<Mot> {
    let oui = |c: &str| m.get(c).and_then(Json::as_bool);
    match m.get("t").and_then(Json::as_str)? {
        "a_jour" => Some(Mot::Etat {
            administree: oui("admin")?,
            ia: oui("ia")?,
            demandes: m.get("demandes").and_then(Json::as_f64).unwrap_or(0.0) as u64,
            efface: oui("efface").unwrap_or(false),
        }),
        "ia" => oui("droit").map(Mot::Droit),
        "ia_demandee" => Some(Mot::Demande),
        _ => None,
    }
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
            ia: a.get("ia").and_then(Json::as_f64).map_or(0, |v| v as u8),
            nom: champ("o").and_then(nom),
        })
    };
    Some(Liste {
        ia_libre: m.get("ia_libre").and_then(Json::as_bool) == Some(true),
        anonymes: m
            .get("anonymes")
            .and_then(Json::as_f64)
            .map_or(0, |n| n as u64),
        nouveaux: m.get("nouveaux").and_then(Json::as_bool)?,
        appareils: m.get("a")?.as_liste()?.iter().filter_map(un).collect(),
    })
}
