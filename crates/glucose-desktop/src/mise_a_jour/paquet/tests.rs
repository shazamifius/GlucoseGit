//! 🐞 158 : ce que l'administrateur pose est ce qu'il a vérifié — par les signatures d'essai.

use super::poser_ces_octets;
use crate::epreuve::Dossier;
use crate::mise_a_jour::tests::{CLE_D_ESSAI, MESSAGE, SIG_PREHACHEE};
use crate::mise_a_jour::version::Version;
use std::os::unix::fs::PermissionsExt;

/// La version d'avant celle que les signatures d'essai nomment, 2.0.1.
fn avant() -> Version {
    Version::lire("2.0.0").expect("une version")
}

/// **🐞 477 : l'administrateur ne pose que plus récent que lui**, quoi que lui demande celui qui l'appelle.
#[test]
fn bug_477_l_administrateur_ne_pose_jamais_plus_ancien_que_lui() {
    let d = Dossier::nouveau("paquet-ancien");
    for (courante, pose) in [("2.0.0", true), ("2.0.1", false), ("2.0.2-beta.1", false)] {
        let courante = Version::lire(courante).expect("une version");
        let mut appele = false;
        let cle = (CLE_D_ESSAI, &courante);
        let r = poser_ces_octets(MESSAGE, SIG_PREHACHEE, cle, &d, ".deb", |_| {
            appele = true;
            Ok(())
        });
        assert_eq!((r.is_ok(), appele), (pose, pose), "depuis {courante}");
    }
}

/// **Rien n'est posé sans la signature**, et rien ne reste derrière.
#[test]
fn test_bug_158_un_paquet_non_signe_n_est_jamais_pose() {
    let d = Dossier::nouveau("paquet-non-signe");
    let mut appele = false;
    let r = poser_ces_octets(
        b"autre chose",
        SIG_PREHACHEE,
        (CLE_D_ESSAI, &avant()),
        &d,
        ".deb",
        |_| {
            appele = true;
            Ok(())
        },
    );
    assert!(r.is_err());
    assert!(!appele, "un paquet non signé est arrivé jusqu'à dpkg");
    assert_eq!(std::fs::read_dir(&*d).expect("le dossier").count(), 0);
}

/// **L'outil reçoit une copie des octets vérifiés**, dans un dossier neuf que seul ce compte
/// ouvre — jamais le fichier que d'autres programmes de l'utilisateur peuvent récrire —, et la
/// copie disparaît ensuite.
#[test]
fn test_bug_158_l_outil_recoit_la_copie_verifiee_a_l_abri() {
    let d = Dossier::nouveau("paquet-signe");
    let mut vu = None;
    poser_ces_octets(
        MESSAGE,
        SIG_PREHACHEE,
        (CLE_D_ESSAI, &avant()),
        &d,
        ".deb",
        |copie| {
            let dossier = copie.parent().expect("son dossier");
            let mode = std::fs::metadata(dossier)
                .expect("le dossier")
                .permissions()
                .mode();
            let fichier = std::fs::metadata(copie)
                .expect("la copie")
                .permissions()
                .mode();
            vu = Some((
                copie.to_path_buf(),
                std::fs::read(copie).expect("lue"),
                mode & 0o777,
                fichier & 0o777,
            ));
            Ok(())
        },
    )
    .expect("posé");
    let (copie, octets, mode, fichier) = vu.expect("l'outil a été appelé");
    assert!(copie.starts_with(&*d) && copie.extension().is_some_and(|e| e == "deb"));
    assert_eq!(
        octets, MESSAGE,
        "l'outil a reçu d'autres octets que les vérifiés"
    );
    assert_eq!(
        (mode, fichier),
        (0o700, 0o600),
        "la copie est à la portée des autres"
    );
    assert!(!copie.exists(), "la copie reste derrière");
}

/// **Seul l'administrateur pose** : lancé par un compte ordinaire, le poseur refuse.
#[test]
fn test_bug_158_le_poseur_refuse_un_compte_ordinaire() {
    // SAFETY: `geteuid` ne lit que l'identité du processus.
    if unsafe { libc::geteuid() } == 0 {
        crate::sautee::sautee(
            "un compte ordinaire (celui-ci est le super-utilisateur)",
            false,
        );
        return;
    }
    let arguments = ["/nulle/part.deb".to_string(), SIG_PREHACHEE.to_string()];
    assert_eq!(super::en_poseur(&arguments), 1);
    let refus = super::poser_en_administrateur(&arguments).expect_err("refusé");
    assert!(refus.contains("administrateur"), "{refus}");
}

/// **L'administrateur n'atteint rien avant le poseur** (🐞 158, la condition) : la
/// première instruction de `main` l'aiguille, avant les greffons, la fenêtre, la carte
/// graphique, les réglages et la télémétrie.
#[test]
fn test_bug_158_le_poseur_passe_en_tout_premier() {
    let main = include_str!("../../main.rs");
    let corps = main.split("fn main()").nth(1).expect("main");
    let instructions: Vec<&str> = (corps.lines().skip(1))
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("//"))
        .take(2)
        .collect();
    assert_eq!(
        instructions,
        [
            "#[cfg(target_os = \"linux\")]",
            "glucose_desktop::mise_a_jour::paquet::si_poseur();",
        ]
    );
}

/// **Le poseur n'atteint que sa liste** : tout ce que ce fichier appelle ailleurs dans Glucose
/// est ici, et rien n'y touche une fenêtre, un réglage ou la télémétrie. Un appel de plus fait
/// tomber l'épreuve : il se justifie, ou il part.
#[test]
fn test_bug_158_le_poseur_n_atteint_que_sa_liste() {
    let source = include_str!("../paquet.rs");
    let code = source.split("#[cfg(test)]").next().expect("le code");
    let mut atteint: Vec<&str> = ["crate::", "super::"]
        .iter()
        .flat_map(|debut| code.match_indices(debut))
        .map(|(i, _)| {
            let reste = &code[i..];
            let fin = reste
                .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':' || c == '!'))
                .unwrap_or(reste.len());
            &reste[..fin]
        })
        .filter(|chemin| !code.contains(&format!("[`{chemin}`]")))
        .collect();
    atteint.sort_unstable();
    atteint.dedup();
    assert_eq!(
        atteint,
        [
            "crate::dire!",
            "crate::plateforme::administrateur::lancer",
            // Le mot d'un refus, et un numéro de version qui se compare : ni l'un ni l'autre ne touche à rien (🐞 477).
            "super::Refus::AutreVersion",
            "super::cycle::CLE",
            "super::cycle::OCTETS_MAX",
            "super::installation::Installation::Deb",
            "super::installation::Installation::Rpm",
            "super::installation::Installation::de_ce_programme",
            "super::verifier",
            "super::version::Version",
        ]
    );
}
