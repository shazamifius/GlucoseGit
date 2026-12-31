//! **Écrire la copie de secours sur le disque** : sens unique, et sans jamais rien détruire qui ne
//! soit à elle. Elle tient la liste de ses fichiers dans `.copie-glucose` ; elle ne retire que
//! ceux-là, et refuse un dossier qui contient autre chose sans y avoir déjà vécu.

use glucose_core::compter::compte;
use glucose_core::copie_md::{Contenu, Fichier};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// La liste des fichiers que la copie a posés, un chemin par ligne, séparé par « / ». Elle s'écrit deux fois : avant
/// le premier fichier, avec ce qu'on va poser — une copie coupée au milieu, même la toute première, reconnaît encore son
/// dossier —, puis à la fin, telle qu'elle est.
pub const LISTE: &str = ".copie-glucose";

/// Ce qu'une écriture a fait.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Rapport {
    pub ecrits: usize,
    pub inchanges: usize,
    pub retires: usize,
    /// Ce que le disque n'a pas voulu : combien de fichiers, et sa première raison.
    pub refuses: usize,
    pub raison: Option<String>,
    /// Les photos dont les octets ne se lisaient pas encore.
    pub attendues: usize,
}

impl Rapport {
    /// Compte un refus. L'ancien fichier, s'il y en a un, reste : comme pour une photo qui n'est pas prête.
    fn refuser(&mut self, raison: String) -> Option<bool> {
        self.refuses += 1;
        self.raison.get_or_insert(raison);
        None
    }

    /// **Tout y est** : rien de refusé, rien d'attendu.
    pub fn entiere(&self) -> bool {
        self.refuses == 0 && self.attendues == 0
    }

    /// **Ce que l'écriture a fait**, dit dans la fenêtre de la copie.
    pub fn en_mots(&self) -> String {
        let mut fait = format!(
            "{}, {}, {}.",
            compte(self.ecrits, "fichier écrit"),
            compte(self.inchanges, "inchangé"),
            compte(self.retires, "retiré")
        );
        if self.attendues > 0 {
            fait += &match self.attendues {
                1 => " 1 photo n'est pas encore lisible.".to_string(),
                n => format!(" {n} photos ne sont pas encore lisibles."),
            };
        }
        match &self.raison {
            None => fait,
            Some(r) => format!(
                "{fait} {} par le disque ({r}).",
                compte(self.refuses, "refusé")
            ),
        }
    }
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
    // Une liste coupée pendant qu'elle s'écrivait laisse son voisin ([`crate::persist::atomic`]) : il est à elle.
    let a_elle = |nom: &str| nom.contains(LISTE) && nom.ends_with(".tmp");
    let vide = std::fs::read_dir(dossier)
        .map_err(|e| format!("lire le dossier : {e}"))?
        .all(|f| f.is_ok_and(|f| a_elle(&f.file_name().to_string_lossy())));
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
/// document n'a plus, puis les dossiers qu'elle laisse vides, puis ses listes. **Un fichier que le disque
/// refuse n'arrête pas les autres** (🐞 439) : il se compte, et se retente à la copie suivante.
pub fn ecrire(dossier: &Path, fichiers: &[Fichier], lire: Lire) -> Result<Rapport, String> {
    let ancienne = lire_la_liste(dossier);
    est_a_elle(dossier, ancienne.as_ref())?;
    std::fs::create_dir_all(dossier).map_err(|e| format!("créer le dossier : {e}"))?;
    let (mut rapport, mut neuve) = (Rapport::default(), BTreeSet::new());
    let mut photos = lire_les_photos(dossier);
    let voulus = fichiers.iter().map(|f| f.chemin.join("/"));
    let avant: BTreeSet<String> = ancienne.iter().flatten().cloned().chain(voulus).collect();
    if ancienne.as_ref() != Some(&avant) {
        poser_une_liste(dossier, LISTE, avant.iter())?;
    }
    for f in fichiers {
        let (chemin, nom) = (chemin_de(dossier, f), f.chemin.join("/"));
        let copie = copier_un(&chemin, &nom, &f.contenu, &mut photos, lire);
        if copie == Ok(None) {
            rapport.attendues += 1;
        }
        match copie.unwrap_or_else(|e| rapport.refuser(e)) {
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
    if neuve != avant {
        poser_une_liste(dossier, LISTE, neuve.iter())?;
    }
    let photos =
        (photos.iter().filter(|(c, _)| neuve.contains(*c))).map(|(c, k)| format!("{c}\t{k}"));
    poser_une_liste(dossier, PHOTOS, photos)?;
    Ok(rapport)
}

/// Une liste de la copie, d'un bloc : un disque plein laisse celle d'avant.
fn poser_une_liste(
    dossier: &Path,
    nom: &str,
    lignes: impl Iterator<Item = impl AsRef<str>>,
) -> Result<(), String> {
    let texte = lignes.fold(String::new(), |t, l| t + l.as_ref() + "\n");
    poser(&dossier.join(nom), texte.as_bytes()).map_err(|e| format!("liste : {e}"))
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

    /// **Un refus du disque n'arrête pas la copie** (🐞 439) : un nom trop long, au milieu, se compte ; les autres
    /// fichiers s'écrivent, et la copie suivante reconnaît son dossier. Avant, tout s'arrêtait là, et le dossier, sans
    /// sa liste, n'était plus jamais le sien.
    #[test]
    fn un_fichier_refuse_n_arrete_pas_les_autres() {
        let d = crate::epreuve::Dossier::nouveau("copie-md-refuse");
        let dossier = d.join("copie");
        let trop_long = "x".repeat(300);
        let voulus = [
            f(&["a.md"], "un\n"),
            f(&[&trop_long, "b.md"], "deux\n"),
            f(&["c.md"], "trois\n"),
        ];
        let a = ecrire(&dossier, &voulus, &rien).expect("la copie se fait");
        assert_eq!((a.ecrits, a.refuses), (2, 1));
        assert!(
            a.en_mots().contains("1 refusé par le disque"),
            "{}",
            a.en_mots()
        );
        assert!(dossier.join("c.md").is_file());
        let b = ecrire(&dossier, &voulus, &rien).expect("son dossier reste le sien");
        assert_eq!((b.ecrits, b.inchanges, b.refuses), (0, 2, 1));
        let c = ecrire(&dossier, &voulus[..1], &rien).expect("écrit");
        assert_eq!((c.retires, c.raison.as_deref()), (1, None));
        assert!(!c.en_mots().contains("refusé"), "{}", c.en_mots());
    }

    /// **Une copie coupée se reprend** (🐞 439) : Glucose tué après le premier fichier de la toute première copie. Son
    /// dossier reste le sien, et rien n'y reste en trop. Avant, la liste ne s'écrivait qu'à la fin.
    #[test]
    fn une_copie_coupee_reconnait_son_dossier() {
        let d = crate::epreuve::Dossier::nouveau("copie-md-coupee");
        let dossier = d.join("copie");
        let coupe = |_: &str| -> Option<Vec<u8>> { panic!("le PC s'éteint") };
        let voulus = [f(&["T", "a.md"], "un\n"), photo(&["T", "p.png"], "k")];
        let tue = std::panic::catch_unwind(|| ecrire(&dossier, &voulus, &coupe));
        assert!(tue.is_err() && dossier.join("T/a.md").is_file());
        let r = ecrire(&dossier, &[f(&["b.md"], "deux\n")], &rien).expect("c'est le sien");
        assert_eq!((r.ecrits, r.retires), (1, 1));
        assert!(!dossier.join("T").exists(), "rien ne reste en trop");
        assert_eq!(lire_la_liste(&dossier).unwrap().len(), 1);
    }

    /// Tué pendant que la première liste s'écrivait : son voisin ne fait pas de ce dossier celui d'un autre.
    #[test]
    fn une_liste_coupee_ne_ferme_pas_son_dossier() {
        let d = crate::epreuve::Dossier::nouveau("copie-md-liste");
        std::fs::write(d.join(format!(".{LISTE}.12.34.tmp")), "T/a").unwrap();
        ecrire(&d, &[f(&["a.md"], "un\n")], &rien).expect("c'est le sien");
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
            (c.ecrits, c.retires, c.attendues, c.entiere()),
            (0, 0, 1, false),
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
