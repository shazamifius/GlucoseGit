//! **Le paquet du système, vérifié par l'administrateur qui le pose** (🐞 158, fiche 391).
//!
//! Glucose téléchargeait le `.deb` ou le `.rpm`, en vérifiait la signature, l'écrivait dans son
//! dossier — que ce compte peut récrire —, puis demandait `pkexec dpkg -i <ce fichier>`. Entre la
//! vérification et la lecture par `dpkg`, n'importe quel programme de ce compte pouvait remplacer
//! le fichier : l'utilisateur donnait son mot de passe pour une mise à jour de Glucose, et
//! l'administrateur installait autre chose. Revérifier juste avant `pkexec` aurait rétréci la
//! fenêtre, sans la fermer : le fichier peut changer entre la vérification et `dpkg`.
//!
//! **La vérification passe donc du côté de l'administrateur.** `pkexec` lance le Glucose
//! installé — un fichier de l'administrateur — en poseur (`glucose --poser-le-paquet <fichier>
//! <signature>`) : il lit le fichier **une fois**, vérifie ces octets-là par la clé écrite dans
//! son propre programme, les recopie dans un dossier neuf que lui seul peut ouvrir, et donne
//! cette copie à `dpkg` ou `rpm` — l'outil que son installation à lui désigne, jamais un
//! argument. Ce que l'administrateur pose est exactement ce qu'il a vérifié.

use super::version::Version;
use std::path::{Path, PathBuf};

/// L'argument qui fait de Glucose le poseur de son propre paquet.
pub const ARGUMENT: &str = "--poser-le-paquet";

/// **Pose ce paquet en administrateur** : `pkexec` relance ce Glucose installé en poseur (ou,
/// déjà administrateur, il se lance lui-même ainsi).
pub fn poser(programme: &Path, paquet: &Path, signature: &str) -> Result<(), String> {
    crate::plateforme::administrateur::lancer(
        &programme.to_string_lossy(),
        &[ARGUMENT.as_ref(), paquet.as_os_str(), signature.as_ref()],
    )
}

/// **Si Glucose est lancé en poseur** (`glucose --poser-le-paquet <fichier> <signature>`), pose
/// et quitte ; sinon ne fait rien. La première instruction de `main` : le poseur ne lit que ses
/// arguments, et n'atteint que ce que [`en_poseur`] appelle.
pub fn si_poseur() {
    if std::env::args_os().nth(1).is_some_and(|a| a == ARGUMENT) {
        let arguments: Vec<String> = std::env::args().skip(2).collect();
        std::process::exit(en_poseur(&arguments));
    }
}

/// **Glucose lancé par `pkexec`** : `arguments` après [`ARGUMENT`], le fichier et sa signature.
/// Rend le code de sortie.
pub fn en_poseur(arguments: &[String]) -> i32 {
    match poser_en_administrateur(arguments) {
        Ok(()) => 0,
        Err(e) => {
            crate::dire!("pas de paquet posé : {e}");
            1
        }
    }
}

fn poser_en_administrateur(arguments: &[String]) -> Result<(), String> {
    // SAFETY: `geteuid` ne lit que l'identité du processus ; elle ne peut pas échouer.
    if unsafe { libc::geteuid() } != 0 {
        return Err("seul l'administrateur pose un paquet".into());
    }
    let [fichier, signature] = arguments else {
        return Err(format!("{ARGUMENT} <fichier> <signature>"));
    };
    let installation = super::installation::Installation::de_ce_programme();
    let (outil, option) = match installation {
        Some(super::installation::Installation::Deb(_)) => ("dpkg", "-i"),
        Some(super::installation::Installation::Rpm(_)) => ("rpm", "-U"),
        _ => return Err("ce Glucose n'est pas un paquet du système".into()),
    };
    let octets = lire(Path::new(fichier))?;
    let extension = if outil == "dpkg" { ".deb" } else { ".rpm" };
    poser_ces_octets(
        &octets,
        signature,
        (super::cycle::CLE, &Version::courante()),
        &std::env::temp_dir(),
        extension,
        |copie| {
            crate::plateforme::administrateur::lancer(outil, &[option.as_ref(), copie.as_os_str()])
        },
    )
}

/// Le fichier, lu une fois, dans la limite d'un téléchargement.
fn lire(fichier: &Path) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let f = std::fs::File::open(fichier).map_err(|e| format!("{} : {e}", fichier.display()))?;
    let mut octets = Vec::new();
    let max = super::cycle::OCTETS_MAX as u64;
    f.take(max + 1)
        .read_to_end(&mut octets)
        .map_err(|e| format!("{} : {e}", fichier.display()))?;
    if octets.len() as u64 > max {
        return Err("le paquet est plus gros qu'un téléchargement permis".into());
    }
    Ok(octets)
}

/// **Vérifie `octets`, les recopie là où seul ce compte écrit, et pose la copie** : `poser` ne
/// reçoit jamais que des octets vérifiés, dans un fichier que personne d'autre ne peut changer. L'administrateur ne pose
/// que plus récent que lui : il ne croit pas celui qui l'appelle (🐞 477).
pub fn poser_ces_octets(
    octets: &[u8],
    signature: &str,
    (cle, courante): (&str, &Version),
    temporaire: &Path,
    extension: &str,
    poser: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let signee = super::verifier(octets, signature, cle).map_err(|r| r.to_string())?;
    if signee.as_ref().is_none_or(|v| v <= courante) {
        return Err(super::Refus::AutreVersion(signee).to_string());
    }
    let dossier = dossier_a_soi(temporaire)?;
    let copie = dossier.join(format!("glucose{extension}"));
    let pose = ecrire_neuf(&copie, octets).and_then(|()| poser(&copie));
    let _ = std::fs::remove_dir_all(&dossier);
    pose
}

/// Un dossier neuf, que seul ce compte ouvre. Un nom déjà pris — par un lien qu'un autre y
/// aurait posé — fait échouer, jamais suivre.
fn dossier_a_soi(temporaire: &Path) -> Result<PathBuf, String> {
    use std::os::unix::fs::DirBuilderExt;
    let instant = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dossier = temporaire.join(format!("glucose-paquet-{}-{instant}", std::process::id()));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&dossier)
        .map_err(|e| format!("{} : {e}", dossier.display()))?;
    Ok(dossier)
}

/// Écrit un fichier qui n'existait pas, que seul ce compte lit.
#[expect(
    clippy::disallowed_methods,
    reason = "ce programme tourne en administrateur, sous Linux : il n'atteint que sa liste"
)]
fn ecrire_neuf(chemin: &Path, octets: &[u8]) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(chemin)
        .and_then(|mut f| f.write_all(octets).and_then(|()| f.sync_all()))
        .map_err(|e| format!("{} : {e}", chemin.display()))
}

#[cfg(test)]
mod tests;
