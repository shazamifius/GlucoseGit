//! **Écrire la copie de secours sur le disque** : sens unique, et sans jamais rien détruire qui ne
//! soit à elle. Elle tient la liste de ses fichiers dans `.copie-glucose` ; elle ne retire que
//! ceux-là, et refuse un dossier qui contient autre chose sans y avoir déjà vécu.

use glucose_core::copie_md::{Contenu, Fichier};
use std::collections::{BTreeSet, HashMap};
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

/// Ce qu'on sait de chaque photo posée : sa clé, par chemin (`.copie-glucose-photos`, une ligne
/// « chemin⇥clé »). Les octets d'une clé ne changent jamais (une photo remplacée en prend une
/// autre) : même chemin, même clé, le fichier est à jour sans relire ses octets.
pub const PHOTOS: &str = ".copie-glucose-photos";

/// Où lire les octets d'une photo, par sa clé (le registre des objets du document).
pub type Lire<'a> = &'a (dyn Fn(&str) -> Option<Vec<u8>> + Sync);

fn lire_les_photos(dossier: &Path) -> HashMap<String, String> {
    let t = std::fs::read_to_string(dossier.join(PHOTOS)).unwrap_or_default();
    t.lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(c, k)| (c.to_string(), k.to_string()))
        .collect()
}

/// Refuse un dossier qui contient autre chose sans avoir déjà porté la copie.
fn est_a_elle(dossier: &Path, ancienne: Option<&BTreeSet<String>>) -> Result<(), String> {
    if ancienne.is_some() || !dossier.is_dir() {
        return Ok(());
    }
    let vide = std::fs::read_dir(dossier)
        .map_err(|e| format!("lire le dossier : {e}"))?
        .next()
        .is_none();
    if vide {
        return Ok(());
    }
    Err(
        "ce dossier n'est pas vide et n'est pas une copie de Glucose : choisis-en un autre, vide"
            .into(),
    )
}

/// Pose un fichier d'un coup (une coupure ne laisse jamais un fichier à moitié écrit).
fn poser(chemin: &Path, octets: &[u8]) -> Result<(), String> {
    if let Some(parent) = chemin.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("créer un dossier : {e}"))?;
    }
    crate::persist::atomic::ecrire_d_un_bloc(chemin, octets).map_err(|e| format!("écrire : {e}"))
}

/// **Un fichier de la copie** : `Some(true)` écrit, `Some(false)` déjà à jour, `None` une photo
/// dont les octets ne se lisent pas encore (collée à l'instant) — elle viendra au tour suivant.
fn copier_un(
    chemin: &Path,
    nom: &str,
    contenu: &Contenu,
    photos: &mut HashMap<String, String>,
    lire: Lire,
) -> Result<Option<bool>, String> {
    match contenu {
        Contenu::Texte(t) => {
            if std::fs::read_to_string(chemin).is_ok_and(|v| v == *t) {
                return Ok(Some(false));
            }
            poser(chemin, t.as_bytes()).map(|()| Some(true))
        }
        Contenu::Photo { cle } => {
            if photos.get(nom) == Some(cle) && chemin.is_file() {
                return Ok(Some(false));
            }
            let Some(octets) = lire(cle) else {
                return Ok(None);
            };
            poser(chemin, &octets)?;
            photos.insert(nom.to_string(), cle.clone());
            Ok(Some(true))
        }
    }
}

/// **Écrit la copie** : ce qui a changé seulement, puis retire ce qu'elle avait posé et que le
/// document n'a plus, puis les dossiers qu'elle laisse vides, puis ses listes.
pub fn ecrire(dossier: &Path, fichiers: &[Fichier], lire: Lire) -> Result<Rapport, String> {
    let ancienne = lire_la_liste(dossier);
    est_a_elle(dossier, ancienne.as_ref())?;
    std::fs::create_dir_all(dossier).map_err(|e| format!("créer le dossier : {e}"))?;
    let (mut rapport, mut neuve) = (Rapport::default(), BTreeSet::new());
    let mut photos = lire_les_photos(dossier);
    for f in fichiers {
        let (chemin, nom) = (chemin_de(dossier, f), f.chemin.join("/"));
        match copier_un(&chemin, &nom, &f.contenu, &mut photos, lire)? {
            Some(true) => rapport.ecrits += 1,
            Some(false) => rapport.inchanges += 1,
            None if !chemin.is_file() => continue,
            None => {}
        }
        neuve.insert(nom);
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
    let photos: Vec<String> = (photos.iter().filter(|(c, _)| neuve.contains(*c)))
        .map(|(c, k)| format!("{c}\t{k}"))
        .collect();
    std::fs::write(dossier.join(PHOTOS), photos.join("\n")).map_err(|e| format!("photos : {e}"))?;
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
            contenu: Contenu::Texte(contenu.into()),
        }
    }

    fn rien(_: &str) -> Option<Vec<u8>> {
        None
    }

    #[test]
    fn la_copie_s_ecrit_se_met_a_jour_et_retire_ce_qui_a_disparu() {
        let d = crate::epreuve::Dossier::nouveau("copie-md");
        let dossier = d.join("copie");
        let a = ecrire(
            &dossier,
            &[f(&["T", "B", "a.md"], "un\n"), f(&["T", "b.md"], "deux\n")],
            &rien,
        )
        .expect("écrit");
        assert_eq!((a.ecrits, a.inchanges, a.retires), (2, 0, 0));
        let b = ecrire(&dossier, &[f(&["T", "b.md"], "deux changé\n")], &rien).expect("écrit");
        assert_eq!((b.ecrits, b.inchanges, b.retires), (1, 0, 1));
        assert!(
            !dossier.join("T").join("B").exists(),
            "le dossier vide s'en va"
        );
        assert_eq!(
            std::fs::read_to_string(dossier.join("T/b.md")).unwrap(),
            "deux changé\n"
        );
        let c = ecrire(&dossier, &[f(&["T", "b.md"], "deux changé\n")], &rien).expect("écrit");
        assert_eq!((c.ecrits, c.inchanges, c.retires), (0, 1, 0));
    }

    #[test]
    fn un_dossier_qui_n_est_pas_a_elle_n_est_jamais_touche() {
        let d = crate::epreuve::Dossier::nouveau("copie-md-refus");
        let dossier = d.join("mes-affaires");
        std::fs::create_dir_all(&dossier).unwrap();
        std::fs::write(dossier.join("important.txt"), "à moi").unwrap();
        let e = ecrire(&dossier, &[f(&["a.md"], "x")], &rien).expect_err("refusé");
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
        ecrire(&dossier, &[f(&["a.md"], "x")], &rien).unwrap();
        std::fs::write(dossier.join("mien.txt"), "à moi").unwrap();
        ecrire(&dossier, &[], &rien).unwrap();
        assert!(dossier.join("mien.txt").exists());
        assert!(!dossier.join("a.md").exists());
    }

    fn photo(chemin: &[&str], cle: &str) -> Fichier {
        Fichier {
            chemin: chemin.iter().map(|s| (*s).into()).collect(),
            contenu: Contenu::Photo { cle: cle.into() },
        }
    }

    /// **Les photos** : leurs octets se lisent une fois ; à jour (même chemin, même clé), jamais
    /// relus ; une photo pas encore lisible attend le tour suivant sans rien retirer ; une autre clé
    /// au même chemin se récrit.
    #[test]
    fn une_photo_se_copie_une_fois_et_attend_ses_octets() {
        let d = crate::epreuve::Dossier::nouveau("copie-md-photos");
        let dossier = d.join("copie");
        let lues = std::sync::Mutex::new(Vec::new());
        let lire = |cle: &str| {
            lues.lock().unwrap().push(cle.to_string());
            (cle != "pas-encore").then(|| cle.as_bytes().to_vec())
        };
        let a = ecrire(&dossier, &[photo(&["T", "p.png"], "k1")], &lire).unwrap();
        assert_eq!((a.ecrits, a.inchanges), (1, 0));
        assert_eq!(std::fs::read(dossier.join("T/p.png")).unwrap(), b"k1");
        let b = ecrire(&dossier, &[photo(&["T", "p.png"], "k1")], &lire).unwrap();
        assert_eq!((b.ecrits, b.inchanges), (0, 1));
        assert_eq!(
            lues.lock().unwrap().len(),
            1,
            "une photo à jour ne se relit pas"
        );
        let c = ecrire(&dossier, &[photo(&["T", "p.png"], "pas-encore")], &lire).unwrap();
        assert_eq!(
            (c.ecrits, c.retires),
            (0, 0),
            "elle attend, l'ancienne reste"
        );
        let e = ecrire(&dossier, &[photo(&["T", "p.png"], "k2")], &lire).unwrap();
        assert_eq!(e.ecrits, 1);
        assert_eq!(std::fs::read(dossier.join("T/p.png")).unwrap(), b"k2");
        let n = ecrire(&dossier, &[photo(&["T", "neuve.png"], "pas-encore")], &lire).unwrap();
        assert_eq!(n.retires, 1, "l'ancienne s'en va");
        assert!(
            !dossier.join("T/neuve.png").exists(),
            "la neuve n'existe pas encore"
        );
    }
}
