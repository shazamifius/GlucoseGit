//! **Écrire la copie de secours sur le disque** : sens unique, et sans jamais rien détruire qui ne
//! soit à elle. Elle tient la liste de ses fichiers dans `.copie-glucose` ; elle ne retire que
//! ceux-là, et refuse un dossier qui contient autre chose sans y avoir déjà vécu.

use glucose_core::copie_md::Fichier;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// La liste des fichiers que la copie a posés, un chemin par ligne, séparé par « / ».
pub const LISTE: &str = ".copie-glucose";

/// Ce qu'une écriture a fait.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Rapport {
    pub ecrits: usize,
    pub inchanges: usize,
    pub retires: usize,
}

fn chemin_de(dossier: &Path, f: &Fichier) -> PathBuf {
    f.chemin
        .iter()
        .fold(dossier.to_path_buf(), |c, s| c.join(s))
}

fn lire_la_liste(dossier: &Path) -> Option<BTreeSet<String>> {
    let t = std::fs::read_to_string(dossier.join(LISTE)).ok()?;
    Some(
        t.lines()
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect(),
    )
}

/// **Écrit la copie** : ce qui a changé seulement, puis retire ce qu'elle avait posé et que le
/// document n'a plus, puis les dossiers qu'elle laisse vides, puis sa liste.
pub fn ecrire(dossier: &Path, fichiers: &[Fichier]) -> Result<Rapport, String> {
    let ancienne = lire_la_liste(dossier);
    if ancienne.is_none() && dossier.is_dir() {
        let vide = std::fs::read_dir(dossier)
            .map_err(|e| format!("lire le dossier : {e}"))?
            .next()
            .is_none();
        if !vide {
            return Err(
                "ce dossier n'est pas vide et n'est pas une copie de Glucose : choisis-en \
                        un autre, vide"
                    .into(),
            );
        }
    }
    std::fs::create_dir_all(dossier).map_err(|e| format!("créer le dossier : {e}"))?;
    let mut rapport = Rapport::default();
    let mut neuve = BTreeSet::new();
    for f in fichiers {
        let chemin = chemin_de(dossier, f);
        neuve.insert(f.chemin.join("/"));
        if std::fs::read_to_string(&chemin).is_ok_and(|v| v == f.contenu) {
            rapport.inchanges += 1;
            continue;
        }
        if let Some(parent) = chemin.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("créer un dossier : {e}"))?;
        }
        // Posé d'un coup : une coupure ne laisse jamais un fichier à moitié écrit.
        crate::persist::atomic::ecrire_d_un_bloc(&chemin, f.contenu.as_bytes())
            .map_err(|e| format!("écrire : {e}"))?;
        rapport.ecrits += 1;
    }
    for ancien in ancienne.iter().flatten().filter(|a| !neuve.contains(*a)) {
        let chemin = ancien
            .split('/')
            .fold(dossier.to_path_buf(), |c, s| c.join(s));
        if std::fs::remove_file(&chemin).is_ok() {
            rapport.retires += 1;
            retirer_les_dossiers_vides(dossier, chemin.parent());
        }
    }
    let liste: Vec<&str> = neuve.iter().map(String::as_str).collect();
    std::fs::write(dossier.join(LISTE), liste.join("\n")).map_err(|e| format!("liste : {e}"))?;
    Ok(rapport)
}

/// Remonte depuis ce dossier en retirant les vides, sans jamais toucher à la racine.
fn retirer_les_dossiers_vides(racine: &Path, depuis: Option<&Path>) {
    let mut courant = depuis.map(Path::to_path_buf);
    while let Some(d) = courant {
        if d == racine || !d.starts_with(racine) || std::fs::remove_dir(&d).is_err() {
            return;
        }
        courant = d.parent().map(Path::to_path_buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(chemin: &[&str], contenu: &str) -> Fichier {
        Fichier {
            chemin: chemin.iter().map(|s| (*s).into()).collect(),
            contenu: contenu.into(),
        }
    }

    #[test]
    fn la_copie_s_ecrit_se_met_a_jour_et_retire_ce_qui_a_disparu() {
        let d = crate::epreuve::Dossier::nouveau("copie-md");
        let dossier = d.join("copie");
        let a = ecrire(
            &dossier,
            &[f(&["T", "B", "a.md"], "un\n"), f(&["T", "b.md"], "deux\n")],
        )
        .expect("écrit");
        assert_eq!((a.ecrits, a.inchanges, a.retires), (2, 0, 0));
        let b = ecrire(&dossier, &[f(&["T", "b.md"], "deux changé\n")]).expect("écrit");
        assert_eq!((b.ecrits, b.inchanges, b.retires), (1, 0, 1));
        assert!(
            !dossier.join("T").join("B").exists(),
            "le dossier vide s'en va"
        );
        assert_eq!(
            std::fs::read_to_string(dossier.join("T/b.md")).unwrap(),
            "deux changé\n"
        );
        let c = ecrire(&dossier, &[f(&["T", "b.md"], "deux changé\n")]).expect("écrit");
        assert_eq!((c.ecrits, c.inchanges, c.retires), (0, 1, 0));
    }

    #[test]
    fn un_dossier_qui_n_est_pas_a_elle_n_est_jamais_touche() {
        let d = crate::epreuve::Dossier::nouveau("copie-md-refus");
        let dossier = d.join("mes-affaires");
        std::fs::create_dir_all(&dossier).unwrap();
        std::fs::write(dossier.join("important.txt"), "à moi").unwrap();
        let e = ecrire(&dossier, &[f(&["a.md"], "x")]).expect_err("refusé");
        assert!(e.contains("pas vide"), "{e}");
        assert!(!dossier.join("a.md").exists());
        assert_eq!(
            std::fs::read_to_string(dossier.join("important.txt")).unwrap(),
            "à moi"
        );
    }

    #[test]
    fn un_fichier_a_toi_dans_sa_copie_reste() {
        let d = crate::epreuve::Dossier::nouveau("copie-md-reste");
        let dossier = d.join("copie");
        ecrire(&dossier, &[f(&["a.md"], "x")]).unwrap();
        std::fs::write(dossier.join("mien.txt"), "à moi").unwrap();
        ecrire(&dossier, &[]).unwrap();
        assert!(dossier.join("mien.txt").exists());
        assert!(!dossier.join("a.md").exists());
    }
}
