//! 🐞 670 — le premier « oui » n'envoie rien de la session d'avant.

use super::tests::vu_par_le_systeme;
use super::BoiteNoire;
use crate::epreuve::Dossier;
use crate::telemetrie::Telemetrie;
use std::path::{Path, PathBuf};

/// Le nom d'une session dit sa seconde et son processus : d'ici, deux auraient le même. Chacune prend la sienne.
fn mettre_a_part(chemin: &Path, minute: &mut u64) -> PathBuf {
    *minute += 1;
    let nom = super::fichiers::nom_de_session(*minute * 60_000, std::process::id());
    let a_part = chemin.with_file_name(nom);
    std::fs::rename(chemin, &a_part).expect("mise à part");
    // Deux sessions nées dans la même milliseconde n'auraient pas d'ordre.
    std::thread::sleep(std::time::Duration::from_millis(3));
    a_part
}

/// Une session qui plante, puis celle qui s'ouvre après elle : son fichier, et si son lancement sait comment l'autre a fini.
fn plante_puis_rouvre(d: &Dossier, minute: &mut u64) -> (PathBuf, bool) {
    let (b, _) = BoiteNoire::ouvrir_avec(d, |_| Vec::new(), Vec::new).expect("ouverte");
    b.synchroniser();
    let vu = vu_par_le_systeme(b.chemin(), false);
    let chemin = b.chemin().to_path_buf();
    drop(b);
    mettre_a_part(&chemin, minute);
    let (b, avant) = BoiteNoire::ouvrir_avec(d, move |_| vec![vu], Vec::new).expect("rouverte");
    let chemin = b.chemin().to_path_buf();
    b.clore();
    let su = avant.is_some_and(|p| p.plantage.is_some());
    (mettre_a_part(&chemin, minute), su)
}

/// **Sans réponse, ou après un « non », la session qui s'ouvre ne dit rien de celle d'avant**, qu'elle parte ensuite ou non ; le
/// lancement, lui, sait toujours comment elle a fini. Le « oui » donné, la suivante raconte celle où on l'a dit.
#[test]
fn bug_670_le_premier_oui_n_envoie_rien_de_la_session_d_avant() {
    for refuse in [true, false] {
        let mut minute = 0;
        let d = Dossier::nouveau(&format!("avant-670-{refuse}"));
        if refuse {
            let mut t = Telemetrie::habiter_avec(d.to_path_buf(), None, None);
            t.repondre(false).expect("écrit");
        }
        let (ici, su) = plante_puis_rouvre(&d, &mut minute);
        assert!(su, "le lancement sait comment elle a fini");
        let mut t = Telemetrie::habiter_avec(d.to_path_buf(), Some(ici.clone()), None);
        t.repondre(true).expect("écrit");
        let texte = std::fs::read_to_string(&ici).expect("lisible");
        for d_avant in ["precedente", "plantage", "sortie"] {
            let ligne = format!("\"type\":\"{d_avant}\"");
            assert!(!texte.contains(&ligne), "{d_avant} : {texte}");
        }

        let (suivante, _) = plante_puis_rouvre(&d, &mut minute);
        let texte = std::fs::read_to_string(&suivante).expect("lisible");
        assert!(texte.contains("\"type\":\"precedente\""), "{texte}");
        assert!(texte.contains("\"type\":\"plantage\""), "{texte}");
    }
}
