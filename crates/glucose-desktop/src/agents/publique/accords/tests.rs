//! **🐞 117 — le secret de la porte n'est jamais, à aucun moment, lisible d'un autre compte.**

use super::*;
use crate::persist::atomic::A_L_INSTANT;
use std::cell::Cell;
use std::os::unix::fs::PermissionsExt;

thread_local! {
    /// Les droits du fichier à l'instant où il a pris son nom.
    static VU: Cell<Option<u32>> = const { Cell::new(None) };
}

/// Enregistre `etat` à `chemin`, et rend les droits vus à l'instant où le fichier prend son nom.
fn droits_a_l_instant(chemin: &std::path::Path, etat: &Etat) -> u32 {
    VU.set(None);
    A_L_INSTANT.set(Some(|p| {
        let droits = std::fs::metadata(p).map(|m| m.permissions().mode());
        VU.set(Some(droits.unwrap_or(0o777)));
    }));
    let fait = enregistrer(chemin, etat);
    A_L_INSTANT.set(None);
    fait.expect("écrit");
    VU.get().expect("regardé à l'instant où il prend son nom")
}

#[test]
fn bug_117_le_secret_n_est_jamais_lisible_des_autres() {
    let d = std::env::temp_dir().join(format!("glucose-secret-117-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("un dossier d'épreuve");
    let chemin = d.join(FICHIER);
    let etat = Etat::neuf().expect("un état neuf");
    // Neuf, puis par-dessus lui-même : à chaque fois, privé dès l'instant où il a son nom.
    for fois in ["neuf", "par-dessus"] {
        let vu = droits_a_l_instant(&chemin, &etat);
        assert_eq!(vu & 0o077, 0, "{fois} : lisible d'un autre compte ({vu:o})");
    }
    let _ = std::fs::remove_dir_all(&d);
}
