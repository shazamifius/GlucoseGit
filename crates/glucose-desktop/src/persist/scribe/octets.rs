//! **Les octets d'une image à sceller**, et d'où ils viennent (sorti de [`super`], fiche 326).

use std::path::PathBuf;
use std::sync::Arc;

/// D'où viennent les octets d'une image à sceller.
pub enum Octets {
    Chemin(PathBuf),
    Memoire(Arc<Vec<u8>>),
    /// Des octets qu'on attend **ici**, à leur place dans la file : ce qui suit — le geste qui
    /// pose l'image — ne s'écrit qu'après eux (COLLER-3).
    Promis(Arc<super::super::objets::Promesse>),
    /// Une tranche d'un autre document, vérifiée par son empreinte (BOARDS-2).
    Tranche {
        fichier: PathBuf,
        empreinte: [u8; 32],
        offset: u64,
        longueur: u64,
    },
}

/// Les octets d'une image à sceller, d'où qu'ils viennent. Une promesse s'attend **ici** : le
/// scribe ne passe à la suite de sa file — le geste qui pose l'image — qu'une fois ses octets
/// tenus (COLLER-3).
pub(super) fn lire_les_octets(cle: &str, octets: &Octets) -> Result<Arc<Vec<u8>>, String> {
    Ok(match octets {
        Octets::Memoire(o) => Arc::clone(o),
        Octets::Promis(p) => p
            .attendre()
            .ok_or_else(|| format!("image non incorporée, {cle} : son encodage n'a pas abouti"))?,
        Octets::Chemin(p) => {
            let dire = |e: String| format!("image non incorporée, {} : {e}", p.display());
            let octets = std::fs::read(p).map_err(|e| dire(e.to_string()))?;
            // Ce qui entre au document se montre : une image ou une vidéo, comme au dépôt.
            if !crate::dimensions::se_montre(&octets) {
                return Err(dire("ce n'est ni une image ni une vidéo".to_string()));
            }
            Arc::new(octets)
        }
        Octets::Tranche {
            fichier,
            empreinte,
            offset,
            longueur,
        } => Arc::new(
            super::super::objets::lire_une_tranche(fichier, empreinte, *offset, *longueur)
                .ok_or_else(|| {
                    format!(
                        "image non incorporée : sa tranche de {} est illisible ou abîmée",
                        fichier.display()
                    )
                })?,
        ),
    })
}

/// Ce qu'ils pèsent, sans les lire ; zéro quand rien ne le dit encore.
pub(super) fn poids(octets: &Octets) -> u64 {
    match octets {
        Octets::Memoire(o) => o.len() as u64,
        Octets::Promis(p) => p.deja().map_or(0, |o| o.len() as u64),
        Octets::Chemin(p) => std::fs::metadata(p).map_or(0, |m| m.len()),
        Octets::Tranche { longueur, .. } => *longueur,
    }
}
