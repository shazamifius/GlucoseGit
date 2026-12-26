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

    /// Ce que cet outil vient de poser, dit à l'utilisateur — ou `None` pour ceux qui ne
    /// posent rien.
    ///
    /// C'est l'outil qui le sait, donc c'est lui qui le dit. Chaque fabrique portait son
    /// propre message : quatre sites pour un seul événement, donc quatre formulations à
    /// tenir d'accord, et une de plus à chaque outil ajouté.
    pub fn creation_label(self) -> Option<&'static str> {
        match self {
            Self::Select | Self::Pan => None,
            Self::Text => Some("Édition du texte"),
            Self::Sticky => Some("Édition du sticky"),
            Self::Arrow => Some("Flèche ajoutée"),
            Self::Folder => Some("Dossier créé"),
            Self::Membrane => Some("Membrane créée"),
        }
    }
}
