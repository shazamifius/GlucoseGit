//! **Un seul scribe par fichier.**
//!
//! Deux fenêtres qui ajouteraient chacune sa suite au même document casseraient sa chaîne à
//! la première écriture de la seconde : tout ce qu'elle écrirait ensuite serait perdu à la
//! relecture. Le fichier d'un document s'ouvre donc pour y écrire **seul** — sous Windows en
//! ne partageant que la lecture, ailleurs sous un verrou exclusif (`flock`, consultatif : il
//! n'arrête que ceux qui le demandent, c'est-à-dire les autres Glucose). Lire reste permis à
//! tous : la Time Machine, une autre fenêtre qui ouvre le document pour le regarder.
//!
//! Une fenêtre qui trouve le document tenu l'ouvre comme un fichier en lecture seule : ses
//! changements vont dans un brouillon, et l'ouverture dit pourquoi.

use std::fs::{File, OpenOptions};
use std::ops::{Deref, DerefMut};
use std::path::Path;

/// **Un fichier que ce Glucose tient seul**, et qu'il rend en le lâchant (🐞 441).
///
/// Hors de Windows, fermer ne suffit pas : le verrou tient tant qu'il reste une copie du fichier ouvert, et un
/// programme lancé à cet instant en hérite une, le temps de démarrer. Le document qu'on venait de fermer se disait alors
/// « ouvert dans une autre fenêtre ». Le rendre par `unlock` le lâche pour toutes les copies à la fois.
#[derive(Debug)]
pub struct Tenu(File);

/// Un fichier ouvert sans son verrou : la copie qu'on lit pendant un allègement.
impl From<File> for Tenu {
    fn from(f: File) -> Self {
        Self(f)
    }
}

impl Deref for Tenu {
    type Target = File;

    fn deref(&self) -> &File {
        &self.0
    }
}

impl DerefMut for Tenu {
    fn deref_mut(&mut self) -> &mut File {
        &mut self.0
    }
}

#[cfg(not(windows))]
impl Drop for Tenu {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// Ouvre ce fichier pour y écrire, seul. Rien n'y est vidé ni écrit ici : un fichier qu'une
/// autre fenêtre tient ne doit pas être touché par celle-ci — hors de Windows, le verrou ne
/// se prend qu'une fois le fichier ouvert.
pub fn ouvrir_seul(o: &mut OpenOptions, chemin: &Path) -> Result<Tenu, String> {
    o.read(true).write(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        /// `FILE_SHARE_READ` : les autres lisent, personne d'autre n'écrit.
        const LECTURE_SEULE: u32 = 1;
        o.share_mode(LECTURE_SEULE);
    }
    let f = o.open(chemin).map_err(|e| dire(chemin, &e))?;
    #[cfg(not(windows))]
    if let Err(std::fs::TryLockError::WouldBlock) = f.try_lock() {
        return Err(deja_tenu(chemin));
    }
    Ok(Tenu(f))
}

/// Un autre Glucose écrit-il dans ce fichier ? Sous Windows, s'ouvrir sans aucun partage
/// échoue tant qu'un autre le tient — **d'une violation de partage (32)** : un fichier absent
/// ou des droits qui manquent n'y ressemblent pas, et `dire` s'appuie sur cette réponse.
#[cfg(windows)]
pub fn tenu_ailleurs(chemin: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(chemin)
        .is_err_and(|e| e.raw_os_error() == Some(32))
}

/// Un autre Glucose écrit-il dans ce fichier ? Ailleurs qu'à Windows, son verrou le dit : la question en prend un
/// **partagé**, qui n'arrête pas une autre question posée au même instant, et le rend aussitôt.
#[cfg(not(windows))]
pub fn tenu_ailleurs(chemin: &Path) -> bool {
    let libre = |f: File| match f.try_lock_shared() {
        Err(std::fs::TryLockError::WouldBlock) => false,
        _ => {
            drop(Tenu(f));
            true
        }
    };
    File::open(chemin).is_ok_and(|f| !libre(f))
}

/// **Une autre fenêtre de Glucose écrit-elle ce document ?** L'épreuve même que passerait son
/// scribe — l'ouvrir seul en écriture, puis le lâcher —, si bien qu'un lecteur ordinaire (un
/// antivirus, l'aperçu de l'Explorateur) ne la fait pas échouer : seul un autre écrivain. Hors de Windows, le verrou le
/// dit déjà, sans le prendre pour soi ([`tenu_ailleurs`]).
#[cfg(not(windows))]
pub fn ecrit_ailleurs(chemin: &Path) -> bool {
    tenu_ailleurs(chemin)
}

#[cfg(windows)]
pub fn ecrit_ailleurs(chemin: &Path) -> bool {
    matches!(
        ouvrir_seul(&mut OpenOptions::new(), chemin),
        Err(e) if e == deja_tenu(chemin)
    )
}

/// Ces deux chemins désignent-ils le même fichier ? `C:\x` et `c:/x` aussi.
pub fn meme_fichier(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Ce qu'un fichier qui ne s'ouvre pas en écriture veut dire, dans les mots de l'utilisateur.
///
/// Sous Windows, un document qu'une autre fenêtre tient se dit de deux façons : le partage
/// refusé (32) à l'ouverture, l'accès refusé (5) au remplacement d'un fichier qu'elle tient
/// ouvert. Le 5 sort aussi d'un vrai refus de droits : il ne se traduit donc qu'après avoir
/// **demandé** si un autre Glucose tient le fichier (🐞 56).
pub fn dire(chemin: &Path, e: &std::io::Error) -> String {
    if cfg!(windows) && est_un_fichier_tenu(e.raw_os_error(), || tenu_ailleurs(chemin)) {
        return deja_tenu(chemin);
    }
    format!("{} : {e}", chemin.display())
}

/// Ce code d'erreur de Windows dit-il qu'un autre tient le fichier ? Le 32 toujours ; le 5
/// seulement si `tenu` — qu'on ne demande qu'alors — le confirme.
fn est_un_fichier_tenu(code: Option<i32>, tenu: impl FnOnce() -> bool) -> bool {
    /// `ERROR_ACCESS_DENIED` : un droit manque, ou un autre tient le fichier ouvert.
    const ACCES_REFUSE: i32 = 5;
    /// `ERROR_SHARING_VIOLATION` : un autre le tient déjà.
    const PARTAGE_REFUSE: i32 = 32;
    match code {
        Some(PARTAGE_REFUSE) => true,
        Some(ACCES_REFUSE) => tenu(),
        _ => false,
    }
}

pub fn deja_tenu(chemin: &Path) -> String {
    format!(
        "{} est déjà ouvert en écriture ailleurs — dans une autre fenêtre de Glucose ?",
        chemin.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Un programme lancé ne garde pas le document** (🐞 441). `try_clone` est ce que l'enfant hérite : le même fichier
    /// ouvert, donc le même verrou. Le document fermé est libre, même tant que cette copie vit ; ouvert, il est bien tenu.
    #[cfg(not(windows))]
    #[test]
    fn bug_441_un_document_ferme_est_libre_malgre_une_copie_heritee() {
        let d = crate::epreuve::Dossier::nouveau("verrou-441");
        let chemin = d.join("a.glucose");
        std::fs::write(&chemin, "x").expect("écrit");
        let seul = || ouvrir_seul(&mut OpenOptions::new(), &chemin);
        let tenu = seul().expect("libre");
        let herite = tenu.try_clone().expect("une copie");
        assert!(tenu_ailleurs(&chemin) && ecrit_ailleurs(&chemin));
        drop(tenu);
        assert!(
            !tenu_ailleurs(&chemin),
            "il se croit encore ouvert ailleurs"
        );
        assert!(!ecrit_ailleurs(&chemin));
        drop(seul().expect("il se rouvre"));
        drop(herite);
    }

    /// Deux Glucose qui se demandent en même temps si un document est libre ne se répondent pas « non » l'un à l'autre.
    #[cfg(not(windows))]
    #[test]
    fn bug_441_poser_la_question_ne_tient_pas_le_document() {
        let d = crate::epreuve::Dossier::nouveau("verrou-441-question");
        let chemin = d.join("a.glucose");
        std::fs::write(&chemin, "x").expect("écrit");
        let l_autre = File::open(&chemin).expect("ouvert");
        l_autre.try_lock_shared().expect("sa question");
        assert!(!tenu_ailleurs(&chemin) && !ecrit_ailleurs(&chemin));
        // Ce qui reste vrai : celui qui ouvre pour écrire pendant la question est refusé, le temps qu'elle dure.
        assert!(ouvrir_seul(&mut OpenOptions::new(), &chemin).is_err());
        drop(Tenu(l_autre));
        ouvrir_seul(&mut OpenOptions::new(), &chemin).expect("la question finie, il s'ouvre");
    }

    /// **Le 5 se traduit seulement si un autre tient le fichier** ; le 32, toujours.
    #[test]
    fn test_l_acces_refuse_dit_qui_tient_le_fichier_seulement_si_un_autre_le_tient() {
        assert!(est_un_fichier_tenu(Some(5), || true));
        assert!(
            !est_un_fichier_tenu(Some(5), || false),
            "un vrai refus de droits"
        );
        assert!(est_un_fichier_tenu(Some(32), || false));
        assert!(!est_un_fichier_tenu(Some(2), || true));
        assert!(!est_un_fichier_tenu(None, || true));
    }
}
