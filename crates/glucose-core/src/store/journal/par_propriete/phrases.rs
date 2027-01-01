//! **Ce qui s'est perdu, en mots** : le champ, et le nœud qui le portait.

use crate::store::journal::Edit;
use crate::types::{Annotation, Project};

/// **Un champ en mots**, pour la phrase de celui qui perd.
pub fn en_mots(champ: &str) -> &'static str {
    match champ {
        "x" | "y" | "x2" | "y2" | "waypoints" => "la place",
        "width" | "height" => "la taille",
        "text" | "long_text" | "name" => "le texte",
        "color" => "la couleur",
        "bg_color" => "le papier",
        "font_size" => "la taille des lettres",
        "rotation" => "la rotation",
        "opacite" => "l'opacité",
        "crop" => "le recadrage",
        "domains" | "tags" => "les domaines",
        "membrane_id" => "la membrane",
        "source_id" | "target_id" | "source_block_id" | "target_block_id" => "les bouts",
        "predicate" | "arrow_type" | "arrow_bidirectional" => "la relation",
        "curtains" => "les rideaux",
        "la sorte" | "le tout" => "le tout",
        _ => "un réglage",
    }
}

/// Le nœud, tel qu'on le reconnaît — sa sorte et ses premiers mots —, précédé de « de ».
pub fn du_noeud(projet: &Project, nom: &str) -> String {
    du_noeud_s_il_y_est(projet, nom).unwrap_or_else(|| "de ce qui a été retiré depuis".into())
}

/// Le même, ou rien : il n'est plus dans le document.
pub fn du_noeud_s_il_y_est(projet: &Project, nom: &str) -> Option<String> {
    for b in &projet.boards {
        if let Some(a) = b.annotations.iter().find(|a| a.id() == nom) {
            return Some(une_note(a));
        }
        if b.images.iter().any(|i| i.id == nom) {
            return Some("d'une photo".into());
        }
        if let Some(d) = b.folders.iter().find(|d| d.id == nom) {
            return Some(format!("du dossier « {} »", debut(&d.name)));
        }
        if let Some(c) = b.panels.iter().find(|c| c.id == nom) {
            return Some(format!("de la case « {} »", debut(&c.description)));
        }
        if b.storyboards.iter().any(|s| s.id == nom) {
            return Some("du storyboard".into());
        }
    }
    if let Some(b) = projet.boards.iter().find(|b| b.id == nom) {
        return Some(format!("de l'onglet « {} »", debut(&b.name)));
    }
    // Un bloc du document, déjà en mots (« le nom du document »).
    nom.strip_prefix("le ").map(|reste| format!("du {reste}"))
}

/// Le nœud que cette édition retire, dit de même : il n'est plus dans le document, elle seule le porte encore.
pub fn du_retire(e: &Edit) -> Option<String> {
    match e {
        Edit::Annotation { slot, .. } => slot.before.as_deref().map(une_note),
        Edit::Image { slot, .. } => slot.before.as_ref().map(|_| "de la photo".into()),
        Edit::Folder { slot, .. } => {
            (slot.before.as_ref()).map(|d| format!("du dossier « {} »", debut(&d.name)))
        }
        _ => None,
    }
}

fn une_note(a: &Annotation) -> String {
    let sorte = match a {
        Annotation::Text { .. } => "du texte",
        Annotation::Sticky { .. } => "du post-it",
        Annotation::Arrow { .. } => "de la flèche",
        Annotation::Membrane { .. } => "de la membrane",
    };
    match a.own_text().filter(|t| !t.trim().is_empty()) {
        Some(t) => format!("{sorte} « {} »", debut(&t)),
        None => sorte.into(),
    }
}

/// Les premiers mots, sur une ligne.
fn debut(texte: &str) -> String {
    let ligne = texte
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim();
    let mut d: String = ligne.chars().take(30).collect();
    if ligne.chars().count() > 30 {
        d.push('…');
    }
    d
}
