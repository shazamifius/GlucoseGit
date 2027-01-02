//! Écriture atomique : un plantage pendant la sauvegarde ne détruit jamais le fichier
//! précédent.
//!
//! # INVARIANT SAVE-1 — la destination n'est jamais ouverte en écriture
//!
//! Le contenu part dans un fichier **temporaire voisin**, il est poussé jusqu'au disque par
//! `sync_all()`, et c'est seulement ensuite qu'un `rename` le met à la place de la
//! destination. Les trois étapes comptent, et chacune répare un scénario précis :
//!
//! | Étape | Ce qu'elle empêche |
//! |---|---|
//! | Écrire dans un temporaire | Une coupure en plein `write_all` laisse le `.glucose` d'hier intact, pas un fichier à moitié écrit |
//! | `sync_all()` **avant** le renommage | Une coupure de courant juste après le renommage : sans `fsync`, le nom pointerait un contenu encore dans le cache du système, donc perdu |
//! | `rename` | L'opération de remplacement est atomique pour le système de fichiers — un lecteur voit l'ancien fichier ou le nouveau, jamais un entre-deux |
//!
//! Le temporaire est dans le **même dossier** que la destination : un `rename` entre volumes
//! n'est pas atomique (et échoue purement et simplement sous Windows).

mod exclusif;
mod tenu;

use super::pousser;
use crate::error::{DesktopError, DesktopResult};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

fn failed(path: &Path, reason: impl std::fmt::Display) -> DesktopError {
    DesktopError::SaveFailed {
        path: path.display().to_string(),
        reason: reason.to_string(),
    }
}

/// Ce qu'un nom de fichier peut faire : 255 octets sous Linux et Android, 255 unités sous Windows et le Mac — jamais plus
/// d'unités que d'octets.
const NOM_LE_PLUS_LONG: usize = 255;

/// Le début de ce nom, en `octets` au plus : le voisin d'un nom légal est légal (🐞 472).
fn debut_qui_tient(nom: &str, octets: usize) -> &str {
    let fin = (0..=nom.len().min(octets)).rev();
    &nom[..fin
        .into_iter()
        .find(|i| nom.is_char_boundary(*i))
        .unwrap_or(0)]
}

/// **Un nom fait d'un autre nom, qui tient toujours** (🐞 496) : `suite` est là en entier, et `nom` cède ce qu'il faut. Un nom
/// légal donnait sinon une copie au nom trop long, que le disque refuse.
pub(crate) fn nom_suivi_de(nom: &str, suite: &str) -> String {
    let garde = debut_qui_tient(nom, NOM_LE_PLUS_LONG.saturating_sub(suite.len()));
    format!("{}{suite}", garde.trim_end())
}

/// Nom du fichier temporaire : voisin de la destination, caché, et unique par processus et par
/// instant, pour que deux enregistrements concurrents ne se marchent pas dessus.
pub(super) fn temp_sibling(path: &Path) -> PathBuf {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let stem = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "projet.glucose".to_string());
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let suite = format!(".{}.{nanos}.tmp", std::process::id());
    let garde = debut_qui_tient(&stem, NOM_LE_PLUS_LONG - 1 - suite.len());
    parent.join(format!(".{garde}{suite}"))
}

/// Pousse le dossier parent jusqu'au disque, pour que le renommage lui-même survive à une
/// coupure. Seul un système POSIX permet d'ouvrir un dossier ; sous Windows, `MoveFileEx`
/// publie déjà l'entrée de répertoire de façon durable.
#[cfg(unix)]
fn sync_parent(path: &Path) -> std::io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    File::open(parent).and_then(|dir| pousser::tout(&dir))
}

#[cfg(not(unix))]
fn sync_parent(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

/// Écrit `bytes` à `path` sans jamais mettre en danger le contenu qui s'y trouve déjà.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> DesktopResult<()> {
    ecrire_d_un_bloc(path, bytes).map_err(|e| failed(path, e))
}

/// **Écrit `bytes` à la place d'un fichier qui n'est pas à Glucose**, sous la même loi, en lui laissant ses droits : un
/// script exécutable le reste (fiche 486).
pub fn remplacer_avec_ses_droits(
    path: &Path,
    bytes: &[u8],
    droits: std::fs::Permissions,
) -> std::io::Result<()> {
    poser_d_un_bloc(path, |temp| {
        fill(temp, bytes)?;
        std::fs::set_permissions(temp, droits)
    })
}

/// [`write_atomic`], qui rend l'erreur du système telle quelle : le scribe la traduit lui-même
/// (un document tenu par une autre fenêtre se dit autrement qu'un disque plein).
pub fn ecrire_d_un_bloc(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    poser_d_un_bloc(path, |temp| fill(temp, bytes))
}

/// **Écrit à `path` au fil de l'eau**, sous la même loi : `ecrire` reçoit le voisin et y écrit
/// ce qu'il veut, en autant de fois qu'il veut ; tout est poussé jusqu'au disque avant de
/// prendre la place de la destination. Un export en image s'écrit ainsi bande après bande, sans
/// tenir l'image entière (EXPORT-PNG-1) — et une erreur en chemin ne laisse rien.
pub fn ecrire_en_flux(
    path: &Path,
    ecrire: impl FnOnce(&mut std::io::BufWriter<File>) -> std::io::Result<()>,
) -> std::io::Result<()> {
    poser_d_un_bloc(path, |temp| {
        let mut sortie = std::io::BufWriter::new(File::create(temp)?);
        ecrire(&mut sortie)?;
        pousser::tout(&sortie.into_inner().map_err(|e| e.into_error())?)
    })
}

/// **Copie `source` à `path`** sous la même loi : la copie entière et poussée sur le disque
/// avant de prendre la place de ce qui s'y trouvait (« Enregistrer sous », SAUVER-1).
pub fn copier_d_un_bloc(source: &Path, path: &Path) -> std::io::Result<()> {
    poser_d_un_bloc(path, |temp| copier_et_pousser(source, temp))
}

/// La copie entière de `source` dans `temp`, poussée jusqu'au disque.
fn copier_et_pousser(source: &Path, temp: &Path) -> std::io::Result<()> {
    std::fs::copy(source, temp)?;
    // Pousser jusqu'au disque demande un droit d'écriture sous Windows.
    pousser::tout(&std::fs::OpenOptions::new().write(true).open(temp)?)
}

/// **Copie `source` sous le premier de ces `noms` qui soit libre, sans jamais écraser** (🐞 116) :
/// une seule copie, entière et poussée sur le disque, puis le premier nom qu'elle prend **d'un
/// seul geste** ([`renommer_sans_ecraser`]) ; un nom pris entre-temps passe au suivant. Rend le
/// nom pris. Les noms vivent dans le même dossier.
pub fn copier_sous_un_nom_libre(
    source: &Path,
    noms: impl IntoIterator<Item = PathBuf>,
) -> std::io::Result<PathBuf> {
    poser_sous_un_nom_libre(noms, |temp| copier_et_pousser(source, temp))
}

/// **Le même geste pour des octets d'où qu'ils viennent** : `remplir` écrit le voisin et le pousse sur le disque.
pub fn poser_sous_un_nom_libre(
    noms: impl IntoIterator<Item = PathBuf>,
    remplir: impl FnOnce(&Path) -> std::io::Result<()>,
) -> std::io::Result<PathBuf> {
    let mut noms = noms.into_iter();
    let pris = || std::io::Error::new(std::io::ErrorKind::AlreadyExists, "aucun nom libre");
    let mut nom = noms.next().ok_or_else(pris)?;
    let temp = temp_sibling(&nom);
    if let Err(err) = remplir(&temp) {
        discard(&temp);
        return Err(err);
    }
    loop {
        match renommer_sans_ecraser(&temp, &nom) {
            Ok(()) => return Ok(nom),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => match noms.next() {
                Some(suivant) => nom = suivant,
                None => {
                    discard(&temp);
                    return Err(pris());
                }
            },
            Err(e) => {
                discard(&temp);
                return Err(e);
            }
        }
    }
}

/// **Renomme `source` en `path`, sans jamais écraser ce qui s'y trouve** (DOCUMENTS-2) : un nom
/// pris est refusé **par le geste même** (`ErrorKind::AlreadyExists`), jamais regardé avant —
/// regarder puis renommer laissait un trou entre les deux (🐞 116, [`exclusif`]). Dans le même
/// dossier : le fichier ne passe par aucun état intermédiaire.
pub fn renommer_sans_ecraser(source: &Path, path: &Path) -> std::io::Result<()> {
    exclusif::renommer_exclusif(source, path)?;
    sync_parent(path)
}

/// **Deux dossiers échangent leur place**, d'un seul geste : aucun instant où l'un des deux noms manque.
#[cfg(target_os = "macos")]
pub fn echanger(a: &Path, b: &Path) -> std::io::Result<()> {
    exclusif::echanger(a, b)?;
    sync_parent(b)
}

/// Le renommage seul, pour la réserve d'`exclusif` (🐞 677) : elle s'efface si **lui** échoue, jamais après lui.
#[cfg(any(target_os = "android", all(test, unix)))]
fn prendre_sa_reserve(source: &Path, path: &Path) -> std::io::Result<()> {
    std::fs::rename(source, path)
}

/// **Le voisin, déjà écrit et poussé sur le disque, prend la place de `path`** (l'allègement,
/// fiche 331) : celui qui l'a écrit l'a aussi relu et comparé ; il ne reste qu'à renommer, puis
/// à pousser l'entrée du dossier.
pub(super) fn remplacer_par_le_voisin(voisin: &Path, path: &Path) -> std::io::Result<()> {
    std::fs::rename(voisin, path)?;
    sync_parent(path)
}

/// **Pose un programme** à `path` sous la même loi, **exécutable avant de prendre sa place** :
/// un AppImage que la mise à jour remplace n'est jamais, fût-ce un instant, un fichier qu'on ne
/// peut plus lancer (fiche 48).
#[cfg(unix)]
pub fn poser_un_programme_d_un_bloc(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    poser_d_un_bloc(path, |temp| {
        let mut file = File::create(temp)?;
        file.write_all(bytes)?;
        file.set_permissions(std::fs::Permissions::from_mode(0o755))?;
        pousser::tout(&file)
    })
}

/// **Pose un secret** à `path` sous la même loi, **lisible de son seul utilisateur dès sa
/// création** (0600 sous Unix ; sous Windows, le dossier de l'application l'est déjà) : une clé,
/// le code d'une salle — jamais, fût-ce un instant, un fichier que les autres comptes de la machine
/// pourraient lire, ni un secret à moitié écrit (fiche 131).
pub fn poser_un_secret_d_un_bloc(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    poser_d_un_bloc(path, |temp| {
        let mut file = ouvrir_en_prive(temp)?;
        file.write_all(bytes)?;
        pousser::tout(&file)
    })
}

#[cfg(unix)]
fn ouvrir_en_prive(temp: &Path) -> std::io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(temp)
}

#[cfg(not(unix))]
fn ouvrir_en_prive(temp: &Path) -> std::io::Result<File> {
    File::create(temp)
}

/// **Le seul endroit qui pose un fichier à la place d'un autre** (SAVE-1) : `remplir` écrit un
/// voisin et le pousse jusqu'au disque, puis le voisin prend la place, puis le dossier suit.
/// Un échec en chemin ne touche jamais la destination, et ne laisse pas de voisin.
pub fn poser_d_un_bloc(
    path: &Path,
    remplir: impl FnOnce(&Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let temp = temp_sibling(path);
    if let Err(err) = remplir(&temp) {
        discard(&temp);
        return Err(err);
    }
    if let Err(err) = tenu::patienter(path, || std::fs::rename(&temp, path)) {
        discard(&temp);
        return Err(err);
    }
    #[cfg(test)]
    if let Some(regarder) = A_L_INSTANT.get() {
        regarder(path);
    }
    sync_parent(path)
}

#[cfg(test)]
thread_local! {
    /// **Les épreuves seules : le fichier, à l'instant où il prend son nom** (🐞 117) — ce
    /// qu'un autre compte pourrait lire à ce moment-là, avant tout geste qui suivrait.
    pub(crate) static A_L_INSTANT: std::cell::Cell<Option<fn(&Path)>> =
        const { std::cell::Cell::new(None) };
}

/// Écrit le temporaire et le pousse jusqu'au disque.
fn fill(temp: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = File::create(temp)?;
    file.write_all(bytes)?;
    pousser::tout(&file)
}

/// Efface un temporaire abandonné. Un échec ici ne peut rien corriger et ne doit surtout pas
/// masquer l'erreur d'origine, qui est celle que l'utilisateur doit lire.
fn discard(temp: &Path) {
    if temp.exists() {
        match std::fs::remove_file(temp) {
            Ok(()) => {}
            Err(err) => crate::dire_erreur!(
                "[Glucose] temporaire d'enregistrement laissé sur le disque : {} ({err})",
                temp.display()
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chaque cas a SON dossier : `cargo test` les exécute en parallèle, et
    /// `test_write_atomic_leaves_no_temporary_behind` inspecte le dossier entier — il verrait
    /// sinon le temporaire d'un autre cas en cours d'écriture et échouerait au hasard.
    ///
    /// Et ce dossier part **vide** : une épreuve qui compte les voisins restés ne doit compter
    /// que les siens. Nettoyé seulement à la fin, un voisin laissé par une exécution tombée — un
    /// sabotage — la faisait tomber à toutes les suivantes, et un sabotage de plus passait pour
    /// vu alors qu'aucune épreuve ne l'avait vu.
    fn scratch(case: &str, name: &str) -> PathBuf {
        let racine = crate::epreuve::le_sien();
        let premier = case.split('/').next().unwrap_or(case);
        let _ = std::fs::remove_dir_all(racine.join(premier));
        let dir = racine.join(case);
        std::fs::create_dir_all(&dir).expect("le dossier temporaire du système doit être créable");
        dir.join(name)
    }

    #[test]
    fn test_write_atomic_creates_then_replaces() {
        let path = scratch("remplacement", "remplacement.glucose");
        write_atomic(&path, b"premiere version").expect("premiere ecriture");
        assert_eq!(
            std::fs::read(&path).expect("relecture"),
            b"premiere version"
        );

        write_atomic(&path, b"seconde").expect("seconde ecriture");
        assert_eq!(std::fs::read(&path).expect("relecture"), b"seconde");

        std::fs::remove_file(&path).expect("nettoyage");
    }

    /// Fiche 09 § 3.3 — « si l'écriture échoue, le fichier original n'est jamais corrompu ».
    ///
    /// On fait échouer le remplacement de façon déterministe : la destination est un
    /// **dossier** non vide, qu'aucun `rename` ne peut écraser. Le temporaire a été écrit en
    /// entier ; l'échec survient à la dernière étape, celle qui touche la destination. Elle
    /// doit ressortir intacte, et le temporaire ne doit pas rester.
    ///
    /// Ce test remplace `test_a_failed_write_preserves_the_previous_file`, qui écrivait un
    /// fichier A, faisait échouer une écriture vers un chemin B *différent*, et constatait
    /// que A n'avait pas bougé — ce qui ne disait rien de SAVE-1.
    #[test]
    fn test_a_failed_replacement_leaves_the_destination_untouched() {
        let inside = scratch("remplacement-rate/destination", "temoin.txt");
        std::fs::write(&inside, b"contenu d'hier").expect("temoin");
        let destination = inside
            .parent()
            .expect("le dossier destination")
            .to_path_buf();

        let err = write_atomic(&destination, b"nouveau contenu")
            .expect_err("un dossier ne se remplace pas");
        assert!(matches!(err, DesktopError::SaveFailed { .. }), "{err:?}");
        assert!(
            err.to_string().contains("intact"),
            "le message le dit : {err}"
        );

        assert!(
            destination.is_dir(),
            "la destination est toujours le dossier d'hier"
        );
        assert_eq!(
            std::fs::read(&inside).expect("relecture"),
            b"contenu d'hier"
        );
        let leftovers: Vec<String> = std::fs::read_dir(destination.parent().expect("parent"))
            .expect("lecture du dossier")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "temporaires restants : {leftovers:?}");

        std::fs::remove_dir_all(destination.parent().expect("parent")).expect("nettoyage");
    }

    /// **Écrire au fil de l'eau ne touche la destination qu'entier** (EXPORT-PNG-1) : une
    /// erreur au milieu de l'écriture — la moitié d'une image déjà écrite — laisse l'ancien
    /// fichier tel quel, et aucun voisin. Écrire directement dans la destination aurait laissé
    /// la moitié de la nouvelle.
    #[test]
    fn test_ecrire_en_flux_ne_pose_rien_a_moitie() {
        let path = scratch("flux", "image.png");
        write_atomic(&path, b"l'image d'hier").expect("une image d'hier");
        let echec = ecrire_en_flux(&path, |sortie| {
            sortie.write_all(b"la moitie d'une image")?;
            sortie.flush()?;
            Err(std::io::Error::other("le rendu a echoue en chemin"))
        });
        assert!(echec.is_err());
        assert_eq!(std::fs::read(&path).expect("relu"), b"l'image d'hier");
        let voisins = std::fs::read_dir(path.parent().expect("un dossier"))
            .expect("lisible")
            .count();
        assert_eq!(voisins, 1, "aucun voisin ne reste");

        ecrire_en_flux(&path, |sortie| {
            sortie.write_all(b"l'image ")?;
            sortie.write_all(b"d'aujourd'hui")
        })
        .expect("une image entiere");
        assert_eq!(
            std::fs::read(&path).expect("relu"),
            b"l'image d'aujourd'hui"
        );
    }

    #[test]
    fn test_write_atomic_leaves_no_temporary_behind() {
        let path = scratch("sans-residu", "sans-residu.glucose");
        write_atomic(&path, b"contenu").expect("ecriture");

        let parent = path.parent().expect("le fichier a un dossier parent");
        let leftovers: Vec<String> = std::fs::read_dir(parent)
            .expect("lecture du dossier")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "temporaires restants : {leftovers:?}");

        std::fs::remove_file(&path).expect("nettoyage");
    }

    /// **Un programme posé est exécutable, et remplace l'ancien d'un bloc** — l'AppImage que la
    /// mise à jour remplace (fiche 48).
    #[cfg(unix)]
    #[test]
    fn test_un_programme_se_pose_executable() {
        use std::os::unix::fs::PermissionsExt;
        let path = scratch("programme", "Glucose.AppImage");
        std::fs::write(&path, b"ancien").expect("l'ancien");
        poser_un_programme_d_un_bloc(&path, b"nouveau").expect("pose");
        assert_eq!(std::fs::read(&path).expect("relecture"), b"nouveau");
        let mode = std::fs::metadata(&path)
            .expect("ses droits")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o755, "exécutable : {mode:o}");
    }

    #[test]
    fn test_temp_sibling_stays_in_the_destination_directory() {
        let path = scratch("voisin", "voisin.glucose");
        let temp = temp_sibling(&path);
        assert_eq!(
            temp.parent(),
            path.parent(),
            "le temporaire a change de volume"
        );
        assert!(
            temp.to_string_lossy().ends_with(".tmp"),
            "le temporaire doit etre reconnaissable : {}",
            temp.display()
        );
    }
}
