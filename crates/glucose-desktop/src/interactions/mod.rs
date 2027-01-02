//! Les interactions : ce que l'utilisateur fait, traduit en ce que le document et l'interface
//! font.
//!
//! Chaque module est une responsabilité d'interaction, courte et lisible — et, autant que
//! possible, testable sans fenêtre (fiche 05 § 7.1).

mod aimant;
mod allumer;
pub mod ancrage;
pub(crate) mod ancre;
pub mod arrow_edit;
pub mod barre;
pub mod bord;
pub mod champ;
pub mod chrome;
mod clic_droit;
pub mod clipboard;
mod coalescence;
pub mod colonnes;
pub mod couleurs;
pub mod cursor;
pub mod dater;
pub mod depot_web;
pub mod detourer;
pub mod domains;
pub mod drag;
pub mod drop;
pub mod echelle;
pub mod elan;
mod emplacement;
pub mod endroit;
mod etirer;
pub mod fenetre;
pub mod fleche_en_double;
mod fleche_fait_entrer;
pub mod fleche_touchee;
pub mod frise;
pub mod gabarit;
pub(crate) mod geste_de_photo;
mod glisse;
pub mod grouper;
mod ici;
pub mod lecture;
pub(crate) mod ligne;
pub mod links;
pub mod miroir_disque;
pub mod mouse;
mod neuve;
mod noeud_voisin;
pub mod nom_du_bouton;
pub mod onglets;
pub mod opacite_image;
pub mod operateurs;
pub(crate) mod ordre;
pub(crate) mod ouvrir_le_choisi;
pub(crate) mod page;
pub mod pan_zoom;
pub mod panels;
mod passe_choisi;
pub mod pave;
pub mod pick;
pub mod pincement;
pub mod placement;
mod plus;
mod plusieurs_au_doigt;
pub mod presse_papiers;
pub mod question;
pub(crate) mod quoi_de_neuf;
pub mod recadrage;
pub mod reference;
pub mod renommer;
pub mod repondre;
pub mod resize;
pub mod retour;
pub mod retrouver;
pub mod roue;
pub mod script_disque;
pub mod selection;
pub mod shortcuts;
pub mod signets;
pub mod storyboard;
pub mod suivre;
pub(crate) mod suppression;
pub mod survol;
pub mod temps;
pub mod text_edit;
pub mod text_entry;
pub mod text_mouse;
pub mod texte_serre;
pub mod tools;
pub mod toucher;
pub mod tourner;
pub mod trace;
pub mod video;
pub mod vol;
pub mod zen;
pub mod zone;
pub mod zoom_clavier;

#[cfg(test)]
mod aligner_tests;
#[cfg(test)]
mod arbre_tests;
#[cfg(test)]
mod empiler_tests;
#[cfg(test)]
mod ensemble_tests;
#[cfg(test)]
mod fantome_tests;
#[cfg(test)]
mod image_voisine_tests;
#[cfg(test)]
mod lecteurs_minimisee_tests;
#[cfg(test)]
mod mesure_du_cadre_tests;
