//! Glucose Core Engine — 100% Rust Standard Library (0 dépendance).
//!
//! Contient l'intégralité du modèle de données, de la géométrie, des moteurs
//! d'alignement intelligent, de priorité de sélection, d'espace de membranes,
//! de mode focus, de modèle de rideaux, d'ancres de flèches et de textes,
//! d'index spatial, de graphe de miroirs, de déduplication d'assets, d'export
//! et de **persistance** (le format `.glucose` v2, cf. [`persist`]).

pub mod amener;
pub mod anim;
pub mod arena;
pub mod arrow;
pub mod arrow_anchor;
pub mod bordures;
pub mod chemin;
pub mod chiffre;
pub mod compter;
pub mod copie_md;
pub mod couleur;
pub mod courbes;
pub mod cout;
pub mod curtain_model;
pub mod curtain_panel;
pub mod detourage;
pub mod discretion;
pub mod encodage;
pub mod error;
pub mod export;
pub mod file_kind;
pub mod fixed;
pub mod gabarits;
pub mod geometry;
pub mod groupe;
pub mod hasard;
pub mod hash;
pub mod hit_priority;
pub mod layout;
pub mod lentille;
pub mod membrane_focus;
pub mod membrane_forme;
pub mod membrane_reduite;
pub mod membrane_space;
pub mod membrane_stretch;
pub mod membrane_titre;
pub mod miroir_disque;
pub mod mirror_graph;
pub mod monde;
pub mod occlusion;
pub mod persist;
pub mod plus;
pub mod quadtree;
pub mod raccourcis;
pub mod rapide;
pub mod recensement;
pub mod recherche;
pub mod report;
pub mod resize;
pub mod rotate;
pub mod salle;
pub mod sens;
pub mod smart_align;
pub mod store;
pub mod synth;
pub mod text;
pub mod text_anchors;
pub mod timeline;
pub mod tuile;
pub mod types;
