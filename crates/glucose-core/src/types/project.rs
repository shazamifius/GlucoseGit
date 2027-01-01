//! Le projet : ses tableaux, ses domaines, ses presets, ses zones — et le magasin des actifs.

use super::{Annotation, Board, Domain, Id};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq)]
pub struct PresetSlot {
    pub id: String,
    pub name: String,
    pub color: String,
    pub description: String,
    pub order: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub description: String,
    pub slots: Vec<PresetSlot>,
    pub is_builtin: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoardZone {
    pub slot_id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl BoardZone {
    pub fn new(slot_id: impl Into<String>, x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            slot_id: slot_id.into(),
            x,
            y,
            width,
            height,
        }
    }

    /// La boîte de la zone — son bandeau est dedans.
    pub fn rect(&self) -> crate::geometry::Rect {
        crate::geometry::Rect::new(self.x, self.y, self.width, self.height)
    }
}

/// Magasin d'actifs binaires indépendant du document (Roadmap 1.20, R-04).
/// Les octets bruts des images ne polluent plus jamais les snapshots de la pile d'undo.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AssetStore {
    /// Deux clés d'une même image tiennent les mêmes octets, une seule fois en mémoire (🐞 302).
    pub blobs: HashMap<String, Arc<Vec<u8>>>,
}

impl AssetStore {
    pub fn new() -> Self {
        Self {
            blobs: HashMap::new(),
        }
    }

    pub fn insert(&mut self, id: impl Into<String>, bytes: impl Into<Arc<Vec<u8>>>) {
        self.blobs.insert(id.into(), bytes.into());
    }

    pub fn get(&self, id: &str) -> Option<&[u8]> {
        self.blobs.get(id).map(|v| v.as_slice())
    }

    /// Les mêmes octets, à garder sans les recopier.
    pub fn partager(&self, id: &str) -> Option<Arc<Vec<u8>>> {
        self.blobs.get(id).cloned()
    }

    pub fn len(&self) -> usize {
        self.blobs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.blobs.is_empty()
    }
}

// ── Projet ──────────────────────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    pub version: String,
    pub name: String,
    pub boards: Vec<Board>,
    pub active_board_id: Id,
    pub presets: Vec<Preset>,
    pub domains: Vec<Domain>,
    pub collab_url: Option<String>,
    pub asset_channel_url: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    /// Ce que la lecture a ramené dans le monde, jusqu'à ce qu'une porte le dise : jamais écrit.
    pub ramenes: crate::monde::Ramenes,
}

impl Project {
    /// Toutes les images du projet, tableau après tableau.
    pub fn toutes_les_images(&self) -> impl Iterator<Item = &super::BoardImage> {
        self.boards.iter().flat_map(|b| b.images.iter())
    }

    /// Toutes les images du projet, à modifier — ce que fait un import, avant que le projet ne
    /// devienne un document.
    pub fn toutes_les_images_mut(&mut self) -> impl Iterator<Item = &mut super::BoardImage> {
        self.boards.iter_mut().flat_map(|b| b.images.iter_mut())
    }

    /// L'annotation `id` du tableau `tableau`, si elle y est.
    pub fn annotation(&self, tableau: &str, id: &str) -> Option<&super::Annotation> {
        self.boards
            .iter()
            .find(|b| b.id == tableau)?
            .annotations
            .iter()
            .find(|a| a.id() == id)
    }

    /// L'annotation au rang `rang` du tableau `tableau` — les rangs que porte un déplacement du
    /// journal (`Edit::Translation`).
    pub fn annotation_au_rang(&self, tableau: &str, rang: usize) -> Option<&super::Annotation> {
        self.boards
            .iter()
            .find(|b| b.id == tableau)?
            .annotations
            .get(rang)
    }

    /// Les annotations de tous les tableaux, dans leur ordre.
    pub fn toutes_les_annotations(&self) -> impl Iterator<Item = &Annotation> {
        self.boards.iter().flat_map(|b| &b.annotations)
    }

    /// Le nom de chaque image et de chaque annotation, de tous les tableaux.
    pub fn noms_des_noeuds(&self) -> std::collections::HashSet<String> {
        let images = self.toutes_les_images().map(|i| i.id.clone());
        let annotations = self.toutes_les_annotations().map(|a| a.id().to_string());
        images.chain(annotations).collect()
    }

    /// Les mêmes, chacune avec l'identifiant de son tableau.
    pub fn annotations_et_leur_tableau(&self) -> impl Iterator<Item = (&str, &Annotation)> {
        let tableaux = self.boards.iter();
        tableaux.flat_map(|b| b.annotations.iter().map(move |a| (b.id.as_str(), a)))
    }

    /// Le nombre d'annotations de tous les tableaux.
    pub fn nombre_d_annotations(&self) -> usize {
        self.boards.iter().map(|b| b.annotations.len()).sum()
    }

    /// Le nombre de flèches de tous les tableaux.
    pub fn nombre_de_fleches(&self) -> usize {
        let fleche = |a: &&Annotation| matches!(a, Annotation::Arrow { .. });
        self.toutes_les_annotations().filter(fleche).count()
    }

    pub fn new(name: impl Into<String>) -> Self {
        let board = Board::new("main", Board::nom_d_office(1));
        let active_id = board.id.clone();
        Self {
            version: "1.0.0".into(),
            name: name.into(),
            boards: vec![board],
            active_board_id: active_id,
            presets: Vec::new(),
            domains: Vec::new(),
            collab_url: None,
            asset_channel_url: None,
            created_at: 0,
            updated_at: 0,
            ramenes: Default::default(),
        }
    }
}
