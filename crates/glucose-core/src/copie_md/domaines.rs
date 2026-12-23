//! **Les domaines d'un texte, en tête de son `.md`** (NASA, règle d'or 2 ; fiche 276) : sans eux, la
//! copie de secours perdait le sens qui traverse les membranes et les fichiers. Un en-tête YAML, celui
//! d'Obsidian (« Properties ») et des générateurs de sites : `tags`, les noms en étiquettes (Obsidian
//! n'en accepte aucune qui contienne une espace : « Python serpent » devient `Python-serpent`), puis
//! `domaines`, chaque nom exact et son poids — le poids est du sens, il ne se perd pas.
//!
//! Un texte porte aussi les domaines de ses membranes (DOM-6, la loi de `decrire_le_tableau`, ici
//! réutilisée et non recopiée) : lu seul, hors de Glucose, il doit les dire ; `herite: true` le marque.

use crate::store::agents::{decrire_le_tableau, Decrit, DomaineDecrit};
use crate::types::{Board, Domain};
use std::collections::HashMap;

/// L'en-tête de chaque nœud du tableau qui porte un domaine ou en hérite, par identifiant.
pub(super) fn en_tetes(b: &Board, catalogue: &[Domain]) -> HashMap<String, String> {
    decrire_le_tableau(b, catalogue)
        .iter()
        .filter_map(|d| Some((d.id.clone(), en_tete(d)?)))
        .collect()
}

/// L'en-tête d'un nœud, ou rien s'il n'appartient à aucun domaine (un poids nul n'est pas une
/// appartenance).
fn en_tete(d: &Decrit) -> Option<String> {
    let portes = d.domaines.iter().map(|p| (p, false));
    let herites = d.herites.iter().map(|h| (&h.domaine, true));
    let tous: Vec<(&DomaineDecrit, bool)> = portes
        .chain(herites)
        .filter(|(p, _)| p.poids > 0.0)
        .collect();
    if tous.is_empty() {
        return None;
    }
    // Deux noms peuvent donner la même étiquette (« Python serpent », « Python-serpent ») : Obsidian
    // lit alors deux fois la même, sans dommage ; `domaines`, lui, les distingue.
    let mut s = String::from("---\ntags:\n");
    for (p, _) in &tous {
        s.push_str(&format!("  - \"{}\"\n", etiquette(&p.nom)));
    }
    s.push_str("domaines:\n");
    for (p, herite) in &tous {
        s.push_str(&format!(
            "  - nom: \"{}\"\n    poids: {}\n",
            echappe(&p.nom),
            p.poids
        ));
        if *herite {
            s.push_str("    herite: true\n");
        }
    }
    s.push_str("---\n\n");
    Some(s)
}

/// **Le texte d'un `.md` de la copie, sans l'en-tête que [`en_tete`] lui a mis** : ses domaines, la carte
/// `.canvas` les dit. L'en-tête de quelqu'un d'autre reste : c'est son texte.
pub fn sans_en_tete(md: &str) -> &str {
    let le_notre = |s: &&str| s.starts_with("---\ntags:\n  - \"");
    let Some((tete, texte)) = Some(md)
        .filter(le_notre)
        .and_then(|s| s.split_once("\n---\n\n"))
    else {
        return md;
    };
    if tete.contains("\ndomaines:\n  - nom: \"") {
        texte
    } else {
        md
    }
}

/// **Une étiquette qu'Obsidian accepte** : ni espace ni ponctuation sauf `_`, `-` et `/` (les
/// lettres de toute langue et les émojis restent), jamais vide ni seulement des chiffres.
pub(super) fn etiquette(nom: &str) -> String {
    let brut: String = nom
        .chars()
        .map(|c| {
            let refuse = c.is_whitespace()
                || c.is_control()
                || (c.is_ascii_punctuation() && !"_-/".contains(c));
            if refuse {
                '-'
            } else {
                c
            }
        })
        .collect();
    let net = brut
        .split('-')
        .filter(|m| !m.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let net = net.trim_matches('/').to_string();
    if net.chars().all(|c| c.is_ascii_digit()) {
        return format!("domaine-{net}").trim_end_matches('-').to_string();
    }
    net
}

/// Une chaîne YAML entre guillemets : `\` et `"` échappés, les sauts de ligne aussi.
fn echappe(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '"' => o.push_str("\\\""),
            '\n' => o.push_str("\\n"),
            c if c.is_control() => o.push(' '),
            c => o.push(c),
        }
    }
    o
}
