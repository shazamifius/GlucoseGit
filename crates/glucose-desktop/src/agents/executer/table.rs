//! **Le tableau en une table** (`glucose_lire`, niveau « table », fiche 665) : une ligne par nœud, les noms de colonnes une seule
//! fois. Le sommaire les redit à chaque nœud, et c'est de là que vient son poids.
//!
//! Ce qu'elle a de plus : le jour où chacun est né, et qui il cite. Ce qu'elle n'a pas : les places et les tailles des boîtes, et
//! les flèches elles-mêmes, dites par la colonne `vers` de celui d'où elles partent, avec leur relation. Le dernier écrit vient d'abord. Elle dit où aller ; les mots se lisent ensuite.

use super::decrit::D_INTERNET;
use super::etabli::Etabli;
use crate::agents::json::Json;
use crate::agents::lecture::{choisir, premiere_phrase, Demande};
use crate::plateforme::heure::heure_locale;
use glucose_core::store::agents::{Decrit, Sorte};
use std::collections::{HashMap, HashSet};

const COLONNES: [&str; 10] = [
    "id", "sorte", "membrane", "ne", "le", "par", "taille", "vers", "cite", "debut",
];

impl Etabli<'_> {
    /// Les champs de la réponse : ses colonnes, ses lignes, et celles qu'une IA d'internet a écrites.
    pub(super) fn table_en_json(
        &self,
        board: &str,
        decrits: &[Decrit],
        demande: &Demande<'_>,
    ) -> Vec<(&'static str, Json)> {
        let ecrits = self.store.journal.provenances.get(board);
        let lecteur = self.lecteur();
        let noms: HashSet<&str> = decrits.iter().map(|d| d.id.as_str()).collect();
        let vers = les_fleches(decrits);
        let mut lignes = Vec::new();
        let mut d_internet = Vec::new();
        let mut choisis = choisir(decrits, demande);
        choisis.retain(|(d, _)| !relie(d));
        let le = |d: &Decrit| ecrits.and_then(|e| e.get(&d.id)).map_or(0, |p| p.le);
        choisis.sort_by_key(|(d, _)| std::cmp::Reverse(le(d)));
        for (d, _) in choisis {
            let p = ecrits.and_then(|e| e.get(&d.id));
            if p.is_some_and(|p| p.ecrit_d_internet(lecteur.as_ref())) {
                d_internet.push(Json::from(d.id.as_str()));
            }
            // Zéro, c'est « ne pas le dire » à qui n'a qu'une membrane (fiche 559).
            let date = |t: Option<i64>| {
                let heure = t.filter(|t| *t != 0).and_then(heure_locale);
                Json::texte(heure.map_or_else(String::new, |h| h.to_string()))
            };
            let texte = d.texte.as_deref().unwrap_or_default();
            let ses_fleches = vers
                .get(d.id.as_str())
                .map_or(String::new(), |v| v.join(", "));
            lignes.push(Json::Liste(vec![
                Json::from(d.id.as_str()),
                Json::from(d.sorte.nom()),
                Json::from(d.membrane.as_deref().unwrap_or_default()),
                date(p.and_then(|p| p.ne)),
                date(p.map(|p| p.le)),
                Json::texte(p.map_or_else(String::new, |p| p.par.join(", "))),
                Json::Nombre(texte.chars().count() as f64),
                Json::texte(ses_fleches),
                Json::texte(cites(texte, &d.id, &noms).join(", ")),
                Json::from(premiere_phrase(texte).unwrap_or_default()),
            ]));
        }
        let mut champs = vec![
            ("colonnes", Json::Liste(COLONNES.map(Json::from).into())),
            ("lignes", Json::Liste(lignes)),
        ];
        if !d_internet.is_empty() {
            champs.push(("d_internet", Json::Liste(d_internet)));
            champs.push(("internet", Json::from(D_INTERNET)));
        }
        champs
    }
}

/// Une flèche qui relie deux nœuds : elle se dit au premier. Une autre garde sa ligne.
fn relie(d: &Decrit) -> bool {
    d.sorte == Sorte::Fleche && d.source.is_some() && d.cible.is_some()
}

/// Où mènent les flèches de chaque nœud, et ce que chacune dit : « text-7 (contredit) ».
fn les_fleches(decrits: &[Decrit]) -> HashMap<&str, Vec<String>> {
    let mut vers: HashMap<&str, Vec<String>> = HashMap::new();
    for f in decrits {
        let (Sorte::Fleche, Some(de), Some(a)) = (f.sorte, f.source.as_deref(), f.cible.as_deref())
        else {
            continue;
        };
        let mots = || premiere_phrase(f.texte.as_deref()?);
        let dit = f.relation.map(|r| r.as_str()).or_else(mots);
        let dit = dit.map_or_else(|| a.to_string(), |d| format!("{a} ({d})"));
        vers.entry(de).or_default().push(dit);
    }
    vers
}

/// **Les nœuds de ce tableau que ce texte nomme**, chacun une fois. Un nœud dont le nom n'est qu'un mot (« eau ») ne compte pas :
/// tout texte qui parle d'eau le citerait.
pub(super) fn cites<'t>(texte: &'t str, soi: &str, noms: &HashSet<&str>) -> Vec<&'t str> {
    let dans_un_nom = |c: char| c.is_alphanumeric() || "-_:".contains(c);
    let mut vus = HashSet::new();
    texte
        .split(|c| !dans_un_nom(c))
        .map(|m| m.trim_matches([':', '-']))
        .filter(|m| m.contains(|c: char| c == '-' || c.is_ascii_digit()))
        .filter(|m| *m != soi && noms.contains(m) && vus.insert(*m))
        .collect()
}
