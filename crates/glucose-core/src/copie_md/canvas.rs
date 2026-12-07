//! **La carte d'un tableau, au format ouvert JSON Canvas 1.0** (jsoncanvas.org, publié le
//! 11/03/2024 ; Obsidian, Kinopio l'ouvrent). La copie `.md` gardait les mots et perdait le sens :
//! où chaque texte est, ce qu'une flèche relie, ce qu'elle dit (sa règle : « tout a une
//! signification »). La carte le garde, en renvoyant à ces mêmes fichiers.
//!
//! * un texte ou un post-it copié : un nœud `file` vers son `.md` (chemin depuis la racine de la
//!   copie, comme Obsidian les lit quand on l'ouvre comme coffre) ; un miroir renvoie au fichier
//!   de son original — un nœud, plusieurs places ;
//! * une membrane : un nœud `group`, son titre en `label`, sa couleur propre ;
//! * une flèche entre deux de ces nœuds : une arête, son texte en `label` ; à double sens, une
//!   pointe à chaque bout. Une flèche vers ce que la copie n'a pas (un point libre) se tait ;
//! * une photo copiée : un nœud `file` vers son fichier (un coffre Obsidian l'affiche).
//!
//! La spécification veut des entiers pour les positions : on arrondit. Un groupe n'y contient ses
//! nœuds que par la géométrie — c'est déjà vrai d'une membrane de Glucose à l'œil.

use crate::geometry::Rect;
use crate::types::{Annotation, Board};
use std::collections::HashMap;
use std::fmt::Write as _;

/// **Une chaîne JSON** : guillemets, barre oblique inverse et signes de contrôle échappés.
fn chaine(s: &str) -> String {
    let mut sortie = String::with_capacity(s.len() + 2);
    sortie.push('"');
    for c in s.chars() {
        match c {
            '"' => sortie.push_str("\\\""),
            '\\' => sortie.push_str("\\\\"),
            '\n' => sortie.push_str("\\n"),
            '\r' => sortie.push_str("\\r"),
            '\t' => sortie.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(sortie, "\\u{:04x}", c as u32);
            }
            c => sortie.push(c),
        }
    }
    sortie.push('"');
    sortie
}

/// Les champs communs d'un nœud : identifiant, sorte, boîte en entiers.
fn noeud(a: &Annotation, sorte: &str) -> Option<String> {
    Some(boite(a.id(), sorte, a.rect()?))
}

fn boite(id: &str, sorte: &str, r: Rect) -> String {
    format!(
        "{{\"id\":{},\"type\":\"{sorte}\",\"x\":{},\"y\":{},\"width\":{},\"height\":{}",
        chaine(id),
        r.left.round() as i64,
        r.top.round() as i64,
        r.width.round().max(1.0) as i64,
        r.height.round().max(1.0) as i64,
    )
}

/// Le `.md` d'un texte : le sien, ou celui de l'original dont il est le miroir.
fn fichier_de<'a>(
    a: &Annotation,
    places: &'a HashMap<String, Vec<String>>,
) -> Option<&'a Vec<String>> {
    let original = match a {
        Annotation::Text { mirror_of, .. } | Annotation::Sticky { mirror_of, .. } => {
            mirror_of.as_deref().unwrap_or(a.id())
        }
        _ => return None,
    };
    places.get(original)
}

/// Un nœud de la carte, ou rien pour ce qu'elle ne montre pas.
fn le_noeud(
    a: &Annotation,
    places: &HashMap<String, Vec<String>>,
    titres: &HashMap<&str, String>,
) -> Option<String> {
    if let Annotation::Membrane { .. } = a {
        let mut n = noeud(a, "group")?;
        let titre = titres.get(a.id()).map(String::as_str).unwrap_or("");
        if !titre.is_empty() {
            let _ = write!(n, ",\"label\":{}", chaine(titre));
        }
        if let Some(c) = a.couleur_propre() {
            let _ = write!(n, ",\"color\":{}", chaine(c));
        }
        return Some(n + "}");
    }
    let chemin = fichier_de(a, places)?;
    let mut n = noeud(a, "file")?;
    let _ = write!(n, ",\"file\":{}}}", chaine(&chemin.join("/")));
    Some(n)
}

/// Une arête, si la flèche relie deux nœuds de la carte.
fn l_arete(a: &Annotation, montres: &std::collections::HashSet<&str>) -> Option<String> {
    let Annotation::Arrow {
        id,
        source_id: Some(de),
        target_id: Some(vers),
        text,
        color,
        arrow_bidirectional,
        ..
    } = a
    else {
        return None;
    };
    if !montres.contains(de.as_str()) || !montres.contains(vers.as_str()) {
        return None;
    }
    let mut e = format!(
        "{{\"id\":{},\"fromNode\":{},\"toNode\":{}",
        chaine(id),
        chaine(de),
        chaine(vers)
    );
    if *arrow_bidirectional {
        e.push_str(",\"fromEnd\":\"arrow\"");
    }
    if let Some(t) = text.as_deref().filter(|t| !t.trim().is_empty()) {
        let _ = write!(e, ",\"label\":{}", chaine(t));
    }
    if let Some(c) = color {
        let _ = write!(e, ",\"color\":{}", chaine(c));
    }
    Some(e + "}")
}

/// **La carte d'un tableau** : ses groupes d'abord (dessous), puis ses textes, ses photos, ses flèches.
/// `places` : le `.md` de chaque texte copié ; `titres` : le titre de chaque membrane.
pub fn du_tableau(
    b: &Board,
    places: &HashMap<String, Vec<String>>,
    titres: &HashMap<&str, String>,
) -> String {
    let groupes = b
        .annotations
        .iter()
        .filter(|a| matches!(a, Annotation::Membrane { .. }));
    let textes = b
        .annotations
        .iter()
        .filter(|a| !matches!(a, Annotation::Membrane { .. }));
    let mut montres = std::collections::HashSet::new();
    let mut noeuds = Vec::new();
    for a in groupes.chain(textes) {
        if let Some(n) = le_noeud(a, places, titres) {
            montres.insert(a.id());
            noeuds.push(n);
        }
    }
    for img in &b.images {
        if let Some(chemin) = places.get(&img.id) {
            let n = boite(&img.id, "file", img.rect());
            noeuds.push(format!("{n},\"file\":{}}}", chaine(&chemin.join("/"))));
            montres.insert(img.id.as_str());
        }
    }
    let aretes: Vec<String> = b
        .annotations
        .iter()
        .filter_map(|a| l_arete(a, &montres))
        .collect();
    format!(
        "{{\"nodes\":[\n{}\n],\"edges\":[\n{}\n]}}\n",
        noeuds.join(",\n"),
        aretes.join(",\n")
    )
}
