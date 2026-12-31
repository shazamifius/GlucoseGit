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

#[cfg(not(windows))]
mod voisin;
#[cfg(all(test, not(windows)))]
pub(crate) use voisin::SOURD;

use std::fs::{File, OpenOptions};
use std::ops::{Deref, DerefMut};
use std::path::Path;

/// **Un fichier que ce Glucose tient seul**, et qu'il rend en le lâchant (🐞 441).
///
/// Hors de Windows, fermer ne suffit pas : le verrou tient tant qu'il reste une copie du fichier ouvert, et un
/// programme lancé à cet instant en hérite une, le temps de démarrer. Le document qu'on venait de fermer se disait alors
/// « ouvert dans une autre fenêtre ». Le rendre par `unlock` le lâche pour toutes les copies à la fois.
#[derive(Debug)]
pub struct Tenu {
    fichier: File,
    /// Son verrou, posé à côté : le disque du document n'en connaît pas (🐞 453).
    voisin: Option<Box<Tenu>>,
}

impl Tenu {
    fn seul(fichier: File) -> Self {
        Self {
            fichier,
            voisin: None,
        }
    }

    /// **Seul ce poste sait qu'on y écrit** : un autre ordinateur pourrait ouvrir ce document et y écrire aussi (🐞 453).
    pub fn d_ici_seulement(&self) -> bool {
        self.voisin.is_some()
    }
}

/// Un fichier ouvert sans son verrou : la copie qu'on lit pendant un allègement.
impl From<File> for Tenu {
    fn from(f: File) -> Self {
        Self::seul(f)
    }
}

impl Deref for Tenu {
    type Target = File;

    fn deref(&self) -> &File {
        &self.fichier
    }
}

impl DerefMut for Tenu {
    fn deref_mut(&mut self) -> &mut File {
        &mut self.fichier
    }
}

#[cfg(not(windows))]
impl Drop for Tenu {
    fn drop(&mut self) {
        let _ = self.fichier.unlock();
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
    match voisin::demander(&f, false) {
        voisin::Reponse::Pris => {}
        voisin::Reponse::Tenu => return Err(deja_tenu(chemin)),
        // Ni ici ni à côté : écrire sans savoir si un autre écrit casserait l'histoire. Il s'ouvre sans s'écrire.
        voisin::Reponse::NeSaitPas(e) => {
            let voisin = voisin::prendre(&f).map_err(|_| dire(chemin, &e))?;
            let voisin = Some(Box::new(voisin.ok_or_else(|| deja_tenu(chemin))?));
            return Ok(Tenu { fichier: f, voisin });
        }
    }
    Ok(Tenu::seul(f))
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
    File::open(chemin).is_ok_and(|f| match voisin::demander(&f, true) {
        voisin::Reponse::Tenu => true,
        voisin::Reponse::Pris => {
            drop(Tenu::seul(f));
            false
        }
        voisin::Reponse::NeSaitPas(_) => voisin::tenu(&f),
    })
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
        drop(Tenu::seul(l_autre));
        ouvrir_seul(&mut OpenOptions::new(), &chemin).expect("la question finie, il s'ouvre");
    }

    /// **Un disque qui ne connaît pas les verrous** (🐞 453) : ce refus passait pour un verrou pris, et deux fenêtres écrivaient
    /// dans le même document. La seconde est arrêtée, la question le dit, et le lâcher le rend.
    #[cfg(not(windows))]
    #[test]
    fn bug_453_sans_verrou_sur_ce_disque_deux_fenetres_n_ecrivent_pas() {
        let d = crate::epreuve::Dossier::nouveau("verrou-453");
        let (chemin, autre) = (d.join("a.glucose"), d.join("b.glucose"));
        std::fs::write(&chemin, "x").expect("écrit");
        std::fs::write(&autre, "y").expect("écrit");
        let seul = |c: &Path| ouvrir_seul(&mut OpenOptions::new(), c);
        assert!(!seul(&chemin).expect("libre").d_ici_seulement());
        voisin::SOURD.set(true);
        assert!(!ecrit_ailleurs(&chemin), "personne n'y écrit");
        let tenu = seul(&chemin).expect("libre");
        assert!(tenu.d_ici_seulement(), "et il le dit");
        assert_eq!(seul(&chemin).unwrap_err(), deja_tenu(&chemin));
        assert!(tenu_ailleurs(&chemin) && ecrit_ailleurs(&chemin));
        // Un autre document, lui, est libre ; et celui qui prend la place du premier aussi, comme sous `flock`.
        assert!(!tenu_ailleurs(&autre));
        std::fs::rename(&autre, &chemin).expect("remplacé");
        let neuf = seul(&chemin).expect("le neuf s'ouvre, l'ancien encore tenu");
        drop(tenu);
        assert!(tenu_ailleurs(&chemin), "le neuf reste tenu");
        drop(neuf);
        assert!(!tenu_ailleurs(&chemin));
        drop(seul(&chemin).expect("il se rouvre"));
        voisin::SOURD.set(false);
    }

    /// Ce que fait un processus d'épreuve : `tenir` le document, ou le `demander`.
    #[cfg(not(windows))]
    pub(super) const ROLE: &str = "GLUCOSE_EPREUVE_VERROU";

    /// **Deux fenêtres dont le dossier temporaire diffère se voient** (🐞 453) : un terminal `nix-shell` change le sien.
    #[cfg(not(windows))]
    #[test]
    fn bug_453_le_verrou_ne_suit_pas_le_dossier_temporaire() {
        use std::io::Read;
        use std::process::{Command, Stdio};
        let d = crate::epreuve::Dossier::nouveau("verrou-tmpdir");
        std::fs::write(d.join("a.glucose"), "x").expect("écrit");
        let fenetre = |role: &str| {
            let temporaire = d.join(role);
            std::fs::create_dir_all(&temporaire).expect("son temporaire");
            let mut c = Command::new(std::env::current_exe().expect("l'épreuve"));
            c.args(["--exact", "persist::verrou::tests::une_fenetre"])
                .args(["--ignored", "--test-threads=1", "--nocapture"])
                .env(ROLE, role)
                .env("GLUCOSE_EPREUVE_DOCUMENT", d.join("a.glucose"))
                .env("TMPDIR", temporaire)
                .env("XDG_STATE_HOME", d.join("etat"))
                .env_remove("LOCALAPPDATA")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped());
            c
        };
        let mut premiere = fenetre("tenir").spawn().expect("la première fenêtre");
        let (mut dit, mut lu) = (premiere.stdout.take().expect("sa voix"), Vec::new());
        while !lu.ends_with(b"TENU") {
            let mut octet = [0];
            assert_eq!(
                dit.read(&mut octet).expect("lue"),
                1,
                "elle devait le tenir"
            );
            lu.push(octet[0]);
        }
        let seconde = fenetre("demander").output().expect("la seconde fenêtre");
        drop(premiere.stdin.take());
        assert!(premiere.wait().expect("finie").success());
        assert!(
            seconde.status.success(),
            "elle a pris un document déjà tenu"
        );
    }

    #[cfg(not(windows))]
    #[test]
    #[ignore = "lancée par bug_453_le_verrou_ne_suit_pas_le_dossier_temporaire"]
    fn une_fenetre() {
        let Some(role) = std::env::var_os(ROLE) else {
            return;
        };
        let chemin = std::env::var_os("GLUCOSE_EPREUVE_DOCUMENT").expect("le document");
        let chemin = Path::new(&chemin);
        voisin::SOURD.set(true);
        let tenu = ouvrir_seul(&mut OpenOptions::new(), chemin);
        if role == "demander" {
            assert_eq!(tenu.unwrap_err(), deja_tenu(chemin));
            return;
        }
        let _tenu = tenu.expect("libre");
        print!("TENU");
        let _ = std::io::Write::flush(&mut std::io::stdout());
        let _ = std::io::stdin().read_line(&mut String::new());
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
