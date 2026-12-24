//! Ce que le système d'exploitation fait et que personne d'autre ne peut faire.
//!
//! # Pourquoi ce module existe, et pourquoi il est seul
//!
//! Le `unsafe` vit dans **un** endroit nommé, pour se relire d'un coup. Ce module l'est :
//! tout ce qui appelle Windows directement y est, et le reste de l'application ne connaît de
//! lui qu'un canal et un type de message.
//!
//! Aujourd'hui il ne porte qu'une chose, le dépôt depuis un navigateur ([`depot_windows`]).
//! Le pont du pincement (`interactions::pincement`) est un crochet `winit` sans `unsafe` et
//! reste là où il est ; il n'a rien à faire ici.
//!
//! # Ce qu'une plateforme sans pont donne
//!
//! Rien, et sans le dire. Sur macOS, Linux et Android, [`installer`] ne fait rien et
//! l'application garde le glisser-déposer de `winit` — c'est-à-dire l'état d'aujourd'hui, pas
//! une régression. La charte interdit d'exclure une machine ; elle n'interdit pas qu'un pont
//! natif arrive d'abord là où la mesure l'a réclamé.

#[cfg(target_os = "linux")]
pub mod administrateur;
pub mod batterie;
pub mod bornes;
pub mod cadre;
#[cfg(target_os = "linux")]
pub mod certificats;
pub mod charge;
pub mod clavier;
/// Les images d'une copie en fichiers : là où un système les prend ainsi.
#[cfg(any(
    windows,
    all(unix, not(any(target_os = "macos", target_os = "android")))
))]
pub mod copies;
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
pub mod dbus;
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
pub mod devant;
pub mod disque_d_ici;
pub mod doigt;
pub mod ecran;
pub mod empreinte;
#[cfg(any(windows, test))]
mod fichiers_poses;
pub mod fin;
pub mod garde;
pub mod graphique;
pub mod hasard;
pub mod heure;
pub mod identite;
#[cfg(any(windows, test))]
mod image_collee;
pub mod installation;
pub mod journal;
#[cfg(not(windows))]
mod mandataire;
pub mod marges;
pub mod moisson;
pub mod mouvement;
#[cfg(any(windows, test))]
mod noms_promis;
pub mod numero;
pub mod nvidia;
pub mod offre;
pub mod partage;
pub mod partager;
pub mod pave;
pub mod piste;
pub mod place;
pub mod politique;
pub mod presse_papiers;
pub mod priorite;
pub mod rapatrier;
pub mod retour;
pub mod selection;
pub mod sortie;
pub mod sources;
pub mod tas;
pub mod telechargements;
pub mod video;
pub mod websocket;

/// Ce qu'un programme bâti sur Chromium glisse, commun à Windows et à Linux.
#[cfg(any(
    windows,
    all(unix, not(any(target_os = "macos", target_os = "android")))
))]
mod chromium;
#[cfg(windows)]
mod depot_windows;
#[cfg(windows)]
mod doigts_windows;
#[cfg(windows)]
mod glisser_windows;
#[cfg(any(windows, test))]
mod ombre_bgra;
/// La fenêtre de Glucose nommée pour le portail, sous Wayland (`xdg-foreign`, DIAL-1).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
pub mod parent_wayland;
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
pub mod pave_wayland;
#[cfg(windows)]
mod pave_windows;
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
mod presentation_wayland;
/// La table des types de la sélection, commune à X11 et à Wayland.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
mod selection_unix;
/// Le presse-papiers et le glisser-déposer de Wayland, servis par Glucose.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
mod selection_wayland;
#[cfg(windows)]
pub mod selection_windows;
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
mod selection_x11;
#[cfg(not(windows))]
mod telechargement;
#[cfg(windows)]
mod telechargement_windows;
/// Le temps endormi que l'horloge des images compte (VEILLE-1).
pub mod veille;

use moisson::Depot;
use politique::Sortie;
use std::sync::mpsc::Receiver;

/// **Les octets qu'une adresse web rend**, au plus `limite`, ou la raison de n'en pas rendre
/// (DEPOT-WEB-4).
///
/// `sortie` dit pourquoi on sort : ce que l'administrateur du poste a coupé ne part pas ([`politique`]).
///
/// Seules les adresses `http` et `https` passent ; [`sources::decouper`] refuse le reste. Une
/// porte, une voie par système : WinHTTP sous Windows, `ureq` ailleurs (decisions/02 et 05).
pub fn telecharger(sortie: Sortie, url: &str, limite: usize) -> Result<Vec<u8>, String> {
    telecharger_ou_refus(sortie, url, limite).map_err(String::from)
}

/// [`telecharger`], qui dit si le serveur a répondu (🐞 189) : la mise à jour ne dit pas « pas
/// de réseau » à un serveur qui répond 404.
pub fn telecharger_ou_refus(sortie: Sortie, url: &str, limite: usize) -> Result<Vec<u8>, Refus> {
    telecharger_sur(sortie, url, limite, &piste::Piste::neuve())
}

/// [`telecharger_ou_refus`], au bout d'une piste : une adresse qu'un site du dehors a donnée ne mène pas à un appareil
/// de la maison (🐞 220).
pub fn telecharger_sur(
    sortie: Sortie,
    url: &str,
    limite: usize,
    piste: &piste::Piste,
) -> Result<Vec<u8>, Refus> {
    let passe = politique::demander(sortie)?;
    let adresse = sources::decouper(url).ok_or_else(|| format!("adresse refusee : {url}"))?;
    piste::suivre(adresse, piste, |a| voie(a, limite, piste, &passe))
}

/// **Où mène une adresse courte**, sans télécharger ce qu'il y a au bout ([`piste::reconnaitre`]).
pub fn reconnaitre<T>(
    sortie: Sortie,
    url: &str,
    piste: &piste::Piste,
    juger: impl Fn(&sources::Adresse) -> piste::Pas<T>,
) -> Option<T> {
    /// Ce qu'on lit d'un serveur qui ne renvoie nulle part : assez pour finir sa réponse.
    const PEU: usize = 64 * 1024;
    let passe = politique::demander(sortie).ok()?;
    let adresse = sources::decouper(url)?;
    piste::reconnaitre(adresse, piste, juger, |a| voie(a, PEU, piste, &passe))
}

#[cfg(not(windows))]
use telechargement::telecharger as voie;
#[cfg(windows)]
use telechargement_windows::telecharger as voie;

/// **Pourquoi une adresse n'a pas rendu ses octets** : le serveur a répondu autre chose que
/// `200`, ou rien n'est venu de lui comme il fallait (pas de réseau, un délai, une coupure).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refus {
    /// Le serveur a répondu, par ce code.
    Statut(u16),
    /// Rien d'utilisable n'est venu : la phrase de l'erreur.
    Autre(String),
}

impl From<String> for Refus {
    fn from(phrase: String) -> Self {
        Self::Autre(phrase)
    }
}

impl From<Refus> for String {
    fn from(refus: Refus) -> Self {
        match refus {
            Refus::Statut(429) => "le site refuse, trop de demandes : réessaie plus tard".into(),
            Refus::Statut(code @ (401 | 403)) => format!("le site refuse ({code})"),
            Refus::Statut(code @ (404 | 410)) => format!("l'adresse ne mène à rien ({code})"),
            Refus::Statut(code) => format!("le site répond de travers ({code})"),
            Refus::Autre(phrase) => phrase,
        }
    }
}

/// Ce qu'un envoi fait à l'adresse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verbe {
    /// Déposer un corps JSON (`POST`).
    Deposer,
    /// Effacer ce que l'adresse désigne (`DELETE`).
    Effacer,
}

/// **Envoie à une adresse web**, et rend le code de sa réponse : la même porte que
/// [`telecharger`], dans l'autre sens.
pub fn envoyer(sortie: Sortie, url: &str, verbe: Verbe, corps: &[u8]) -> Result<u16, String> {
    let passe = politique::demander(sortie)?;
    let adresse = sources::decouper(url).ok_or_else(|| format!("adresse refusee : {url}"))?;
    let verbe = match verbe {
        Verbe::Deposer => "POST",
        Verbe::Effacer => "DELETE",
    };
    #[cfg(windows)]
    let voie = telechargement_windows::envoyer;
    #[cfg(not(windows))]
    let voie = telechargement::envoyer;
    voie(&adresse, verbe, corps, &passe)
}

/// **Une question à un service web** : le verbe (`GET` ou `POST`), l'adresse, ses
/// en-têtes et son corps. [`telecharger`] ne fait que prendre, [`envoyer`] que déposer ; une IA
/// demande, et sa réponse compte, ses refus compris.
pub struct Requete<'a> {
    /// Par où elle sort : l'administrateur du poste peut l'avoir coupée.
    pub sortie: Sortie,
    pub verbe: &'a str,
    pub url: &'a str,
    pub en_tetes: &'a [(&'a str, &'a str)],
    pub corps: &'a [u8],
    /// **Combien attendre la réponse** : une IA pense avant de répondre. Les autres étapes
    /// (le nom, la connexion, l'envoi) gardent [`DELAI`].
    pub attente: std::time::Duration,
}

/// **Une réponse entière** : son code, et son corps, quel qu'il soit — un refus dit pourquoi, et
/// quand revenir (le `RetryInfo` de Google).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reponse {
    pub statut: u16,
    pub corps: Vec<u8>,
}

/// **Pose la question et rend la réponse entière**, au plus `limite` octets : la même porte, une
/// voie par système — WinHTTP sous Windows, `ureq` ailleurs (decisions/02 et 05).
pub fn echanger(requete: &Requete, limite: usize) -> Result<Reponse, String> {
    let passe = politique::demander(requete.sortie)?;
    let adresse = sources::decouper(requete.url)
        .ok_or_else(|| format!("adresse refusee : {}", requete.url))?;
    #[cfg(windows)]
    let voie = telechargement_windows::echanger;
    #[cfg(not(windows))]
    let voie = telechargement::echanger;
    voie(&adresse, requete, limite, &passe)
}

/// **Un glisser montre-t-il l'ombre des nœuds ?** Sous Wayland, par le pont ;
/// sous Windows ; ailleurs, pas encore : la dessiner serait du travail perdu.
pub fn sait_montrer_une_ombre() -> bool {
    #[cfg(windows)]
    return true;
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
    return selection_wayland::actif();
    #[cfg(not(any(
        windows,
        all(unix, not(any(target_os = "macos", target_os = "android")))
    )))]
    false
}

/// **Combien de pixels de l'ombre font un point de l'écran**, dont l'échelle est `facteur`.
/// Wayland ne prend d'une surface qu'une échelle entière, et le compositeur réduit : l'entier
/// d'au-dessus. Windows montre l'image du glisser pixel pour pixel : l'échelle même.
pub fn densite_de_l_ombre(facteur: f64) -> f64 {
    if cfg!(windows) {
        facteur
    } else {
        facteur.ceil().max(1.0)
    }
}

/// **L'ombre des nœuds qu'un glisser emporte** : leurs pixels, rouge, vert, bleu
/// et alpha prémultipliés, rangée après rangée ; le point sous la main, en pixels de l'ombre ; et
/// combien de ses pixels font un point de l'écran quand c'est un entier — l'échelle d'une surface de
/// Wayland, qui l'exige ([`densite_de_l_ombre`]) ; 1 sinon (sous Windows à 150 %).
pub struct Ombre {
    pub rgba: Vec<u8>,
    pub largeur: u32,
    pub hauteur: u32,
    pub point: (i32, i32),
    pub densite: u32,
}

/// **Glisse la sélection hors de cette fenêtre**, sous toutes ses formes
/// (COPIER-1) — le lot pour Glucose, les images en fichiers pour tout le reste —, jusqu'au
/// lâcher : rend vrai s'il a été déposé quelque part. La fenêtre vient d'être peinte : rien ne s'y redessine
/// pendant le geste. Sous Windows, et sous Wayland par le pont du presse-papiers —
/// où le compositeur mène le glisser et rend la main aussitôt : vrai y dit « parti ». Ailleurs,
/// le glisser de `winit` ne sait porter que des fichiers, et rien ne part.
///
/// `ombre` : les nœuds emportés, dessinés sous la main.
pub fn glisser_la_selection(
    fenetre: &winit::window::Window,
    formes: crate::plateforme::selection::Formes,
    ombre: Option<Ombre>,
) -> Result<bool, String> {
    #[cfg(windows)]
    {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let poignee = fenetre.window_handle().map_err(|e| e.to_string())?;
        let RawWindowHandle::Win32(w) = poignee.as_raw() else {
            return Err("une fenetre Windows sans poignee Win32".into());
        };
        glisser_windows::glisser(w.hwnd.get() as *mut core::ffi::c_void, formes, ombre)
    }
    // Sous Wayland, le pont du presse-papiers glisse aussi.
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
    if selection_wayland::actif() {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let poignee = fenetre.window_handle().map_err(|e| e.to_string())?;
        let RawWindowHandle::Wayland(w) = poignee.as_raw() else {
            return Ok(false);
        };
        return selection_wayland::glisser(w.surface, formes, ombre).map(|()| true);
    }
    #[cfg(not(windows))]
    {
        let _ = (fenetre, formes, ombre);
        Ok(false)
    }
}

/// **Un glisser sait-il partir vers une autre fenêtre ?** Sous Windows, toujours ; sous Wayland,
/// quand le pont du presse-papiers est posé ; ailleurs, pas encore.
pub fn sait_glisser_dehors() -> bool {
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
    return selection_wayland::actif();
    #[cfg(not(all(unix, not(any(target_os = "macos", target_os = "android")))))]
    cfg!(windows)
}

/// **Le nom sous lequel Glucose se présente.**
///
/// Celui d'un navigateur courant : plusieurs serveurs d'images servent une page d'erreur, ou
/// rien, à un client qu'ils ne reconnaissent pas. On ne cache rien de ce qu'on demande — on
/// demande ce que l'utilisateur a glissé depuis son propre navigateur, et rien d'autre.
const NAVIGATEUR: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
                          (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36 Glucose";

/// **Combien de temps on attend chaque étape** : résoudre le nom, se connecter, envoyer,
/// recevoir.
///
/// Le téléchargement se fait hors de la boucle d'images, donc aucune image n'attend ; mais
/// un dépôt qui ne se pose jamais doit finir par retomber sur son repli. Quinze secondes, c'est
/// ce qu'un navigateur accorde avant d'afficher qu'une page ne répond pas.
const DELAI: std::time::Duration = std::time::Duration::from_secs(15);

/// Par où les dépôts du système rejoignent la boucle d'images.
///
/// Un canal, et non un appel direct, parce que le système appelle **quand il veut** : au
/// milieu de sa propre boucle de messages, pendant que la boucle d'images lit le document. Le
/// canal est ce qui rend l'instant du dépôt indépendant de l'instant où on le pose.
pub struct Depots {
    /// Le bout que la boucle d'images draine.
    recevoir: Receiver<Depot>,
    /// Sous Android, la boîte des partages branchée sur ce pont (PARTAGE-1) : elle se
    /// débranche quand il s'en va.
    _partages: Option<partage::Branchement>,
}

impl Depots {
    /// **Tout ce qui est arrivé depuis le dernier passage**, et rien de bloquant.
    ///
    /// Un lot par dépôt : glisser huit images d'une page est un geste, et huit gestes en sont
    /// huit. C'est `interactions::drop` qui décide qu'un lot tient dans une entrée d'annulation.
    pub fn recolter(&self) -> Vec<Depot> {
        self.recevoir.try_iter().collect()
    }
}

/// **Installe les ponts natifs de cette fenêtre**, et rend de quoi les écouter.
///
/// Rend `None` quand cette plateforme n'a pas de pont, ou quand le système l'a refusé.
/// L'application marche alors exactement comme avant : `winit` garde son glisser-déposer de
/// fichiers, et seul le dépôt depuis un navigateur manque.
pub fn installer(fenetre: &std::sync::Arc<winit::window::Window>) -> Option<Depots> {
    let (envoyer, recevoir) = std::sync::mpsc::channel();
    // **Un depot peut arriver pendant que la boucle dort** (DEPOT-WEB-4) : l'image rapatriee
    // sur un fil a part tombe une seconde apres le geste, et sans ce reveil elle attendrait le
    // prochain mouvement de souris pour paraitre. `request_redraw` se demande de n'importe quel
    // fil, et la boucle pose ce qui est arrive des qu'elle a fini de le traiter.
    let fenetre_pour_le_reveil = std::sync::Arc::clone(fenetre);
    let reveil: Reveil = std::sync::Arc::new(move || fenetre_pour_le_reveil.request_redraw());
    #[cfg(target_os = "android")]
    {
        let _ = fenetre;
        let partages = Some(partage::brancher(envoyer, reveil));
        Some(Depots {
            recevoir,
            _partages: partages,
        })
    }
    #[cfg(not(target_os = "android"))]
    poser_le_pont(fenetre, envoyer, reveil).then_some(Depots {
        recevoir,
        _partages: None,
    })
}

/// **De quoi reveiller la boucle d'images** depuis un autre fil.
pub type Reveil = std::sync::Arc<dyn Fn() + Send + Sync>;

/// Le pont de cette plateforme, s'il y en a un.
#[cfg(windows)]
fn poser_le_pont(
    fenetre: &winit::window::Window,
    vers: std::sync::mpsc::Sender<Depot>,
    reveil: Reveil,
) -> bool {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(poignee) = fenetre.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(w) = poignee.as_raw() else {
        return false;
    };
    depot_windows::installer(w.hwnd.get(), vers, reveil)
}

/// **Windows simule-t-il encore la souris des doigts ?** Sous
/// Windows, une procédure glissée devant celle de `winit` l'écarte : faux, sauf si Windows la
/// refuse. Ailleurs, aucun système ne la simule.
pub fn souris_simulee_pour_les_doigts(fenetre: &winit::window::Window) -> bool {
    #[cfg(windows)]
    {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Some(RawWindowHandle::Win32(w)) = fenetre.window_handle().ok().map(|p| p.as_raw())
        else {
            return true;
        };
        !doigts_windows::ecarter_la_souris_simulee(w.hwnd.get())
    }
    #[cfg(not(windows))]
    {
        let _ = fenetre;
        false
    }
}

/// **Le pavé de précision tel que le doigt le fait** : *Direct Manipulation* sous
/// Windows. Rend `None` ailleurs, ou si Windows refuse — le pavé reste alors ce qu'il était,
/// des défilements de molette.
#[cfg(windows)]
pub fn installer_le_pave(
    fenetre: &std::sync::Arc<winit::window::Window>,
) -> Option<Box<dyn crate::plateforme::pave::Pave>> {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let RawWindowHandle::Win32(w) = fenetre.window_handle().ok()?.as_raw() else {
        return None;
    };
    let pour_le_reveil = std::sync::Arc::clone(fenetre);
    let reveil: Reveil = std::sync::Arc::new(move || pour_le_reveil.request_redraw());
    let taille = fenetre.inner_size();
    let pave = pave_windows::installer(w.hwnd.get(), (taille.width, taille.height), reveil)?;
    Some(Box::new(pave))
}

/// **Le pincement du pavé sous Wayland** : `winit` ne le transmet pas, le protocole
/// `pointer-gestures` le donne. Sous X11, ou sans ce protocole, `None` : le pavé reste ce que
/// `winit` en dit.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
pub fn installer_le_pave(
    fenetre: &std::sync::Arc<winit::window::Window>,
) -> Option<Box<dyn crate::plateforme::pave::Pave>> {
    use winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
    let poignee = fenetre.display_handle().ok()?.as_raw();
    let RawDisplayHandle::Wayland(w) = poignee else {
        crate::dire!("[Glucose] pave : hors de Wayland, le pincement reste ce que winit en dit");
        return None;
    };
    let pour_le_reveil = std::sync::Arc::clone(fenetre);
    let reveil: Reveil = std::sync::Arc::new(move || pour_le_reveil.request_redraw());
    let pour_l_echelle = std::sync::Arc::clone(fenetre);
    let facteur = Box::new(move || pour_l_echelle.scale_factor());
    match pave_wayland::installer(w.display, facteur, reveil) {
        Ok(pave) => Some(Box::new(pave)),
        Err(raison) => {
            crate::dire!("[Glucose] pave : le pincement de Wayland n'est pas pris : {raison}");
            None
        }
    }
}

/// Ailleurs, le pavé arrive comme le système le donne : `winit` le dit déjà en pixels.
#[cfg(any(target_os = "macos", target_os = "android"))]
pub fn installer_le_pave(
    _fenetre: &std::sync::Arc<winit::window::Window>,
) -> Option<Box<dyn crate::plateforme::pave::Pave>> {
    None
}

/// **Sous Wayland, le pont du presse-papiers et du dépôt** : `winit` 0.30 n'y transmet
/// aucun glisser-déposer, et le presse-papiers de X11 n'y arrive que si le bureau le relaie — niri
/// ne le fait pas. Sous X11, `winit` garde son dépôt de fichiers, et le presse-papiers reste celui de
/// X11.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn poser_le_pont(
    fenetre: &std::sync::Arc<winit::window::Window>,
    vers: std::sync::mpsc::Sender<Depot>,
    reveil: Reveil,
) -> bool {
    use winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
    let Ok(poignee) = fenetre.display_handle() else {
        return false;
    };
    let RawDisplayHandle::Wayland(w) = poignee.as_raw() else {
        return false;
    };
    let pour_l_echelle = std::sync::Arc::clone(fenetre);
    let facteur = Box::new(move || pour_l_echelle.scale_factor());
    match selection_wayland::installer(w.display, facteur, (vers, reveil)) {
        Ok(()) => true,
        Err(raison) => {
            crate::dire!("[Glucose] presse-papiers : le pont de Wayland n'est pas pris : {raison}");
            false
        }
    }
}

/// Sur une plateforme sans pont, il n'y a rien à poser et rien à dire. Android a le sien :
/// la boîte des partages ([`partage`]).
#[cfg(target_os = "macos")]
fn poser_le_pont(
    _fenetre: &winit::window::Window,
    _vers: std::sync::mpsc::Sender<Depot>,
    _reveil: Reveil,
) -> bool {
    false
}

/// **Ce que l'écran montre vraiment** : sous Wayland, le compositeur le dit
/// par `wp_presentation`. Ailleurs, `None` — la chronique se tait plutôt que d'inventer.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
pub fn installer_la_sonde(
    fenetre: &winit::window::Window,
) -> Option<Box<dyn crate::chronique::ecran::Sonde>> {
    use winit::raw_window_handle::{
        HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
    };
    let affichage = fenetre.display_handle().ok()?.as_raw();
    let surface = fenetre.window_handle().ok()?.as_raw();
    let (RawDisplayHandle::Wayland(a), RawWindowHandle::Wayland(s)) = (affichage, surface) else {
        return None;
    };
    match presentation_wayland::installer(a.display, s.surface) {
        Ok(sonde) => Some(Box::new(sonde)),
        Err(raison) => {
            crate::dire!("[Glucose] ecran : ce qu'il montre ne se lit pas : {raison}");
            None
        }
    }
}

/// Hors de Wayland, aucun compositeur ne le dit encore à Glucose.
#[cfg(not(all(unix, not(any(target_os = "macos", target_os = "android")))))]
pub fn installer_la_sonde(
    _fenetre: &winit::window::Window,
) -> Option<Box<dyn crate::chronique::ecran::Sonde>> {
    None
}

/// **Une fenêtre d'épreuve à la fois** : sous Wine, des fenêtres créées et
/// détruites sur plusieurs fils à la fois font tomber le processus (« free(): invalid pointer »,
/// deux fois sur cinq pour celles de la fin de session) ; sur un seul fil, jamais. Chaque épreuve
/// qui crée une fenêtre tient ce verrou jusqu'à sa fin.
#[cfg(all(windows, test))]
pub(crate) fn une_fenetre_a_la_fois() -> std::sync::MutexGuard<'static, ()> {
    static SEULE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    SEULE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
