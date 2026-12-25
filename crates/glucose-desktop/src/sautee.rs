//! **SAUTÉE-1 — une épreuve qui se saute le dit** (fiche 557).
//!
//! Une épreuve à qui il manque quelque chose — une carte graphique, un lecteur de vidéos, un serveur
//! X — rend la main, et `cargo test` la compte comme passée. Elle l'écrivait par `eprintln!`, que
//! `cargo test` avale quand l'épreuve réussit : cent et une épreuves pouvaient passer au vert sans
//! dessiner un pixel, et personne ne l'aurait lu.
//!
//! Chaque chose qui peut manquer a **une** porte, et chaque porte passe par ici. La ligne s'écrit droit
//! sur la sortie d'erreur, que `cargo` n'avale pas, et d'un seul coup : les épreuves tournent en
//! parallèle. Là où la chose est **promise** (notre suite, GitHub), l'épreuve tombe, et sa chute se
//! reconnaît : `outils/saboter.py` ne la prend pas pour une garde qui marche.

use std::io::Write as _;

/// Ce qui commence la ligne d'une épreuve sautée. Lu par `outils/suite.sh` et `outils/saboter.py`.
pub const SAUTEE: &str = "SAUTÉE";

/// Ce qui commence la chute d'une épreuve à qui manque une chose promise. Lu par les mêmes.
pub const PROMESSE: &str = "PROMESSE MANQUÉE";

/// **Dit que l'épreuve en cours se saute, faute de `quoi`** ; tombe si `promis`.
pub fn sautee(quoi: &str, promis: bool) {
    assert!(!promis, "{PROMESSE} : {quoi}");
    let fil = std::thread::current();
    let ligne = ligne(fil.name(), quoi);
    let _ = std::io::stderr().write_all(ligne.as_bytes());
}

/// La ligne, à elle seule sur la sienne : l'exécuteur a pu laisser « test x ... » sans retour.
fn ligne(epreuve: Option<&str>, quoi: &str) -> String {
    // Un fil à la fois, l'exécuteur joue sur le fil principal : l'épreuve n'y a pas de nom.
    let epreuve = epreuve
        .filter(|n| *n != "main")
        .unwrap_or("une épreuve sans nom");
    format!("\n{SAUTEE} {epreuve} : {quoi}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sautee_1_la_ligne_dit_l_epreuve_et_ce_qui_manque() {
        assert_eq!(
            ligne(Some("a::b"), "un lecteur"),
            "\nSAUTÉE a::b : un lecteur\n"
        );
        assert_eq!(
            ligne(Some("main"), "un lecteur"),
            "\nSAUTÉE une épreuve sans nom : un lecteur\n"
        );
    }

    #[test]
    #[should_panic(expected = "PROMESSE MANQUÉE : un lecteur")]
    fn sautee_1_une_chose_promise_ne_se_saute_pas() {
        sautee("un lecteur", true);
    }
}
