//! **🐞 112 — un outil du pilote n'ouvre jamais un Glucose sur son dossier** (fiche 339).
//!
//! Le 11/12, une `porte` du pilote appelée trop tôt a lancé un Glucose avec SON `HOME` : il a
//! laissé un brouillon dans `~/.local/state/glucose`, que la relance suivante du Glucose installé a
//! rouvert à la place de son document. Ce que la porte lance hérite de son environnement : un faux
//! Glucose (un script qui note le sien) prend la place du programme, et l'épreuve exige qu'aucun
//! chemin de « son » dossier — un HOME d'essai — n'y paraisse ; qu'une maison inconnue, ou qui
//! serait la sienne, ne lance rien.

// Le pilote ne vit que sous Linux (sway, Wayland) : ailleurs, rien à garder.
#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;

fn racine() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Un dossier d'essai neuf sous `/tmp/gp.` (la porte n'accepte une prise que là).
fn dossier(nom: &str) -> PathBuf {
    let d = PathBuf::from(format!("/tmp/gp.epreuve-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("le dossier d'essai se crée");
    d
}

/// La porte coupe le réseau de ce qu'elle lance. Les machines de GitHub l'interdisent à un programme : là, le pilote d'essai
/// se dit relié. Ces épreuves gardent son dossier, pas le réseau.
fn le_reseau_se_coupe() -> bool {
    let essai = Command::new("unshare")
        .args(["--map-current-user", "--net", "--", "true"])
        .output();
    essai.is_ok_and(|e| e.status.success())
}

/// Appelle `piloter.sh porte lire` avec « son » HOME d'essai, la maison du pilote que `maison`
/// dit (`None` : aucune retenue). Rend `(son HOME, la maison, l'environnement du faux Glucose s'il
/// a été lancé)`.
fn porte(
    cas: &str,
    maison: impl Fn(&Path, &Path) -> Option<PathBuf>,
) -> (String, String, Option<String>) {
    let t = dossier(cas);
    let prise = dossier(&format!("{cas}-prise"));
    let (lui, la_maison, etat) = (t.join("lui"), t.join("maison"), t.join("etat"));
    for d in [&lui, &la_maison, &etat] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(etat.join("compo"), prise.to_string_lossy().as_bytes()).unwrap();
    if let Some(m) = maison(&lui, &la_maison) {
        std::fs::write(etat.join("maison"), m.to_string_lossy().as_bytes()).unwrap();
    }
    std::fs::write(etat.join("prise"), "wayland-9").unwrap();
    if !le_reseau_se_coupe() {
        std::fs::write(etat.join("reseau"), "oui").unwrap();
    }
    // Le Glucose du pilote écoute : la porte ne lance rien tant que cette prise n'est pas là.
    let _ecoute = std::os::unix::net::UnixListener::bind(prise.join("glucose-agents.sock"))
        .expect("la prise du Glucose du pilote");
    let note = t.join("env.txt");
    let faux = t.join("faux-glucose.sh");
    std::fs::write(
        &faux,
        format!("#!/usr/bin/env bash\nenv > '{}'\n", note.display()),
    )
    .unwrap();
    Command::new("chmod").arg("+x").arg(&faux).status().unwrap();
    Command::new("bash")
        .arg(racine().join("outils/pilote/piloter.sh"))
        .args(["porte", "lire"])
        .env("HOME", &lui)
        .env("PILOTE_ETAT", &etat)
        .env("GLUCOSE_EXE", &faux)
        .env("PORTE_DELAI", "20")
        .output()
        .expect("piloter.sh se lance");
    let vu = std::fs::read_to_string(&note).ok();
    let _ = std::fs::remove_dir_all(&t);
    let _ = std::fs::remove_dir_all(&prise);
    let texte = |p: &Path| p.to_string_lossy().to_string();
    (texte(&lui), texte(&la_maison), vu)
}

#[test]
fn bug_112_la_porte_du_pilote_ne_lance_rien_chez_lui() {
    let (lui, maison, vu) = porte("porte", |_, m| Some(m.to_path_buf()));
    let vu = vu.expect("le faux Glucose est lancé");
    let fuites: Vec<&str> = vu.lines().filter(|l| l.contains(&lui)).collect();
    assert!(
        fuites.is_empty(),
        "son dossier paraît chez le pilote : {fuites:#?}"
    );
    let home = vu.lines().find_map(|l| l.strip_prefix("HOME="));
    assert_eq!(home, Some(maison.as_str()), "HOME du pilote");
}

/// Sans maison retenue, ou quand la maison retenue est la sienne, la porte refuse : rien ne se
/// lance.
#[test]
fn bug_112_une_maison_inconnue_ou_la_sienne_ne_lance_rien() {
    let (_, _, vu) = porte("sans-maison", |_, _| None);
    assert!(vu.is_none(), "lancé sans maison : {vu:?}");
    let (_, _, vu) = porte("la-sienne", |lui, _| Some(lui.to_path_buf()));
    assert!(vu.is_none(), "lancé dans sa maison à lui : {vu:?}");
    let (_, _, vu) = porte("son-dossier", |lui, _| Some(lui.join(".local/state")));
    assert!(vu.is_none(), "lancé dans son dossier : {vu:?}");
}
