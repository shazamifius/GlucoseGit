//! **L'outil en main** : son icône, son nom, et ce qu'il dit avoir posé.

use crate::icons::IconType;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTool {
    Select,
    Pan,
    Text,
    Sticky,
    Arrow,
    Folder,
    Membrane,
}

impl ActiveTool {
    /// L'icône qui le désigne dans la barre.
    ///
    /// C'est l'outil qui la connaît, comme il connaît son message de création : la table qui
    /// les appariait dans la mise en page devait être tenue d'accord avec cette énumération,
    /// et un outil ajouté sans y penser aurait pris l'icône du voisin.
    pub fn icone(self) -> IconType {
        match self {
            Self::Select => IconType::Select,
            Self::Pan => IconType::Pan,
            Self::Text => IconType::Text,
            Self::Sticky => IconType::Sticky,
            Self::Arrow => IconType::Arrow,
            Self::Folder => IconType::Folder,
            Self::Membrane => IconType::Membrane,
        }
    }

    /// **Son nom**, que le rail écrit à côté de l'icône (fiche 58) — celui de l'infobulle de
    /// Glucose Tauri, dans les mots de Glucose (« post-it », pas « note sticky »).
    pub fn nom(self) -> &'static str {
        match self {
            Self::Select => "Sélectionner",
            Self::Pan => "Déplacer la vue",
            Self::Text => "Texte",
            Self::Sticky => "Post-it",
            Self::Arrow => "Flèche",
            Self::Folder => "Dossier",
            Self::Membrane => "Membrane",
        }
    }

    /// **Le geste qu'il attend**, dit tant qu'il est en main (🐞 567). La flèche seule en a un qui ne se devine pas : les
    /// autres posent là où l'on touche.
    ///
    /// `un_touche` : elle tient déjà son premier texte (fiche 725).
    pub fn consigne(self, un_touche: bool) -> Option<&'static str> {
        (self == Self::Arrow).then_some(match un_touche {
            true => "Touche l'autre texte",
            false => "Glisse d'un texte à l'autre",
        })
    }

    /// Ce que cet outil vient de poser, dit à l'utilisateur — ou `None` pour ceux qui ne
    /// posent rien, et pour la flèche, qui ne dit ce qu'elle relie qu'une fois lâchée (🐞 567).
    ///
    /// C'est l'outil qui le sait, donc c'est lui qui le dit. Chaque fabrique portait son
    /// propre message : quatre sites pour un seul événement, donc quatre formulations à
    /// tenir d'accord, et une de plus à chaque outil ajouté.
    pub fn creation_label(self) -> Option<&'static str> {
        match self {
            Self::Select | Self::Pan | Self::Arrow => None,
            Self::Text => Some("Édition du texte"),
            Self::Sticky => Some("Édition du post-it"),
            Self::Folder => Some("Dossier créé"),
            Self::Membrane => Some("Membrane créée"),
        }
    }
}
