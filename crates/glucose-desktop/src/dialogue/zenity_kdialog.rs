//! **Le sélecteur de `zenity`, puis celui de `kdialog`**, là où le portail ne répond pas
//! (decisions/23 ; l'option A du chef, le 17/12 à 3 h 38, fiche 396).
//!
//! Le portail du bureau se rabat lui-même sur celui de GTK quand le sien n'a pas de sélecteur
//! (`xdg-desktop-portal` 1.20 : « as a last-resort fallback », fiche 395 § 3). Reste qui n'a
//! aucun portail de sélecteur : sway sans `xdg-desktop-portal-gtk` (Debian ne fait que le
//! suggérer), Xfce sous Debian, i3. Avant l'étape 3, `rfd` y ouvrait `zenity` s'il était là ;
//! on le refait, sans caisse, et `kdialog` après lui. La question tapée
//! ([`super::au_clavier`]) reste le dernier recours.
//!
//! **Le code 1 veut dire « annulé »** chez les deux. `zenity` rend aussi 1 quand il ne peut pas
//! ouvrir d'écran (vu sur la 4.2.2) : on ne le distingue pas, parce que Glucose a sa fenêtre —
//! l'écran existe, et `zenity` hérite de `WAYLAND_DISPLAY` et de `DISPLAY`.
//!
//! **Écraser** : `zenity` 3 le demande avec `--confirm-overwrite` (la 4 l'ignore et le demande
//! toujours, comme GTK 4) ; `kdialog` le demande de lui-même (un `QFileDialog` qui enregistre).
//! Le nom final qui diffère du choisi, lui, se demande dans Glucose (🐞 163).

use super::{Fichier, Mode};
use crate::plateforme::dbus::selecteur::motif_sans_casse;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Les sélecteurs qu'on sait lancer, dans l'ordre où on les essaie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Programme {
    Zenity,
    Kdialog,
}

const PROGRAMMES: [Programme; 2] = [Programme::Zenity, Programme::Kdialog];

impl Programme {
    fn nom(self) -> &'static str {
        match self {
            Self::Zenity => "zenity",
            Self::Kdialog => "kdialog",
        }
    }

    /// Ce qu'on lui demande : ce mode, ces filtres, et la maison d'où partir (avec le nom
    /// proposé, pour enregistrer).
    fn arguments(self, fichier: &Fichier, mode: Mode, maison: &Path) -> Vec<String> {
        let depart = match (mode, fichier.nom.as_deref()) {
            (Mode::Enregistrer, Some(nom)) => maison.join(nom),
            _ => maison.to_path_buf(),
        };
        let depart = depart.display().to_string();
        let filtres = if mode == Mode::Dossier {
            Vec::new()
        } else {
            motifs(fichier)
        };
        match self {
            Self::Zenity => zenity(mode, depart, &filtres),
            Self::Kdialog => kdialog(mode, depart, &filtres),
        }
    }
}

/// Chaque filtre, son nom et ses motifs sans casse (`*.[jJ][pP][gG]`), sans doublon : le filtre
/// tient déjà `jpg` et `JPG`.
fn motifs(fichier: &Fichier) -> Vec<(String, Vec<String>)> {
    fichier
        .filtres
        .iter()
        .map(|(nom, extensions)| {
            let mut motifs: Vec<String> = Vec::new();
            for m in extensions.iter().map(|e| motif_sans_casse(e)) {
                if !motifs.contains(&m) {
                    motifs.push(m);
                }
            }
            (nom.clone(), motifs)
        })
        .collect()
}

fn zenity(mode: Mode, depart: String, filtres: &[(String, Vec<String>)]) -> Vec<String> {
    let mut a = vec!["--file-selection".to_string()];
    match mode {
        Mode::Un => {}
        // Un nom de fichier peut contenir `|`, le séparateur par défaut ; un saut de ligne,
        // presque jamais.
        Mode::Plusieurs => a.extend(["--multiple".into(), "--separator=\n".into()]),
        Mode::Enregistrer => a.extend(["--save".into(), "--confirm-overwrite".into()]),
        Mode::Dossier => a.push("--directory".into()),
    }
    // Sans nom, la barre finale le fait partir *dans* la maison.
    let depart = if mode == Mode::Enregistrer {
        depart
    } else {
        depart + "/"
    };
    a.push(format!("--filename={depart}"));
    for (nom, motifs) in filtres {
        a.push(format!("--file-filter={nom} | {}", motifs.join(" ")));
    }
    a
}

fn kdialog(mode: Mode, depart: String, filtres: &[(String, Vec<String>)]) -> Vec<String> {
    let verbe = match mode {
        Mode::Un | Mode::Plusieurs => "--getopenfilename",
        Mode::Enregistrer => "--getsavefilename",
        Mode::Dossier => "--getexistingdirectory",
    };
    let mut a = vec![verbe.to_string(), depart];
    if !filtres.is_empty() {
        // La forme de KDE : `motifs|nom`, un filtre par ligne.
        let lignes: Vec<String> = filtres
            .iter()
            .map(|(nom, motifs)| format!("{}|{nom}", motifs.join(" ")))
            .collect();
        a.push(lignes.join("\n"));
    }
    if mode == Mode::Plusieurs {
        a.extend(["--multiple".into(), "--separate-output".into()]);
    }
    a
}

/// **Ouvre `zenity`, sinon `kdialog`**, et rend ce que la personne a choisi — rien si elle a
/// renoncé ; ou, si aucun des deux n'a pu s'ouvrir, pourquoi.
#[cfg_attr(test, allow(dead_code))]
pub(super) fn choisir(fichier: &Fichier, mode: Mode) -> Result<Option<Vec<PathBuf>>, String> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let maison = std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from);
    choisir_dans(&path, &maison, fichier, mode)
}

/// [`choisir`], les programmes cherchés dans `path` : une épreuve y met les siens.
fn choisir_dans(
    path: &OsStr,
    maison: &Path,
    fichier: &Fichier,
    mode: Mode,
) -> Result<Option<Vec<PathBuf>>, String> {
    let mut essais = Vec::new();
    for p in PROGRAMMES {
        let Some(exe) = std::env::split_paths(path)
            .map(|d| d.join(p.nom()))
            .find(|f| f.is_file())
        else {
            essais.push(format!("{} absent", p.nom()));
            continue;
        };
        let sortie = Command::new(&exe)
            .args(p.arguments(fichier, mode, maison))
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        match sortie.map(|s| (s.status.code(), s.stdout)) {
            Ok((Some(0), choisi)) => return Ok(chemins(&choisi)),
            Ok((Some(1), _)) => return Ok(None),
            Ok((code, _)) => essais.push(format!("{} a rendu {code:?}", p.nom())),
            Err(e) => essais.push(format!("{} : {e}", p.nom())),
        }
    }
    Err(essais.join(", "))
}

/// Un chemin par ligne, octet pour octet (un nom n'est pas forcément de l'UTF-8) ; aucun, c'est
/// rien de choisi.
fn chemins(sortie: &[u8]) -> Option<Vec<PathBuf>> {
    let choisis: Vec<PathBuf> = sortie
        .split(|&o| o == b'\n')
        .filter(|l| !l.is_empty())
        .map(|l| PathBuf::from(OsStr::from_bytes(l)))
        .collect();
    (!choisis.is_empty()).then_some(choisis)
}

#[cfg(test)]
#[path = "zenity_kdialog/tests.rs"]
mod tests;
