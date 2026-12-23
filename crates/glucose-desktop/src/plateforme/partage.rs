//! **Ce que les autres applications partagent vers Glucose** (PARTAGE-1, fiche 56).
//!
//! # Le chemin
//!
//! Sous Android, « Partager » depuis la galerie, un navigateur, Pinterest ou Instagram lance
//! Glucose avec une intention : des **fichiers** (`EXTRA_STREAM`, des adresses `content://`
//! qu'on n'ouvre que par le système) ou un **texte** (`EXTRA_TEXT`, le plus souvent le lien
//! d'une épingle). L'activité Java ne fait que ce que seul Java peut faire — ouvrir ces
//! fichiers — et confie à Rust un descripteur par fichier ; tout le reste est ici.
//!
//! Un partage devient une [`Moisson`], et suit **le chemin d'un dépôt** : des images posées en
//! un geste, des adresses que le rapatriement va chercher ([`super::rapatrier`]) — l'image
//! entière d'une épingle, exactement comme un glisser depuis Pinterest sur un bureau —, ou **un
//! texte, posé tel quel** (PARTAGE-3, fiche 512). Rien d'un texte ne s'ouvre ni ne s'exécute.
//!
//! # La boîte aux lettres
//!
//! Le partage arrive sur un fil de Java, **quand il veut** : avant même que la fenêtre existe,
//! quand le partage lance Glucose. Il attend alors dans la boîte, et le pont de la fenêtre le
//! relève en se branchant. Une fois branché, il part aussitôt, et réveille la boucle.
//!
//! # Ce qui décide est pur
//!
//! [`lire`], [`adresses`] et [`router`] ne touchent ni Android ni le réseau : ils s'éprouvent
//! sur n'importe quelle machine.

use super::moisson::{lien_markdown, Depot, Moisson, Recu, OCTETS_MAX};
use super::{rapatrier, sources, telechargements, Reveil};
use crate::renderer::video::signature;
use crate::ui::choix_de_page::Mots;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, PoisonError};

/// Le nom d'un fichier partagé dont on ne sait pas le nom. Celui que le système donne ne dit
/// jamais ce que sont ses octets — leur en-tête le dit ; il ne sert qu'à nommer la copie d'une
/// vidéo (RECU-2).
const NOM: &str = "partage";

/// Ce que dit un partage vide.
pub const RIEN: &str = "Ce partage est vide : ni image, ni lien, ni texte";

/// **Un partage**, tel que la frontière le confie.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Partage {
    /// Les fichiers lus, dans l'ordre du partage.
    pub recus: Vec<Recu>,
    /// **Les fichiers copiés sur le disque** sans passer par la mémoire : une vidéo
    /// (VIDEO-ANDROID-2), qui pèse souvent plus que la borne d'un fichier lu.
    pub chemins: Vec<PathBuf>,
    /// Les fichiers que le système n'a pas laissé ouvrir, ou qui dépassaient la borne : ils se
    /// comptent dans le compte-rendu, au lieu de disparaître.
    pub illisibles: usize,
    /// Le texte partagé, s'il y en a un.
    pub texte: Option<String>,
    /// **Où le poser**, en pixels de la fenêtre : le point d'un collage (fiche 171) ; un partage
    /// venu d'une autre application n'en a pas, et se pose au centre.
    pub ou: Option<(f64, f64)>,
}

/// **Ce qu'un fichier partagé devient.**
#[derive(Debug, PartialEq)]
pub enum Lu {
    /// Ses octets, en mémoire : une image s'y scelle sans laisser de fichier.
    Octets(Recu),
    /// Le fichier où il a été copié : une vidéo.
    Fichier(PathBuf),
}

/// **Lit un fichier partagé** : à partir de `debut`, `longueur` octets quand le système les
/// dit. Rien si la lecture échoue, si le fichier est vide ou trop gros.
///
/// Le début et la longueur sont ceux de l'`AssetFileDescriptor` d'Android : un fournisseur
/// peut ne donner qu'un **morceau** d'un fichier, et lire du début lirait autre chose.
///
/// **Une vidéo se copie dans `dossier`**, de son descripteur au disque, sans jamais tenir en
/// mémoire ni connaître de borne (VIDEO-ANDROID-2) : une minute filmée en 4K dépasse les
/// [`OCTETS_MAX`] d'un fichier lu. Ses premiers octets le disent, jamais un nom ; le reste —
/// une image, que le document scelle depuis la mémoire — se lit, jusqu'à la borne. `nom` est
/// celui qu'il portait chez l'application qui le partage, s'il est connu.
pub fn lire(
    mut fichier: impl Read + Seek,
    (debut, longueur): (u64, Option<u64>),
    dossier: Option<&Path>,
    nom: Option<&str>,
) -> Option<Lu> {
    if debut > 0 {
        fichier.seek(SeekFrom::Start(debut)).ok()?;
    }
    let mut fichier = fichier.take(longueur.unwrap_or(u64::MAX));
    let mut octets = Vec::new();
    (&mut fichier)
        .take(signature::LONGUEUR as u64)
        .read_to_end(&mut octets)
        .ok()?;
    if let (Some(dossier), Some(extension)) = (dossier, signature::extension(&octets)) {
        let copier = |sortie: &mut std::io::BufWriter<std::fs::File>| {
            sortie.write_all(&octets)?;
            std::io::copy(&mut fichier, sortie).map(drop)
        };
        let nom = nom_de_la_copie(nom, extension);
        return telechargements::poser_en_flux(dossier, &nom, copier).map(Lu::Fichier);
    }
    let reste = (OCTETS_MAX as u64 + 1).saturating_sub(octets.len() as u64);
    fichier.take(reste).read_to_end(&mut octets).ok()?;
    if octets.len() > OCTETS_MAX {
        return None;
    }
    // Un fichier de texte garde son nom : c'est lui qui le fait lire, comme au dépôt.
    let lisible = nom.filter(|n| glucose_core::file_kind::readable(n).is_some());
    Recu::nouveau(lisible.unwrap_or(NOM), octets).map(Lu::Octets)
}

/// **Le nom de la copie d'une vidéo reçue** : celui qu'elle portait chez l'application qui la
/// partage (`DISPLAY_NAME`, RECU-2), assaini comme tout nom reçu, sans son extension ni point de
/// tête (un fichier caché) ; puis celle de sa signature — enregistrée ailleurs, elle dit ce qu'elle
/// est. Sans nom, « partage ». Le tout tient dans les 255 octets d'un nom de fichier, la place
/// d'un rang de [`telechargements::poser_en_flux`] (« (12) ») comprise.
fn nom_de_la_copie(nom: Option<&str>, extension: &str) -> String {
    const OCTETS_D_UN_NOM: usize = 255;
    let place = OCTETS_D_UN_NOM - " (99999).".len() - extension.len();
    let sur = (nom.map(str::trim).filter(|n| !n.is_empty())).map(super::moisson::nom_sur);
    let souche = sur
        .as_deref()
        .and_then(|n| Path::new(n).file_stem()?.to_str());
    let souche = souche.unwrap_or("").trim_start_matches('.').trim();
    let mut fin = souche.len().min(place);
    while !souche.is_char_boundary(fin) {
        fin -= 1;
    }
    let souche = match souche[..fin].trim_end() {
        "" => NOM,
        souche => souche,
    };
    format!("{souche}.{extension}")
}

impl Partage {
    /// **Ajoute un fichier ouvert** (son descripteur, son début, sa longueur) et le nom qu'il
    /// portait — ou le compte illisible, que le système ne l'ait pas laissé ouvrir ou qu'il ne se
    /// lise pas. Une vidéo se copie dans le dossier de l'application
    /// ([`telechargements::de_l_application`]).
    pub fn ajouter(
        &mut self,
        ouvert: Option<(impl Read + Seek, u64, Option<u64>)>,
        nom: Option<&str>,
    ) {
        let dossier = telechargements::de_l_application();
        self.ajouter_dans(ouvert, nom, dossier.as_deref());
    }

    /// [`Partage::ajouter`], une vidéo copiée dans ce dossier.
    pub(crate) fn ajouter_dans(
        &mut self,
        ouvert: Option<(impl Read + Seek, u64, Option<u64>)>,
        nom: Option<&str>,
        dossier: Option<&Path>,
    ) {
        let lu = ouvert.and_then(|(f, debut, longueur)| lire(f, (debut, longueur), dossier, nom));
        match lu {
            Some(Lu::Octets(recu)) => self.recus.push(recu),
            Some(Lu::Fichier(chemin)) => self.chemins.push(chemin),
            None => self.illisibles += 1,
        }
    }
}

/// **Les adresses web d'un texte partagé**, dans l'ordre, sans doublon.
///
/// Pinterest partage `https://pin.it/…` seul, d'autres l'entourent d'une phrase ou de
/// ponctuation : un mot est une adresse si, débarrassé de ce qui l'entoure, [`sources::decouper`]
/// l'accepte — `http` ou `https`, rien d'autre.
pub fn adresses(texte: &str) -> Vec<String> {
    let mut trouvees: Vec<String> = Vec::new();
    for mot in texte.split_whitespace().filter_map(adresse_d_un_mot) {
        if !trouvees.iter().any(|a| a == mot) {
            trouvees.push(mot.to_string());
        }
    }
    trouvees
}

/// L'adresse que porte ce mot, débarrassée de ce qui l'entoure.
fn adresse_d_un_mot(mot: &str) -> Option<&str> {
    let mot = mot.trim_matches(|c: char| "<>()[]{}\"'«»,;!?".contains(c));
    let mot = mot.trim_end_matches('.');
    sources::decouper(mot).map(|_| mot)
}

/// **La partie d'une adresse qui désigne une phrase de la page** (« text fragment ») : un
/// navigateur l'ajoute quand on partage un passage choisi.
const PASSAGE: &str = "#:~:text=";

/// **Le texte tel qu'il se pose** (PARTAGE-3) : ses mots, ses lignes, et ses adresses cliquables
/// — une adresse nue ne se suit pas ([`crate::interactions::links::url_at`]). Une adresse qui
/// désigne le passage choisi le garde pour cible, sans le montrer : il est déjà écrit au-dessus.
fn a_poser(texte: &str) -> String {
    let mut pose = String::with_capacity(texte.len());
    for bout in texte.trim().split_inclusive(char::is_whitespace) {
        let mot = bout.trim_end();
        let Some(adresse) = adresse_d_un_mot(mot) else {
            pose.push_str(bout);
            continue;
        };
        let (avant, apres) = mot.split_once(adresse).unwrap_or(("", ""));
        let lien = lien_markdown(adresse);
        let page = adresse.split(PASSAGE).next().unwrap_or(adresse);
        let lien = lien.replacen(adresse, page, 1);
        pose.extend([avant, &lien, apres, &bout[mot.len()..]]);
    }
    pose
}

/// **Un titre et sa page** : une seule ligne, dont l'adresse est le dernier mot — ce que donnent
/// une vidéo, un article, une épingle. Son image vient aussi. Un passage choisi dans une page, une
/// note qui cite des adresses n'en demandent pas.
fn annonce_une_page(texte: &str, liens: &[String]) -> bool {
    let texte = texte.trim();
    let dernier = texte.split_whitespace().next_back();
    let au_bout = dernier.and_then(adresse_d_un_mot);
    matches!(liens, [une] if au_bout == Some(une) && !une.contains(PASSAGE))
        && !texte.contains('\n')
}

/// **Où va un partage.**
#[derive(Debug, PartialEq)]
pub enum Route {
    /// Ce qu'il porte se pose tel quel.
    Poser(Moisson),
    /// Une seule adresse, et les mots qui l'annoncent : elle se pose comme si on la collait (fiche 523).
    Adresse(String, Option<Mots>, Option<(f64, f64)>),
    /// Ses adresses partent chercher leur image ; la moisson est le repli, les liens.
    Rapatrier(Vec<String>, Moisson),
}

/// **Décide d'un partage** : des images se posent — le texte qui les accompagne n'est qu'une
/// légende ; une adresse se pose comme si on la collait, plusieurs vont chercher leur image ; un texte se pose, avec l'image de sa
/// page s'il ne fait que l'annoncer ; sans rien, il le dit.
pub fn router(partage: Partage) -> Route {
    let Partage {
        recus,
        chemins,
        illisibles,
        texte,
        ou,
    } = partage;
    let liens = texte.as_deref().map(adresses).unwrap_or_default();
    let porte = !recus.is_empty() || !chemins.is_empty();
    // Des mots, en plus des adresses : ils se gardent.
    let mots = texte.filter(|t| (t.split_whitespace()).any(|m| adresse_d_un_mot(m).is_none()));
    let seul = (mots.as_deref()).is_some_and(|t| !annonce_une_page(t, &liens));
    if porte || liens.is_empty() || seul {
        let texte = mots.filter(|_| !porte).map(|t| a_poser(&t));
        let rien = !porte && illisibles == 0 && texte.is_none();
        return Route::Poser(Moisson {
            chemins,
            recus,
            illisibles,
            echec: rien.then(|| RIEN.to_string()),
            texte,
            ou,
            ..Moisson::default()
        });
    }
    if let ([une], 0) = (liens.as_slice(), illisibles) {
        let mots = mots.map(|t| Mots {
            poses: a_poser(&t),
            seuls: t.replace(une.as_str(), "").trim().to_string(),
        });
        return Route::Adresse(une.clone(), mots, ou);
    }
    // Le texte porte déjà son lien : pas une seconde carte, s'il se pose seul.
    let repli = Moisson {
        liens: match mots {
            Some(_) => Vec::new(),
            None => liens.clone(),
        },
        texte: mots.map(|t| a_poser(&t)),
        illisibles,
        ou,
        ..Moisson::default()
    };
    Route::Rapatrier(liens, repli)
}

/// La boîte aux lettres : les partages arrivés avant la fenêtre, et le pont de celle-ci.
struct Boite {
    attente: Vec<Partage>,
    pont: Option<(Sender<Depot>, Reveil)>,
}

static BOITE: Mutex<Boite> = Mutex::new(Boite {
    attente: Vec::new(),
    pont: None,
});

/// **Reçoit un partage**, de n'importe quel fil : il part tout de suite si la fenêtre est
/// là, et l'attend sinon.
pub fn recevoir(partage: Partage) {
    let mut boite = BOITE.lock().unwrap_or_else(PoisonError::into_inner);
    match &boite.pont {
        Some(pont) => livrer(partage, pont.clone()),
        None => boite.attente.push(partage),
    }
}

/// **Le pont de la fenêtre se branche** : ce qui attendait part, et ce qui viendra suivra. Il
/// se débranche quand la fenêtre s'en va ([`Branchement`]) — sous Android, une activité
/// fermée puis rouverte par un partage en fait naître une autre, et le partage doit
/// l'attendre, pas partir vers la précédente.
#[cfg(any(target_os = "android", test))]
pub(super) fn brancher(vers: Sender<Depot>, reveil: Reveil) -> Branchement {
    let mut boite = BOITE.lock().unwrap_or_else(PoisonError::into_inner);
    let pont = (vers, reveil);
    for partage in std::mem::take(&mut boite.attente) {
        livrer(partage, pont.clone());
    }
    boite.pont = Some(pont);
    Branchement
}

/// **Tant qu'il vit, le pont est branché.** Il vit avec le pont de la fenêtre.
pub struct Branchement;

impl Drop for Branchement {
    fn drop(&mut self) {
        BOITE.lock().unwrap_or_else(PoisonError::into_inner).pont = None;
    }
}

/// **Ce qui ouvre le sélecteur de photos du système**, quand la plateforme en donne un
/// (fiche 56) : sous Android, l'activité Java, que `glucose-android` branche au lancement.
type Selecteur = Box<dyn Fn() + Send>;

static SELECTEUR: Mutex<Option<Selecteur>> = Mutex::new(None);

/// **Branche le sélecteur de photos** de cette plateforme ; le dernier branché sert.
pub fn installer_le_selecteur(ouvrir: Selecteur) {
    *SELECTEUR.lock().unwrap_or_else(PoisonError::into_inner) = Some(ouvrir);
}

/// **Ouvre le sélecteur de photos** : ce qu'on y choisit revient comme un partage. Rend `false`
/// quand aucun n'est branché.
pub fn choisir_des_images() -> bool {
    let selecteur = SELECTEUR.lock().unwrap_or_else(PoisonError::into_inner);
    selecteur.as_ref().map(|ouvrir| ouvrir()).is_some()
}

/// Fait partir un partage par ce pont, et réveille la boucle : elle dort peut-être.
fn livrer(partage: Partage, (vers, reveil): (Sender<Depot>, Reveil)) {
    match router(partage) {
        Route::Poser(moisson) => {
            if vers
                .send(Depot::Pose {
                    numero: None,
                    moisson: moisson.into(),
                })
                .is_err()
            {
                return;
            }
        }
        Route::Adresse(adresse, mots, ou) => {
            if vers.send(Depot::Adresse { adresse, mots, ou }).is_err() {
                return;
            }
        }
        // L'annonce part avant le fil du téléchargement : le réveil la fait paraître.
        Route::Rapatrier(liens, repli) => {
            rapatrier::rapatrier(
                super::sources::candidats(&liens),
                repli,
                (vers, reveil.clone()),
            );
        }
    }
    reveil();
}

#[cfg(test)]
mod tests;
