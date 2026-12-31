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

mod adresse;
pub use adresse::admise;

use super::moisson::{lien_markdown, place_apres, sans_doublon, Depot, Moisson, Recu, OCTETS_MAX};
use super::{rapatrier, sources, telechargements, Reveil};
use crate::persist::documents::recus::est_un_glucose;
use crate::renderer::video::signature;
use crate::ui::choix_de_page::Mots;
use glucose_core::file_kind;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, PoisonError};

/// Le nom d'un fichier partagé dont on ne sait pas le nom. Celui que le système donne ne dit
/// jamais ce que sont ses octets — leur en-tête le dit ; il ne sert qu'à nommer la copie d'une
/// vidéo (RECU-2).
const NOM: &str = "partage";

/// Le titre de la membrane où des fichiers partagés ensemble se rangent.
const ENSEMBLE: &str = "Fichiers reçus";

/// Ce que dit un partage vide.
pub const RIEN: &str = "Ce partage est vide : ni image, ni lien, ni texte";

/// **Un partage**, tel que la frontière le confie.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Partage {
    /// Le numéro de son annonce ([`annoncer`]).
    pub numero: Option<u64>,
    /// Les fichiers lus, dans l'ordre du partage.
    pub recus: Vec<Recu>,
    /// **Une image n'a pas tenu en mémoire** : celles d'après n'y vont plus, même petites. Ainsi [`Self::recus`], puis
    /// [`Self::chemins`], c'est l'ordre du partage.
    pub deborde: bool,
    /// **Les fichiers copiés sur le disque** sans passer par la mémoire : une vidéo, qui pèse souvent plus que la
    /// borne d'un fichier lu, et tout ce qui n'est pas une image.
    pub chemins: Vec<PathBuf>,
    /// Les fichiers que le système n'a pas laissé ouvrir, ou qui dépassaient la borne : ils se
    /// comptent dans le compte-rendu, au lieu de disparaître.
    pub illisibles: usize,
    /// Leurs noms, quand ils sont connus.
    pub manques: Vec<String>,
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
    /// Le fichier où il a été copié : une vidéo, un texte, tout ce qui n'est pas une image.
    Fichier(PathBuf),
    /// Le fichier où une image a été copiée, faute de place en mémoire.
    Deborde(PathBuf),
}

/// **Lit un fichier partagé** : à partir de `debut`, `longueur` octets quand le système les
/// dit. Rien si la lecture échoue, si le fichier est vide ou trop gros.
///
/// Le début et la longueur sont ceux de l'`AssetFileDescriptor` d'Android : un fournisseur
/// peut ne donner qu'un **morceau** d'un fichier, et lire du début lirait autre chose.
///
/// **Une vidéo se copie dans `dossier`**, de son descripteur au disque, sans jamais tenir en
/// mémoire ni connaître de borne : une minute filmée en 4K dépasse les [`OCTETS_MAX`] d'un fichier
/// lu. Ses premiers octets le disent, jamais un nom. **Tout ce qui n'est pas une image s'y copie
/// aussi**, sous son nom et jusqu'à la borne : dix archives partagées d'un coup ne tiennent pas dans
/// la mémoire d'un téléphone. Une image, que le document scelle depuis la mémoire, se lit — tant qu'elle
/// tient dans `place`, ce que ses voisines laissent (🐞 306) ; sinon, elle s'y copie aussi. `nom` est celui
/// qu'il portait chez l'application qui le partage, s'il est connu.
pub fn lire(
    mut fichier: impl Read + Seek,
    (debut, longueur): (u64, Option<u64>),
    dossier: Option<&Path>,
    nom: Option<&str>,
    place: usize,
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
    if octets.is_empty() {
        return None;
    }
    let video = signature::extension(&octets);
    // Un fichier de texte garde son nom : c'est lui qui le fait lire, comme au dépôt.
    let lisible = nom.filter(|n| file_kind::readable(n).is_some());
    let entier = se_garde_entier(video.is_some(), nom);
    let en_fichier = entier || lisible.is_some() || !signature::est_image(&octets);
    if let Some(dossier) = dossier.filter(|_| en_fichier) {
        let nom = video.map_or_else(|| nom_garde(nom), |e| nom_de_la_copie(nom, e));
        let borne = if entier { u64::MAX } else { OCTETS_MAX as u64 };
        return copier((&octets, fichier), borne, dossier, &nom).map(Lu::Fichier);
    }
    let tient = (place as u64 + 1).saturating_sub(octets.len() as u64);
    (&mut fichier).take(tient).read_to_end(&mut octets).ok()?;
    if octets.len() > place {
        let dossier = dossier.filter(|_| place < OCTETS_MAX)?;
        return copier(
            (&octets, fichier),
            OCTETS_MAX as u64,
            dossier,
            &nom_garde(nom),
        )
        .map(Lu::Deborde);
    }
    Recu::nouveau(lisible.unwrap_or(NOM), octets).map(Lu::Octets)
}

/// **Ce qui se copie sans borne** : une vidéo, et un document de Glucose, que ses photos rendent souvent plus lourd qu'elle.
fn se_garde_entier(video: bool, nom: Option<&str>) -> bool {
    video || nom.is_some_and(|n| est_un_glucose(Path::new(n.trim())))
}

/// Copie dans ce dossier ces premiers octets et la suite, jusqu'à cette borne ; au-delà, rien n'en reste.
fn copier(
    (debut, suite): (&[u8], impl Read),
    borne: u64,
    dossier: &Path,
    nom: &str,
) -> Option<PathBuf> {
    let reste = borne.saturating_sub(debut.len() as u64);
    let ecrire = |sortie: &mut std::io::BufWriter<std::fs::File>| {
        sortie.write_all(debut)?;
        match std::io::copy(&mut suite.take(reste.saturating_add(1)), sortie)? {
            n if n > reste => Err(std::io::ErrorKind::FileTooLarge.into()),
            _ => Ok(()),
        }
    };
    telechargements::poser_en_flux(dossier, nom, ecrire)
}

/// Les octets d'un nom de fichier, sur tous les systèmes.
const OCTETS_D_UN_NOM: usize = 255;

/// **Le nom d'un fichier reçu, tel quel** : assaini comme tout nom reçu, et assez court pour un nom de
/// fichier. Son extension se garde : c'est elle qui le fait lire.
fn nom_garde(nom: Option<&str>) -> String {
    /// La plus longue extension que Glucose lit en a treize (`gitattributes`).
    const EXTENSION_MAX: usize = 16;
    let nom = nom.map(str::trim).filter(|n| !n.is_empty());
    let sur = super::moisson::nom_sur(nom.unwrap_or(NOM));
    let (souche, extension) = match sur.rfind('.') {
        Some(point) if sur.len() - point <= EXTENSION_MAX => sur.split_at(point),
        _ => (sur.as_str(), ""),
    };
    let place = OCTETS_D_UN_NOM - " (99999)".len() - extension.len();
    format!("{}{extension}", couper(souche, place))
}

/// Le début de ce nom qui tient dans cette place, coupé entre deux caractères.
fn couper(nom: &str, place: usize) -> &str {
    file_kind::truncate_on_char_boundary(nom, place).trim_end()
}

/// **Le nom de la copie d'une vidéo reçue** : celui qu'elle portait chez l'application qui la
/// partage (`DISPLAY_NAME`, RECU-2), assaini comme tout nom reçu, sans son extension ni point de
/// tête (un fichier caché) ; puis celle de sa signature — enregistrée ailleurs, elle dit ce qu'elle
/// est. Sans nom, « partage ». Le tout tient dans les 255 octets d'un nom de fichier, la place
/// d'un rang de [`telechargements::poser_en_flux`] (« (12) ») comprise.
fn nom_de_la_copie(nom: Option<&str>, extension: &str) -> String {
    let place = OCTETS_D_UN_NOM - " (99999).".len() - extension.len();
    let sur = (nom.map(str::trim).filter(|n| !n.is_empty())).map(super::moisson::nom_sur);
    let souche = sur
        .as_deref()
        .and_then(|n| Path::new(n).file_stem()?.to_str());
    let souche = souche.unwrap_or("").trim_start_matches('.').trim();
    let souche = match couper(souche, place) {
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
        let place = match self.deborde {
            true => 0,
            false => place_apres(&self.recus),
        };
        let lu =
            ouvert.and_then(|(f, debut, longueur)| lire(f, (debut, longueur), dossier, nom, place));
        match lu {
            Some(Lu::Octets(recu)) => self.recus.push(recu),
            Some(Lu::Fichier(chemin)) => self.chemins.push(chemin),
            Some(Lu::Deborde(chemin)) => {
                self.deborde = true;
                self.chemins.push(chemin);
            }
            None => {
                self.illisibles += 1;
                self.manques.extend(nom.map(super::moisson::nom_sur));
            }
        }
    }
}

/// **Les adresses web d'un texte partagé**, dans l'ordre, sans doublon.
///
/// Pinterest partage `https://pin.it/…` seul, d'autres l'entourent d'une phrase ou de
/// ponctuation : un mot est une adresse si, débarrassé de ce qui l'entoure, [`sources::decouper`]
/// l'accepte — `http` ou `https`, rien d'autre.
pub fn adresses(texte: &str) -> Vec<String> {
    let trouvees = texte.split_whitespace().filter_map(adresse_d_un_mot);
    sans_doublon(trouvees.map(str::to_string))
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
        manques,
        texte,
        ou,
        // Celui qui confie le partage l'a déjà lu.
        numero: _,
        // Il n'a servi qu'à la lecture.
        deborde: _,
    } = partage;
    let remarque = dire_les_manques(&manques);
    let liens = texte.as_deref().map(adresses).unwrap_or_default();
    let porte = !recus.is_empty() || !chemins.is_empty();
    // Des mots, en plus des adresses : ils se gardent.
    let mots = texte.filter(|t| (t.split_whitespace()).any(|m| adresse_d_un_mot(m).is_none()));
    let seul = (mots.as_deref()).is_some_and(|t| !annonce_une_page(t, &liens));
    if porte || liens.is_empty() || seul {
        let texte = mots.filter(|_| !porte).map(|t| a_poser(&t));
        let rien = !porte && illisibles == 0 && texte.is_none();
        let ranges = ou.is_none() && des_fichiers_ensemble(&recus, &chemins);
        return Route::Poser(Moisson {
            ensemble: ranges.then(|| ENSEMBLE.to_string()),
            remarque,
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
        remarque,
        ou,
        ..Moisson::default()
    };
    Route::Rapatrier(liens, repli)
}

/// **Plusieurs fichiers, dont un texte au moins** : posés en cascade, on n'en lirait qu'un. Une photo ou plusieurs se posent
/// comme avant ; une vidéo pose sa question, et n'attend pas dans une membrane.
fn des_fichiers_ensemble(recus: &[Recu], chemins: &[PathBuf]) -> bool {
    let se_lit = |c: &&PathBuf| c.to_str().is_some_and(|c| file_kind::readable(c).is_some());
    let textes = chemins.iter().filter(se_lit).count();
    textes > 0 && textes + recus.len() > 1
}

/// Le premier fichier qui n'a pas pu se lire, par son nom ; les autres comptés.
fn dire_les_manques(manques: &[String]) -> Option<String> {
    let (premier, autres) = manques.split_first()?;
    let suite = match autres.len() {
        0 => String::new(),
        n => format!(" (+ {n})"),
    };
    Some(format!("« {premier} » n'a pas pu être lu{suite}"))
}

/// La boîte aux lettres : les partages arrivés avant la fenêtre, et le pont de celle-ci.
struct Boite {
    attente: Vec<Arrivant>,
    pont: Option<(Sender<Depot>, Reveil)>,
}

/// Ce qui attend la fenêtre, dans l'ordre.
enum Arrivant {
    Annonce(u64),
    /// Rien ne viendra sous ce numéro : c'était déjà là (🐞 554).
    Renonce(u64),
    Partage(Partage),
}

static BOITE: Mutex<Boite> = Mutex::new(Boite {
    attente: Vec::new(),
    pont: None,
});

/// **Un partage commence** : ses fichiers vont se lire, et cela peut durer. Rend son numéro, que le partage
/// portera : il se posera sur ce qu'on regarde maintenant.
pub fn annoncer() -> u64 {
    let numero = rapatrier::numero_suivant();
    arriver(Arrivant::Annonce(numero));
    numero
}

/// **Reçoit un partage**, de n'importe quel fil : il part tout de suite si la fenêtre est
/// là, et l'attend sinon.
pub fn recevoir(partage: Partage) {
    arriver(Arrivant::Partage(partage));
}

/// **Ce partage annoncé n'apporte rien** : son annonce se ferme sans un mot.
pub(super) fn renoncer(numero: u64) {
    arriver(Arrivant::Renonce(numero));
}

fn arriver(arrivant: Arrivant) {
    let mut boite = BOITE.lock().unwrap_or_else(PoisonError::into_inner);
    match &boite.pont {
        Some(pont) => livrer(arrivant, pont.clone()),
        None => boite.attente.push(arrivant),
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
    for arrivant in std::mem::take(&mut boite.attente) {
        livrer(arrivant, pont.clone());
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

/// Ce qu'on demande au sélecteur du système.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choix {
    /// Les photos et les vidéos de l'appareil.
    Photos,
    /// N'importe quels fichiers : l'appareil, Drive, une clé.
    Fichiers,
}

/// **Ce qui ouvre un sélecteur du système**, quand la plateforme en donne un : sous Android,
/// l'activité Java, que `glucose-android` branche au lancement.
type Selecteur = Box<dyn Fn(Choix) + Send>;

static SELECTEUR: Mutex<Option<Selecteur>> = Mutex::new(None);

/// **Branche les sélecteurs** de cette plateforme ; le dernier branché sert.
pub fn installer_le_selecteur(ouvrir: Selecteur) {
    *SELECTEUR.lock().unwrap_or_else(PoisonError::into_inner) = Some(ouvrir);
}

/// **Ouvre un sélecteur** : ce qu'on y choisit revient comme un partage. Rend `false` quand aucun
/// n'est branché.
pub fn choisir(quoi: Choix) -> bool {
    let selecteur = SELECTEUR.lock().unwrap_or_else(PoisonError::into_inner);
    selecteur.as_ref().map(|ouvrir| ouvrir(quoi)).is_some()
}

/// Fait partir un partage par ce pont, et réveille la boucle : elle dort peut-être.
fn livrer(arrivant: Arrivant, (vers, reveil): (Sender<Depot>, Reveil)) {
    let partage = match arrivant {
        Arrivant::Partage(partage) => partage,
        Arrivant::Annonce(numero) => {
            let annonce = Depot::EnChemin {
                numero,
                ou: None,
                hote: None,
            };
            if vers.send(annonce).is_ok() {
                reveil();
            }
            return;
        }
        Arrivant::Renonce(numero) => {
            let depot = Depot::Pose {
                numero: Some(numero),
                moisson: Moisson::default().into(),
            };
            if vers.send(depot).is_ok() {
                reveil();
            }
            return;
        }
    };
    let numero = partage.numero;
    match router(partage) {
        Route::Poser(moisson) => {
            if vers
                .send(Depot::Pose {
                    numero,
                    moisson: moisson.into(),
                })
                .is_err()
            {
                return;
            }
        }
        Route::Adresse(adresse, mots, ou) => {
            let depot = Depot::Adresse {
                numero,
                adresse,
                mots,
                ou,
            };
            if vers.send(depot).is_err() {
                return;
            }
        }
        // L'annonce part avant le fil du téléchargement : le réveil la fait paraître.
        Route::Rapatrier(liens, repli) => {
            rapatrier::rapatrier(
                numero.unwrap_or_else(rapatrier::numero_suivant),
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
