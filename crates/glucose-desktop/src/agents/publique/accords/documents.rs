//! **Quels documents ouvre un accès à tout un document** (🐞 317) : ceux que l'utilisateur a nommés, un par un.
//!
//! # ACCES-6 — un accès vaut pour le document qu'on a dit
//!
//! La question nomme un document ; c'est celui-là qui s'ouvre, et aucun autre. Il se reconnaît à son fichier
//! (ACCES-3), jamais à son nom. « Tous mes documents » existe, à part, et se choisit en toutes lettres.
//!
//! Un accord d'avant n'a rien noté : il n'ouvre rien tant que l'utilisateur n'a pas répondu (ACCES-4).

use crate::agents::json::Json;
use crate::agents::publique::oauth::lisible;
use crate::plateforme::numero;
use std::path::Path;

/// Au-delà, le nom d'un document pousserait le reste de la phrase hors de l'écran.
const NOM_ENTIER: usize = 48;

/// **Un document ouvert à une IA.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// Ce qui le reconnaît ([`crate::persist::ecriture::Ecriture::document_tenu`]).
    pub tenu: String,
    /// Où il était la dernière fois : pour le nommer, jamais pour le reconnaître. Rien, s'il n'est pas enregistré.
    pub chemin: Option<String>,
    /// Accordé pendant qu'il n'était pas enregistré : ne s'écrit jamais, même enregistré depuis.
    pub cette_fois: bool,
}

impl Document {
    /// Son nom, entre guillemets.
    pub fn nom(&self) -> String {
        nommer(self.chemin.as_deref())
    }

    /// **N'est-il plus là où il était ?** Regarde le disque.
    pub fn introuvable(&self) -> bool {
        self.chemin.as_deref().is_some_and(|chemin| {
            let la = numero::de(Path::new(chemin));
            let sien = self.tenu.split_once('/').map(|(numero, _)| numero);
            la.as_deref() != sien
        })
    }

    fn ecrire(&self) -> Json {
        let mut champs = vec![("document", Json::from(self.tenu.as_str()))];
        champs.extend(
            self.chemin
                .as_deref()
                .map(|chemin| ("chemin", Json::from(chemin))),
        );
        Json::objet(champs)
    }

    fn lire(j: &Json) -> Option<Self> {
        let tenu = j.get("document")?.as_str().filter(|t| !t.is_empty())?;
        Some(Self {
            tenu: tenu.to_string(),
            chemin: j.get("chemin").and_then(Json::as_str).map(str::to_string),
            cette_fois: false,
        })
    }
}

/// **Le nom d'un document, tel qu'une phrase le dit.** Un fichier reçu porte le nom qu'on a voulu : rien
/// d'invisible, ni guillemet. Trop long, ses deux bouts restent : c'est souvent à la fin que deux noms diffèrent.
pub fn nommer(chemin: Option<&str>) -> String {
    let nom = (chemin.map(Path::new)).and_then(Path::file_stem);
    let nom = lisible(&nom.unwrap_or_default().to_string_lossy());
    let signes: Vec<char> = nom.chars().collect();
    let dit = match signes.len() {
        0 => return "ton document sans nom".into(),
        n if n <= NOM_ENTIER => nom,
        n => {
            let bout = |s: &[char]| s.iter().collect::<String>();
            let cote = NOM_ENTIER / 2;
            format!("{}…{}", bout(&signes[..cote]), bout(&signes[n - cote..]))
        }
    };
    format!("« {dit} »")
}

/// **Lesquels.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lesquels {
    /// Accordé avant que Glucose ne le note.
    DAvant,
    Ceux(Vec<Document>),
    /// Tous, et ceux que l'utilisateur ouvrira plus tard.
    Tous,
}

impl Lesquels {
    /// Le document qui se reconnaît ainsi en est-il ?
    pub fn couvre(&self, tenu: Option<&str>) -> bool {
        match self {
            Lesquels::DAvant => false,
            Lesquels::Tous => true,
            Lesquels::Ceux(docs) => docs.iter().any(|d| Some(d.tenu.as_str()) == tenu),
        }
    }

    /// Ceux qu'il a nommés.
    pub fn nommes(&self) -> &[Document] {
        match self {
            Lesquels::Ceux(docs) => docs,
            Lesquels::DAvant | Lesquels::Tous => &[],
        }
    }

    /// « dans « Projet », « Journal » » ; rien pour un accord d'avant, qui ne l'a pas noté.
    pub(super) fn en_mots(&self) -> String {
        const DITS: usize = 3;
        let docs = match self {
            Lesquels::DAvant => return String::new(),
            Lesquels::Tous => return " dans tous tes documents".into(),
            Lesquels::Ceux(docs) if docs.is_empty() => {
                return ", mais dans aucun document pour l'instant".into();
            }
            Lesquels::Ceux(docs) => docs,
        };
        let noms: Vec<String> = docs.iter().take(DITS).map(Document::nom).collect();
        let reste = match docs.len().saturating_sub(DITS) {
            0 => String::new(),
            1 => " et un autre".into(),
            n => format!(" et {n} autres"),
        };
        format!(" dans {}{reste}", noms.join(", "))
    }

    /// Ce que le disque en garde ; `None` s'il n'y a rien à y ajouter.
    pub(super) fn ecrire(&self) -> Option<Json> {
        let Lesquels::Ceux(docs) = self else {
            return None;
        };
        let durables = docs.iter().filter(|d| !d.cette_fois);
        Some(Json::Liste(durables.map(Document::ecrire).collect()))
    }

    /// Un seul illisible, et l'accord entier s'ignore (ACCES-1).
    pub(super) fn lire(j: &Json) -> Option<Self> {
        let docs: Option<Vec<Document>> = j.as_liste()?.iter().map(Document::lire).collect();
        Some(Lesquels::Ceux(docs?))
    }
}
