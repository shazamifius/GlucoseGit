//! **La corbeille des bureaux libres**, d'après la règle de freedesktop.org (*Trash specification* 1.0) : le fichier dans `files/`, et
//! une fiche du même nom dans `info/`, qui dit d'où il vient. C'est elle que lisent les gestionnaires de fichiers pour le rendre.
//!
//! **Un fichier ne change pas de disque pour être jeté** : sur un autre disque que le dossier personnel, sa corbeille est à la racine
//! de celui-là. Le recopier dans l'autre prendrait des minutes, et de la place qui manque peut-être.

use super::Jete;
use crate::persist::atomic::renommer_sans_ecraser;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

const PAS_DE_CORBEILLE: &str = "ce disque n'a pas de corbeille";

pub(super) fn jeter(fichier: &Path) -> Result<Jete, String> {
    let maison = la_sienne().ok_or(PAS_DE_CORBEILLE)?;
    jeter_vers(fichier, &maison, utilisateur())
}

/// Les épreuves ont la leur : jamais celle de la personne.
#[cfg(test)]
fn la_sienne() -> Option<PathBuf> {
    Some(crate::epreuve::le_sien().join("corbeille"))
}

/// `$XDG_DATA_HOME/Trash`, ou `~/.local/share/Trash`.
#[cfg(not(test))]
fn la_sienne() -> Option<PathBuf> {
    let absolu = |nom| {
        let dit = std::env::var_os(nom).map(PathBuf::from);
        dit.filter(|p| p.is_absolute())
    };
    let donnees = absolu("XDG_DATA_HOME").or_else(|| Some(absolu("HOME")?.join(".local/share")));
    Some(donnees?.join("Trash"))
}

fn utilisateur() -> u32 {
    // SAFETY: `getuid` ne lit rien de nous, et ne peut pas échouer.
    unsafe { libc::getuid() }
}

/// Jette vers la corbeille du compte (`maison`), ou celle du disque où est le fichier.
pub(super) fn jeter_vers(fichier: &Path, maison: &Path, qui: u32) -> Result<Jete, String> {
    let sur = std::fs::symlink_metadata(fichier).map_err(|e| e.to_string())?;
    prive(maison).map_err(|e| e.to_string())?;
    let chez_soi = std::fs::metadata(maison).is_ok_and(|m| m.dev() == sur.dev());
    if chez_soi {
        return poser(fichier, maison, fichier);
    }
    let racine = racine_du_disque(fichier, sur.dev()).ok_or(PAS_DE_CORBEILLE)?;
    let corbeille = celle_du_disque(&racine, qui).ok_or(PAS_DE_CORBEILLE)?;
    // Hors du dossier personnel, la fiche dit le chemin depuis la racine du disque : une clé change de place.
    let dit = fichier.strip_prefix(&racine).unwrap_or(fichier);
    poser(fichier, &corbeille, dit)
}

/// Le plus haut dossier qui est encore sur ce disque.
fn racine_du_disque(fichier: &Path, disque: u64) -> Option<PathBuf> {
    let dessus = fichier.ancestors().skip(1);
    let encore = dessus.take_while(|d| std::fs::metadata(d).is_ok_and(|m| m.dev() == disque));
    encore.last().map(Path::to_path_buf)
}

/// **La corbeille de ce disque** : `.Trash/<uid>` si l'administrateur en a préparé une comme la règle le demande (un vrai dossier,
/// au bit collant), sinon `.Trash-<uid>`.
pub(super) fn celle_du_disque(racine: &Path, qui: u32) -> Option<PathBuf> {
    let commune = racine.join(".Trash");
    let sure = std::fs::symlink_metadata(&commune)
        .is_ok_and(|m| m.is_dir() && m.permissions().mode() & 0o1000 != 0);
    let commune = commune.join(qui.to_string());
    let sienne = racine.join(format!(".Trash-{qui}"));
    let possibles = [sure.then_some(commune), Some(sienne)];
    (possibles.into_iter().flatten()).find(|c| {
        // Un lien mènerait ailleurs, chez un autre peut-être.
        prive(c).is_ok() && std::fs::symlink_metadata(c).is_ok_and(|m| m.is_dir() && m.uid() == qui)
    })
}

/// Un dossier que lui seul lit.
fn prive(dossier: &Path) -> std::io::Result<()> {
    let mut naissance = std::fs::DirBuilder::new();
    naissance.recursive(true).mode(0o700).create(dossier)
}

/// **La fiche d'abord, le fichier ensuite** : c'est la fiche, née d'un geste qui refuse un nom pris, qui réserve ce nom.
fn poser(fichier: &Path, corbeille: &Path, dit: &Path) -> Result<Jete, String> {
    let (fichiers, fiches) = (corbeille.join("files"), corbeille.join("info"));
    prive(&fichiers).map_err(|e| e.to_string())?;
    prive(&fiches).map_err(|e| e.to_string())?;
    let texte = format!(
        "[Trash Info]\nPath={}\nDeletionDate={}\n",
        en_adresse(dit),
        maintenant()
    );
    let nom = Path::new(fichier.file_name().ok_or("ce n'est pas un fichier")?);
    for ou in super::noms(&fichiers.join(nom)) {
        let mut suite = ou.file_name().unwrap_or_default().to_os_string();
        suite.push(".trashinfo");
        let fiche = fiches.join(suite);
        let mut ecrite = match std::fs::File::create_new(&fiche) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        };
        let fait = (ecrite.write_all(texte.as_bytes()))
            .and_then(|()| crate::persist::pousser::tout(&ecrite))
            .and_then(|()| renommer_sans_ecraser(fichier, &ou));
        match fait {
            Ok(()) => {
                return Ok(Jete {
                    dou: fichier.to_path_buf(),
                    ou,
                    fiche: Some(fiche),
                })
            }
            Err(e) => {
                let _ = std::fs::remove_file(&fiche);
                // Un fichier sans fiche porte déjà ce nom : le suivant.
                if e.kind() != std::io::ErrorKind::AlreadyExists {
                    return Err(e.to_string());
                }
            }
        }
    }
    Err("aucun nom libre dans la corbeille".into())
}

/// Le chemin, comme dans une adresse (RFC 2396) : chaque dossier à part, ses barres gardées.
fn en_adresse(chemin: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut dit = String::new();
    for &o in chemin.as_os_str().as_bytes() {
        if o.is_ascii_alphanumeric() || matches!(o, b'-' | b'.' | b'_' | b'~' | b'/') {
            dit.push(char::from(o));
        } else {
            dit.push_str(&format!("%{o:02X}"));
        }
    }
    dit
}

/// L'heure d'ici, comme la fiche l'écrit.
fn maintenant() -> String {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0));
    crate::plateforme::heure::heure_locale(ms).map_or_else(String::new, |h| {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            h.annee,
            h.mois,
            h.jour,
            h.heure,
            h.minute,
            ms / 1000 % 60
        )
    })
}
