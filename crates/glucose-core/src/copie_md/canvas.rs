//! **La carte d'un tableau, au format ouvert JSON Canvas 1.0** (jsoncanvas.org, publié le
//! 11/03/2024 ; Obsidian, Kinopio l'ouvrent). La copie `.md` gardait les mots et perdait le sens :
//! où chaque texte est, ce qu'une flèche relie, ce qu'elle dit (la règle : « tout a une
//! signification »). La carte le garde, en renvoyant à ces mêmes fichiers.
//!
//! * un texte ou un post-it copié : un nœud `file` vers son `.md` (chemin depuis la racine de la
//!   copie, comme Obsidian les lit quand on l'ouvre comme coffre) ; un miroir renvoie au fichier
//!   de son original — un nœud, plusieurs places ;
//! * une membrane : un nœud `group`, son titre en `label`, sa couleur propre ;
//! * une flèche entre deux de ces nœuds : une arête, son texte en `label` ; à double sens, une
//!   pointe à chaque bout. Une flèche vers ce que la copie n'a pas (un point libre) se tait ;
//! * ce que la norme ne dit pas — un post-it plutôt qu'un texte, la relation d'une flèche, les domaines,
//!   les dates, sa réserve (579) — tient dans une clé à nous, `glucose` ([`a_nous`]) : les autres l'ignorent,
//!   [`crate::persist::json_canvas`] la relit ;
//! * une photo copiée : un nœud `file` vers son fichier (un coffre Obsidian l'affiche).
//!
//! La spécification veut des entiers pour les positions : on arrondit. Un groupe n'y contient ses
//! nœuds que par la géométrie — c'est déjà vrai d'une membrane de Glucose à l'œil.

use crate::encodage::base64_ecrire;
use crate::geometry::Rect;
use crate::store::lignee_de;
use crate::types::{Annotation, Board, Domain, DomainAssignment, Inconnu, Reserve, TemporalAnchor};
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

/// **Notre clé, `glucose`**, prête à suivre les autres : rien, si ce nœud n'a rien de plus à dire.
fn a_nous(
    mut dits: Vec<String>,
    domaines: &[DomainAssignment],
    date: Option<&TemporalAnchor>,
    reserve: &Reserve,
    catalogue: &[Domain],
) -> String {
    let nom = |d: &DomainAssignment| {
        let n = catalogue.iter().find(|c| c.id == d.domain_id)?;
        let [nom, ne] = [&n.name, &lignee_de(n)].map(|t| chaine(t));
        Some(format!(
            "{{\"nom\":{nom},\"naissance\":{ne},\"poids\":{}}}",
            d.weight
        ))
    };
    let portes: Vec<String> = domaines.iter().filter_map(nom).collect();
    if !portes.is_empty() {
        dits.push(format!("\"domaines\":[{}]", portes.join(",")));
    }
    if let Some(d) = date {
        let mot = d.label.as_deref().map(chaine);
        let mot = mot.map_or(String::new(), |m| format!(",\"mot\":{m}"));
        dits.push(format!(
            "\"date\":{{\"de\":{},\"a\":{}{mot}}}",
            d.start, d.end
        ));
    }
    if !reserve.est_vide() {
        dits.push(la_reserve(reserve));
    }
    match dits.is_empty() {
        true => String::new(),
        false => format!(",\"glucose\":{{{}}}", dits.join(",")),
    }
}

/// **Sa réserve, entière** (579) : son contour, et ce qu'un autre programme y a écrit. Une valeur est des octets : en base64.
fn la_reserve(reserve: &Reserve) -> String {
    let dire = |c: &Inconnu| {
        let (nom, valeur) = (chaine(&c.nom), base64_ecrire(&c.valeur));
        format!(
            "{{\"nom\":{nom},\"tient\":{},\"valeur\":\"{valeur}\"}}",
            c.garde
        )
    };
    let champs: Vec<String> = reserve.champs().iter().map(dire).collect();
    format!("\"reserve\":[{}]", champs.join(","))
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
    catalogue: &[Domain],
) -> Option<String> {
    let plus = |dits| {
        let date = a.temporal_anchor();
        a_nous(dits, a.domains(), date, a.reserve(), catalogue)
    };
    if let Annotation::Membrane { .. } = a {
        let mut n = noeud(a, "group")?;
        let titre = titres.get(a.id()).map(String::as_str).unwrap_or("");
        if !titre.is_empty() {
            let _ = write!(n, ",\"label\":{}", chaine(titre));
        }
        if let Some(c) = a.couleur_propre() {
            let _ = write!(n, ",\"color\":{}", chaine(c));
        }
        return Some(n + &plus(Vec::new()) + "}");
    }
    let chemin = fichier_de(a, places)?;
    let mut n = noeud(a, "file")?;
    let _ = write!(n, ",\"file\":{}", chaine(&chemin.join("/")));
    if let Some(c) = a.couleur_propre() {
        let _ = write!(n, ",\"color\":{}", chaine(c));
    }
    let post_it = matches!(a, Annotation::Sticky { .. });
    let sorte = post_it.then(|| "\"sorte\":\"sticky\"".to_string());
    Some(n + &plus(sorte.into_iter().collect()) + "}")
}

/// Une arête, si la flèche relie deux nœuds de la carte.
fn l_arete(
    a: &Annotation,
    montres: &std::collections::HashSet<&str>,
    catalogue: &[Domain],
) -> Option<String> {
    let Annotation::Arrow {
        id,
        source_id: Some(de),
        target_id: Some(vers),
        text,
        color,
        arrow_bidirectional,
        predicate,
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
    let relation = predicate
        .as_ref()
        .map(|p| format!("\"relation\":\"{}\"", p.as_str()));
    let dits = relation.into_iter().collect();
    let plus = a_nous(
        dits,
        a.domains(),
        a.temporal_anchor(),
        a.reserve(),
        catalogue,
    );
    Some(e + &plus + "}")
}

/// **La carte d'un tableau** : ses groupes d'abord (dessous), puis ses textes, ses photos, ses flèches.
/// `places` : le `.md` de chaque texte copié ; `titres` : le titre de chaque membrane ; `catalogue` : les
/// domaines du document, dont le tableau redit l'allure de ceux qu'il porte. Ce que la carte ne sait
/// pas dire — une flèche vers un point libre, un texte vide — s'y compte (`absents`).
pub fn du_tableau(
    b: &Board,
    places: &HashMap<String, Vec<String>>,
    titres: &HashMap<&str, String>,
    catalogue: &[Domain],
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
        if let Some(n) = le_noeud(a, places, titres, catalogue) {
            montres.insert(a.id());
            noeuds.push(n);
        }
    }
    for img in &b.images {
        if let Some(chemin) = places.get(&img.id) {
            let n = boite(&img.id, "file", img.rect());
            let date = img.temporal_anchor.as_ref();
            let plus = a_nous(Vec::new(), &img.domains, date, &img.reserve, catalogue);
            let chemin = chaine(&chemin.join("/"));
            noeuds.push(format!("{n},\"file\":{chemin}{plus}}}"));
            montres.insert(img.id.as_str());
        }
    }
    let aretes: Vec<String> = b
        .annotations
        .iter()
        .filter_map(|a| l_arete(a, &montres, catalogue))
        .collect();
    let assignes = |id: &str| {
        let ici = |l: &[DomainAssignment]| l.iter().any(|d| d.domain_id == id);
        b.annotations.iter().any(|a| ici(a.domains())) || b.images.iter().any(|i| ici(&i.domains))
    };
    let allures: Vec<String> = catalogue
        .iter()
        .filter(|d| assignes(&d.id))
        .map(|d| {
            let [n, c, s] = [&d.name, &d.color, &d.icon].map(|t| chaine(t));
            let (ne, le) = (chaine(&lignee_de(d)), d.defini_a);
            format!("{{\"nom\":{n},\"naissance\":{ne},\"le\":{le},\"couleur\":{c},\"signe\":{s}}}")
        })
        .collect();
    let ecrits = noeuds.len() + aretes.len();
    let absents = b.annotations.len() + b.images.len() - ecrits;
    let plus = match (allures.is_empty(), absents) {
        (true, 0) => String::new(),
        _ => format!(
            ",\n\"glucose\":{{\"domaines\":[{}],\"absents\":{absents}}}",
            allures.join(",")
        ),
    };
    format!(
        "{{\"nodes\":[\n{}\n],\"edges\":[\n{}\n]{plus}}}\n",
        noeuds.join(",\n"),
        aretes.join(",\n")
    )
}
