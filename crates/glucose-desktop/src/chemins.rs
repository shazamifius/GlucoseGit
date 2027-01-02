//! **Où Glucose écrit ce qui dure** (fiche 322, pas 3) : le dossier d'une application qui n'est pas
//! le vrai lancement, et le nom de chaque fichier et de chaque dossier que le disque
//! ([`crate::persist::disque::Disque::habiter`]) y tient. Un module de base : il ne nomme aucun autre
//! module de Glucose. Le disque le lit sans remonter à l'application, et chaque module qui lit son
//! fichier (le thème, les presets, la disposition, les raccourcis, la porte publique, le canevas
//! partagé) prend son nom ici : il n'est écrit qu'une fois.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// **Le dossier d'une application qui n'est pas le vrai lancement** : un dossier temporaire
/// qui n'appartient à personne. `main.rs` seul ouvre l'application sur celui de l'utilisateur
/// ([`crate::app::GlucoseApp::habiter`]). Une épreuve a le sien : toutes écrivaient dans le même (fiche 626).
pub fn dossier_hors_lancement() -> PathBuf {
    // Court : la prise de l'attention y vit, et un Mac refuse un chemin de prise de plus de 103 octets.
    #[cfg(test)]
    let (ici, nom) = (crate::epreuve::le_sien(), "hors");
    #[cfg(not(test))]
    let (ici, nom) = (std::env::temp_dir(), "glucose-hors-lancement");
    ici.join(nom)
}

/// **Le dossier où l'application garde ce qui est à cette machine** : ce qu'elle en a appris, et ses verrous.
///
/// Pur : les variables d'environnement lui sont données, pour que le choix se teste sans
/// toucher à celles du processus — `cargo test` lance seize fils à la fois, et une variable
/// modifiée par l'un se lit dans tous les autres.
///
/// Dans l'ordre : le dossier local des applications de Windows, le dossier d'état que la
/// norme XDG prévoit sous Linux, le dossier personnel, et en dernier recours le répertoire
/// temporaire — où ce qu'il porte peut s'effacer.
pub fn dossier_depuis(
    appdata_local: Option<PathBuf>,
    etat_xdg: Option<PathBuf>,
    personnel: Option<PathBuf>,
    temporaire: PathBuf,
) -> PathBuf {
    appdata_local
        .map(|d| d.join("Glucose"))
        .or_else(|| etat_xdg.map(|d| d.join("glucose")))
        .or_else(|| personnel.map(|d| d.join(".local").join("state").join("glucose")))
        .unwrap_or_else(|| temporaire.join("glucose"))
}

/// Le dossier que le système a donné à l'application, là où l'environnement ne le dit pas ([`habiter`]).
static DONNE: OnceLock<PathBuf> = OnceLock::new();

/// **Android donne le sien à l'application**, et n'en dit rien dans l'environnement : tous les réglages allaient dans son cache,
/// qu'il vide quand la place manque (735). Ce qu'une version d'avant y a laissé revient avec eux.
pub fn habiter(dossier: &Path) {
    for e in rapatrier(&dossier_d_etat(), dossier) {
        crate::dire!("[Glucose] un réglage reste dans le cache : {e}");
    }
    let _ = DONNE.set(dossier.to_path_buf());
}

/// Les fichiers d'`avant` viennent `ici`, et n'y laissent rien : un réglage qu'on éteint plus tard en effaçant son fichier reviendrait,
/// et une clé d'IA resterait en double (🐞 615). Là des deux côtés, **le dernier écrit gagne** : qui revient un jour à une version
/// d'avant y règle encore. Les dossiers restent : les verrous, la porte et les vues des IA se refont à chaque lancement. Rend ce qui
/// n'a pas pu venir, et se retentera.
fn rapatrier(avant: &Path, ici: &Path) -> Vec<std::io::Error> {
    let Ok(restes) = std::fs::read_dir(avant) else {
        return Vec::new();
    };
    let venir = |reste: std::fs::DirEntry| {
        let place = ici.join(reste.file_name());
        if !reste.file_type()?.is_file() || place.is_dir() {
            return Ok(());
        }
        if !place.try_exists()? || ecrit_le(&reste.path())? > ecrit_le(&place)? {
            std::fs::create_dir_all(ici)?;
            crate::persist::atomic::copier_d_un_bloc(&reste.path(), &place)?;
        }
        std::fs::remove_file(reste.path())
    };
    (restes.flatten()).filter_map(|r| venir(r).err()).collect()
}

fn ecrit_le(fichier: &Path) -> std::io::Result<std::time::SystemTime> {
    std::fs::metadata(fichier)?.modified()
}

/// Le dossier de l'application sur cette machine.
pub fn dossier_d_etat() -> PathBuf {
    if let Some(donne) = DONNE.get() {
        return donne.clone();
    }
    let var = |nom: &str| std::env::var_os(nom).map(PathBuf::from);
    dossier_depuis(
        var("LOCALAPPDATA"),
        var("XDG_STATE_HOME"),
        var("HOME"),
        std::env::temp_dir(),
    )
}

/// **Le dossier de ce qui ne dure pas** — une copie, le relevé d'une session : le cache de l'utilisateur sous Linux, son
/// dossier temporaire ailleurs. Une épreuve n'écrit pas dans son cache.
pub fn dossier_passager() -> PathBuf {
    #[cfg(target_os = "linux")]
    if !cfg!(test) {
        let xdg = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from);
        if let Some(cache) = cache_du_compte(xdg, std::env::home_dir()) {
            return cache;
        }
    }
    std::env::temp_dir()
}

/// Le cache de Glucose dans ce compte : `$XDG_CACHE_HOME`, que la norme XDG ignore s'il n'est pas absolu, sinon `~/.cache`.
#[cfg(target_os = "linux")]
pub(crate) fn cache_du_compte(xdg: Option<PathBuf>, personnel: Option<PathBuf>) -> Option<PathBuf> {
    let entier = |d: &PathBuf| d.is_absolute();
    let cache = xdg.filter(entier);
    let cache = cache.or_else(|| Some(personnel.filter(entier)?.join(".cache")));
    cache.map(|d| d.join("glucose"))
}

/// **Là où Glucose range de lui-même un travail sans nom** : `Glucose`, tout droit dans le dossier personnel (fiche 743). Pas dans
/// Documents, que OneDrive et iCloud envoient souvent ailleurs : ce que personne n'a nommé reste sur l'appareil. Aucun au téléphone,
/// où une application n'a que son dossier.
pub fn dossier_des_documents(personnel: Option<PathBuf>) -> Option<PathBuf> {
    let personnel = personnel.filter(|d| d.is_absolute() && !cfg!(target_os = "android"));
    personnel.map(|d| d.join("Glucose"))
}

/// Le nom d'un document qui n'a pas encore de fichier : celui du lancement, et celui de `Ctrl+N`.
pub const NOM_D_UN_DOCUMENT_NEUF: &str = "Glucose Native";

/// Les brouillons, et les textes en cours de frappe.
pub const BROUILLONS: &str = "brouillons";
/// Les documents du téléphone (DOCUMENTS-1) : là où un travail sans nom se range d'office.
pub const DOCUMENTS: &str = "documents";
/// Le seul dossier que la feuille de partage offre (PARTAGE-2) : `fichiers_partages.xml` le nomme
/// sous Android, et rien d'autre de ce dossier n'est atteignable.
pub const PARTAGES: &str = "partages";
/// Ses raccourcis, posés sur ceux de Glucose (P4, fiche 74).
pub const RACCOURCIS: &str = "raccourcis.txt";
/// Son thème, posé sur celui de Glucose (THEME-1, fiche 218).
pub const THEME: &str = "theme.txt";
/// Sa disposition des tiroirs (DISPOSITION-1, fiche 219).
pub const DISPOSITION: &str = "disposition.txt";
/// Le fichier qui nomme le preset choisi (PRESET-2).
pub const PRESET: &str = "preset.txt";
/// Le dossier de ses presets : un sous-dossier par preset.
pub const PRESETS: &str = "presets";
/// La porte aux IA publiques (fiche 116) : son secret, si elle est ouverte, qui l'a.
pub const PORTE_PUBLIQUE: &str = "porte-publique.json";
/// Son nom et sa couleur dans un canevas partagé (fiche 117).
pub const IDENTITE: &str = "identite.txt";
/// La marque de cet appareil (PARTAGE-4) : elle dit quels rideaux il a ouverts.
pub const APPAREIL: &str = "appareil.txt";
/// Les canevas partagés retenus d'un lancement à l'autre (PARTAGE-SURVIT, fiche 131).
pub const CANEVAS: &str = "canevas-partages.json";
/// Les copies des lettres des canevas partagés, chacune nommée par sa salle.
pub const LETTRES: &str = "lettres";
/// Les accès donnés aux IA des canevas partagés (REGISTRE-1), un fichier scellé par salle.
pub const REGISTRES: &str = "registres";
/// Ce que chaque dossier miroir a vu (DISQUE-2, fiche 164 § 9) : un fichier par miroir.
pub const MIROIRS: &str = "miroirs";
/// Les dossiers du disque que cet appareil a posés, chacun avec le tableau qui le montre.
pub const DOSSIERS_POSES: &str = "dossiers-poses.txt";
/// Les scripts que cet appareil a posés, chacun avec sa carte et son fichier (fiche 486).
pub const SCRIPTS_POSES: &str = "scripts-poses.txt";
/// L'accord donné pour écrire dans chacun de ces fichiers (fiche 486).
pub const ACCORDS_DES_SCRIPTS: &str = "accords-des-scripts";
/// Ce qu'un fichier contenait avant que Glucose y écrive : rien ne s'en efface (fiche 486).
pub const ANCIENS_FICHIERS: &str = "anciens-fichiers";
/// Les vidéos que cet appareil a posées à côté (fiche 239).
pub const VIDEOS_POSEES: &str = "videos-posees.txt";
/// Où arrivent les vidéos d'un autre appareil (fiche 239), chacune nommée par
/// [`nom_d_une_video_recue`].
pub const VIDEOS_RECUES: &str = "videos-recues";
/// Qui frappe à la porte de ce document (🐞 56, fiche 289) : le guet des autres fenêtres.
pub const ATTENTION: &str = "attention";
/// Le tour de celui qui se lance (🐞 493).
pub const LANCEMENT: &str = "lancement.verrou";
/// Les documents épinglés en tête de la liste (RECENTS-3).
pub const EPINGLES: &str = "documents-epingles.txt";
/// Les vignettes de cette liste (RECENTS-3), chacune nommée par [`nom_d_une_vignette`].
pub const VIGNETTES: &str = "vignettes";
/// Ce qu'il a lu de chaque document, sur cet appareil et nulle part ailleurs (LU-1), nommé par [`nom_des_lus`].
pub const LUS: &str = "lus";
/// Les autres appareils que la personne a reconnus pour siens.
pub const MOI: &str = "mes-appareils.txt";

/// L'empreinte d'un chemin : FNV-1a, qui ne change jamais d'une exécution à l'autre.
fn empreinte(cle: &str) -> u64 {
    cle.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// **Le dossier des copies de lettres, là où le système peut tout jeter** : celui de Glucose dans le cache, un par dossier de
/// l'application, pour qu'un Glucose d'essai ne balaie jamais les copies du vrai. Pur : les variables lui sont données.
pub fn lettres_dans_le_cache(
    dossier: &Path,
    appdata_local: Option<PathBuf>,
    cache_xdg: Option<PathBuf>,
    personnel: Option<PathBuf>,
) -> PathBuf {
    let cache = if cfg!(target_os = "android") {
        // `files`, d'où part celui de Glucose, a `cache` pour voisin.
        dossier.ancestors().nth(2).map(|d| d.join("cache"))
    } else if cfg!(target_os = "macos") {
        personnel.map(|d| d.join("Library").join("Caches").join("Glucose"))
    } else {
        (appdata_local.map(|d| d.join("Glucose").join("cache")))
            .or_else(|| cache_xdg.map(|d| d.join("glucose")))
            .or_else(|| personnel.map(|d| d.join(".cache").join("glucose")))
    };
    let le_sien = format!("{LETTRES}-{:016x}", empreinte(&dossier.to_string_lossy()));
    cache.map_or_else(|| dossier.join(LETTRES), |c| c.join(le_sien))
}

/// **Le nom de fichier d'une vidéo reçue**, pour une clé (un chemin d'un autre appareil) : la
/// reprise dépend de ce qu'il ne change jamais.
pub fn nom_d_une_video_recue(cle: &str) -> String {
    format!("{:016x}.video", empreinte(cle))
}

/// **Le nom de fichier d'une vignette**, pour le chemin de son document.
pub fn nom_d_une_vignette(document: &str) -> String {
    format!("{:016x}.png", empreinte(document))
}

/// **Le nom de fichier de ce qui est lu d'un document**, pour son chemin : une empreinte, qui ne dit rien de lui.
pub fn nom_des_lus(document: &str) -> String {
    format!("{:016x}.txt", empreinte(document))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Les réglages quittent le cache d'Android** : ce qui n'a pas encore sa place y vient, ce qui en a une ne bouge pas.
    #[test]
    fn reglages_735_rien_ne_se_perd_en_quittant_le_cache() {
        let d = crate::epreuve::Dossier::nouveau("reglages-735");
        let (cache, ici) = (d.join("cache"), d.join("files/glucose"));
        assert!(rapatrier(&cache, &ici).is_empty());
        assert!(!ici.exists(), "rien à rapporter : rien ne naît");
        std::fs::create_dir_all(cache.join("verrous")).unwrap();
        std::fs::create_dir_all(&ici).unwrap();
        let ecrire = |p: PathBuf, mot: &str| std::fs::write(p, mot).unwrap();
        let lire = |p: PathBuf| std::fs::read_to_string(p).ok();
        ecrire(cache.join("interface"), "neuve");
        assert!(rapatrier(&cache, &ici).is_empty(), "rien ne se plaint");
        assert_eq!(lire(ici.join("interface")).as_deref(), Some("neuve"));
        assert_eq!(lire(cache.join("interface")), None, "partie du cache");
        assert!(!ici.join("verrous").exists(), "un verrou ne voyage pas");
    }

    /// Jamais dans Documents, et jamais un chemin qui dépend d'où l'on lance Glucose.
    #[test]
    fn nom_743_ce_que_glucose_range_est_dans_le_dossier_personnel() {
        let moi = std::env::temp_dir().join("moi");
        let range = dossier_des_documents(Some(moi.clone()));
        let au_bureau = !cfg!(target_os = "android");
        assert_eq!(range, au_bureau.then(|| moi.join("Glucose")));
        assert_eq!(dossier_des_documents(Some("relatif".into())), None);
        assert_eq!(dossier_des_documents(None), None);
    }

    /// 🐞 615 — ce qui reste dans le cache y dormait pour toujours : la clé d'une IA en double, et un réglage éteint en effaçant son
    /// fichier, rallumé au lancement suivant. De deux versions, la dernière écrite gagne.
    #[test]
    fn reglages_615_le_cache_ne_garde_rien_et_le_dernier_ecrit_gagne() {
        let d = crate::epreuve::Dossier::nouveau("reglages-615");
        let (cache, ici) = (d.join("cache"), d.join("files/glucose"));
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::create_dir_all(&ici).unwrap();
        let depart = std::time::SystemTime::now();
        let ecrire = |p: PathBuf, mot: &str, heures: u64| {
            std::fs::write(&p, mot).unwrap();
            let f = std::fs::OpenOptions::new().write(true).open(p).unwrap();
            let age = std::time::Duration::from_secs(heures * 3600);
            f.set_modified(depart - age).unwrap();
        };
        let lire = |p: PathBuf| std::fs::read_to_string(p).ok();
        ecrire(cache.join("minicarte"), "d'avant", 9);
        ecrire(ici.join("minicarte"), "la sienne", 2);
        ecrire(cache.join("ia-cles.json"), "changée à la 56", 1);
        ecrire(ici.join("ia-cles.json"), "d'avant", 5);
        ecrire(cache.join("lumiere"), "pareil", 3);
        ecrire(ici.join("lumiere"), "déjà là", 3);
        assert!(rapatrier(&cache, &ici).is_empty(), "rien ne se plaint");
        for (nom, mot) in [
            ("minicarte", "la sienne"),
            ("ia-cles.json", "changée à la 56"),
            ("lumiere", "déjà là"),
        ] {
            assert_eq!(lire(ici.join(nom)).as_deref(), Some(mot), "{nom}");
            assert_eq!(lire(cache.join(nom)), None, "{nom} : rien en double");
        }
        std::fs::remove_file(ici.join("minicarte")).unwrap();
        assert!(rapatrier(&cache, &ici).is_empty());
        assert_eq!(lire(ici.join("minicarte")), None, "éteint, il le reste");
    }

    #[test]
    fn test_le_dossier_suit_la_plateforme_puis_se_replie() {
        let t = PathBuf::from("T");
        assert_eq!(
            dossier_depuis(
                Some("L".into()),
                Some("X".into()),
                Some("H".into()),
                t.clone()
            ),
            PathBuf::from("L").join("Glucose")
        );
        assert_eq!(
            dossier_depuis(None, Some("X".into()), Some("H".into()), t.clone()),
            PathBuf::from("X").join("glucose")
        );
        assert_eq!(
            dossier_depuis(None, None, Some("H".into()), t.clone()),
            PathBuf::from("H")
                .join(".local")
                .join("state")
                .join("glucose")
        );
        assert_eq!(
            dossier_depuis(None, None, None, t.clone()),
            t.join("glucose")
        );
    }
}
