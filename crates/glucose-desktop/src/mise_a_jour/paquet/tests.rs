//! 🐞 158 : ce que l'administrateur pose est ce qu'il a vérifié — par les signatures d'essai.

use super::poser_ces_octets;
use crate::epreuve::Dossier;
use crate::mise_a_jour::tests::{CLE_D_ESSAI, MESSAGE, SIG_PREHACHEE};
use std::os::unix::fs::PermissionsExt;

/// **Rien n'est posé sans la signature**, et rien ne reste derrière.
#[test]
fn test_bug_158_un_paquet_non_signe_n_est_jamais_pose() {
    let d = Dossier::nouveau("paquet-non-signe");
    let mut appele = false;
    let r = poser_ces_octets(
        b"autre chose",
        SIG_PREHACHEE,
        CLE_D_ESSAI,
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
    poser_ces_octets(MESSAGE, SIG_PREHACHEE, CLE_D_ESSAI, &d, ".deb", |copie| {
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
    })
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
    // SAFETY : `geteuid` ne lit que l'identité du processus.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let arguments = ["/nulle/part.deb".to_string(), SIG_PREHACHEE.to_string()];
    assert_eq!(super::en_poseur(&arguments), 1);
    let refus = super::poser_en_administrateur(&arguments).expect_err("refusé");
    assert!(refus.contains("administrateur"), "{refus}");
}
