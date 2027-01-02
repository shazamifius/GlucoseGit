//! **Le presse-papiers et le glisser-déposer de Wayland, servis par Glucose lui-même** (fiche 100).
//!
//! # Le défaut
//!
//! Essai du 9/11 sous niri : *« IMPOSSIBLE de copier-coller une image dans Glucose, ainsi que
//! TOUT le système de glisser-déposer »*, et copier un texte de Glucose vers Discord, impossible.
//! Glucose est une fenêtre Wayland (c'est ce que `winit` ouvre dès que `WAYLAND_DISPLAY` existe),
//! mais il ne parlait au presse-papiers que par X11 ([`super::selection_x11`], `arboard`), donc par
//! XWayland. Sous GNOME et KDE, le compositeur relaie lui-même la sélection de X11 à Wayland ; sous
//! niri, XWayland vit dans `xwayland-satellite`, un client comme un autre, qui ne voit le
//! presse-papiers de Wayland qu'avec le clavier — jamais quand c'est Glucose qui l'a. Et `winit`
//! 0.30 ne transmet **aucun** glisser-déposer sous Wayland (`DroppedFile` n'existe que sous X11) :
//! rien de ce qu'on lâchait sur la fenêtre n'arrivait.
//!
//! # Ce que ce module fait
//!
//! Comme le pincement ([`super::pave_wayland`], fiche 93), il se branche sur **la connexion même de
//! la fenêtre**, sur une file et un fil à lui, et parle le protocole de base, `wl_data_device` —
//! celui de GTK, de Qt, de Chromium : aucun protocole réservé aux gestionnaires de presse-papiers,
//! donc tous les bureaux Wayland, GNOME compris.
//!
//! * **Copier** : une source qui offre les types de [`super::selection_unix`] — la même règle que
//!   sous X11 et Windows —, et une **marque** à elle, qui dit, quand la sélection revient, que c'est
//!   la nôtre (un `Ctrl+V` se sert alors sans tuyau). La copie n'est dite réussie que lorsque le
//!   compositeur annonce la sélection marquée : un refus se dit, il ne se tait pas.
//! * **Coller** : la sélection annoncée et ses types ; le texte, l'image (PNG d'abord), les
//!   fichiers, le lot, lus par un tuyau, la patience bornée ([`tuyau`]).
//! * **Déposer** : ce qu'on lâche sur la fenêtre devient la même moisson que sous Windows
//!   ([`depot`]), posée là où le curseur a lâché, ou rapatriée si ce n'est qu'une adresse.
//! * **Glisser hors de la fenêtre** : des nœuds tenus qui la quittent partent vers l'application où
//!   on les lâche (`start_drag`), sous les formes d'un glisser — le lot, le texte, les images en
//!   fichiers —, comme sous Windows (fiche 51 § 2). Un glisser parti d'ici ne se dépose pas ici.
//!
//! Le compositeur exige, pour poser la sélection, le numéro d'un évènement de la main
//! (`serial`) : ce fil tient son propre clavier et son propre pointeur, qui reçoivent les mêmes
//! évènements que ceux de `winit`, et retient le dernier.
//!
//! # Prudence
//!
//! La connexion est celle de la fenêtre : une faute de protocole la fermerait, et Glucose avec.
//! Chaque requête qui peut en être une (`set_actions`, `finish`) n'est envoyée que dans l'état où
//! la spécification la permet, et c'est écrit à côté de chacune.

mod depot;
mod etat;
mod icone;
#[cfg(test)]
mod tests;
mod tuyau;

use super::moisson::Depot;
use super::presse_papiers::Lu;
use super::selection_unix::{Offre, Rendu, LISTE_D_URI, LOT, PNG, TEXTES};
use crate::plateforme::selection::Image;
use crate::plateforme::selection::{Formes, Pour};
use etat::Etat;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc::Sender, Arc, Condvar, Mutex, OnceLock, PoisonError};
use std::time::Duration;
use wayland_client::protocol::{
    wl_data_device::WlDataDevice, wl_data_device_manager::WlDataDeviceManager,
    wl_data_offer::WlDataOffer, wl_data_source::WlDataSource,
};
use wayland_client::{Connection, QueueHandle};

/// **Le type qui marque notre sélection**, suivi du processus et du numéro de la copie : une autre
/// application ne le demande jamais.
const MARQUE: &str = "application/x-glucose-marque";

/// Ce qu'on attend que le compositeur annonce la sélection qu'on vient de poser : il répond dans la
/// milliseconde ; au-delà, il l'a refusée (Glucose n'avait pas le clavier).
const ANNONCE: Duration = Duration::from_millis(500);

/// Le plus gros transfert qu'on accepte : la borne d'un dépôt ([`super::moisson::OCTETS_MAX`]).
const PLAFOND: usize = super::moisson::OCTETS_MAX;

/// Le numéro de la prochaine copie.
static PROCHAINE: AtomicU64 = AtomicU64::new(1);

/// **Les types qu'une offre annonce**, et l'action qu'un glisser a convenue.
#[derive(Debug, Default)]
pub(super) struct Mimes {
    types: Mutex<Vec<String>>,
    /// Une action a été convenue (`wl_data_offer.action`, version 3) : sans elle, `finish` est une
    /// faute de protocole.
    convenue: std::sync::atomic::AtomicBool,
}

impl Mimes {
    fn types(&self) -> Vec<String> {
        self.types
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn porte(&self, type_: &str) -> bool {
        self.types
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(|t| t == type_)
    }
}

/// **Ce que porte une source qu'on a posée** : ce qu'elle offre, et sa marque.
pub(super) struct Servie {
    offre: Arc<Offre<String>>,
    marque: String,
    /// L'ombre d'un glisser, qui part avec lui (Q10, fiche 155).
    icone: OnceLock<icone::Icone>,
}

impl Servie {
    fn retirer_l_icone(&self) {
        if let Some(icone) = self.icone.get() {
            icone.retirer();
        }
    }
}

/// Ce que le fil de Wayland tient à jour, et que les autres lisent.
#[derive(Default)]
pub(super) struct Courant {
    /// Le dernier évènement de la main, clavier ou pointeur.
    serial: u32,
    /// Le dernier bouton enfoncé : un glisser ne part que du clic qui tient encore.
    bouton: u32,
    /// La sélection que le compositeur annonce, et ses types.
    selection: Option<(WlDataOffer, Arc<Mimes>)>,
    /// La nôtre : sa marque, et ce qu'elle offre.
    notre: Option<(String, Arc<Offre<String>>)>,
}

/// L'état partagé, et l'annonce qui réveille qui l'attend.
#[derive(Default)]
pub(super) struct Partage {
    courant: Mutex<Courant>,
    annonce: Condvar,
}

impl Partage {
    fn courant(&self) -> std::sync::MutexGuard<'_, Courant> {
        self.courant.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// **Le pont**, tel que les autres fils l'emploient.
struct Pont {
    connexion: Connection,
    qh: QueueHandle<Etat>,
    gestionnaire: WlDataDeviceManager,
    appareil: WlDataDevice,
    partage: Arc<Partage>,
    fabrique: Option<icone::Fabrique>,
}

/// Le pont de la fenêtre, posé une fois.
static PONT: OnceLock<Pont> = OnceLock::new();

/// **Pose le pont sur la connexion de la fenêtre** dont `affichage` est l'affichage Wayland : les
/// dépôts partent par `depots`. Rend pourquoi pas, s'il ne se pose pas.
///
/// # Sûreté
///
/// `affichage` est le `wl_display` vivant de `winit`, qui vit autant que la boucle — donc autant
/// que Glucose.
pub(super) fn installer(
    affichage: std::ptr::NonNull<std::ffi::c_void>,
    facteur: Box<dyn Fn() -> f64 + Send>,
    depots: (Sender<Depot>, super::Reveil),
) -> Result<(), String> {
    // SAFETY: voir ci-dessus — l'affichage de `winit` survit à ce fil, qui meurt avec Glucose.
    let backend = unsafe {
        wayland_client::backend::Backend::from_foreign_display(affichage.as_ptr().cast())
    };
    let connexion = Connection::from_backend(backend);
    let partage = Arc::new(Partage::default());
    let lance = etat::lancer(&connexion, &partage, facteur, depots)?;
    PONT.set(Pont {
        connexion,
        qh: lance.qh,
        gestionnaire: lance.gestionnaire,
        appareil: lance.appareil,
        partage,
        fabrique: lance.fabrique,
    })
    .map_err(|_| "le pont de Wayland est déjà posé".to_string())
}

/// **Le presse-papiers passe-t-il par Wayland ?** Oui dès que le pont est posé.
pub(super) fn actif() -> bool {
    PONT.get().is_some()
}

fn pont() -> Result<&'static Pont, String> {
    PONT.get()
        .ok_or_else(|| "le presse-papiers de Wayland n'est pas branché".into())
}

/// **Confie la sélection au presse-papiers**, sous toutes ses formes.
pub(super) fn confier(formes: Formes) -> Result<(), String> {
    pont()?.poser(Offre::nouvelle(formes, Pour::PressePapiers, str::to_string))
}

/// **Glisse ces formes hors de la fenêtre** dont `surface` est la surface Wayland : le compositeur
/// prend la main, et l'application où l'on lâche les demande ; l'ombre des nœuds suit la main.
///
/// # Sûreté
///
/// `surface` est la `wl_surface` vivante de la fenêtre de `winit`.
pub(super) fn glisser(
    surface: std::ptr::NonNull<std::ffi::c_void>,
    formes: Formes,
    ombre: Option<crate::plateforme::Ombre>,
) -> Result<(), String> {
    use wayland_client::protocol::wl_surface::WlSurface;
    use wayland_client::Proxy;
    let pont = pont()?;
    // SAFETY: la surface de `winit` vit autant que sa fenêtre, que le glisser ne survit pas.
    let id = unsafe {
        wayland_client::backend::ObjectId::from_ptr(WlSurface::interface(), surface.as_ptr().cast())
    }
    .map_err(|_| "la surface de la fenêtre ne se lit pas".to_string())?;
    let origine = WlSurface::from_id(&pont.connexion, id).map_err(|e| e.to_string())?;
    let offre = Offre::nouvelle(formes, Pour::Glisser, str::to_string);
    let (source, _) = pont.source(offre);
    // Un glisser dit ses actions avant de partir (version 3) : la copie, seule.
    if source.version() >= 3 {
        source.set_actions(wayland_client::protocol::wl_data_device_manager::DndAction::Copy);
    }
    let icone = pont.icone(&source, ombre.as_ref());
    let bouton = pont.partage.courant().bouton;
    pont.appareil.start_drag(
        Some(&source),
        &origine,
        icone.map(icone::Icone::surface),
        bouton,
    );
    if let (Some(icone), Some(ombre)) = (icone, &ombre) {
        icone.montrer(ombre);
    }
    pont.connexion.flush().map_err(|e| e.to_string())
}

/// **Un glisser parti de ce Glucose ?** Ses types portent notre marque : il ne se dépose pas ici,
/// comme sous Windows — les nœuds n'ont pas bougé, et les recoller les doublerait.
pub(super) fn vient_d_ici(types: &[String]) -> bool {
    let notre = format!("{MARQUE};n={}.", std::process::id());
    types.iter().any(|t| t.starts_with(&notre))
}

/// **Confie un texte seul** : ce qu'on copie d'un texte qu'on écrit.
pub(super) fn confier_le_texte(texte: String) -> Result<(), String> {
    pont()?.poser(Offre::du_texte(texte, str::to_string))
}

/// Porte-t-il un texte ? Ses types le disent : rien ne se demande à l'application qui a copié.
pub(super) fn porte_un_texte() -> bool {
    match pont().and_then(|p| p.selection()) {
        Ok(Some(Selection::Notre(offre))) => offre.octets(Rendu::Texte).is_ok(),
        Ok(Some(Selection::Autre(s))) => TEXTES.iter().any(|t| s.mimes.porte(t)),
        _ => false,
    }
}

/// Un collage saurait-il lire l'un de ces types ?
fn se_colle(types: &[String]) -> bool {
    types.iter().any(|t| {
        let t = t.as_str();
        t.starts_with("image/") || t == LOT || t == LISTE_D_URI || TEXTES.contains(&t)
    })
}

/// Porte-t-il de quoi coller ? Ses types le disent de même ; `None` si la sélection ne se demande pas.
pub(super) fn porte_quelque_chose() -> Option<bool> {
    Some(match pont().and_then(|p| p.selection()).ok()? {
        None => false,
        Some(Selection::Notre(_)) => true,
        Some(Selection::Autre(s)) => se_colle(&s.mimes.types()),
    })
}

/// Le texte que porte le presse-papiers.
pub(super) fn lire_le_texte() -> Lu<String> {
    let octets = match pont()?.selection()? {
        None => return Ok(None),
        Some(Selection::Notre(offre)) => offre.octets(Rendu::Texte)?.into_owned(),
        Some(Selection::Autre(s)) => {
            let Some(type_) = TEXTES.iter().find(|t| s.mimes.porte(t)) else {
                return Ok(None);
            };
            s.recevoir(type_)?
        }
    };
    Ok(Some(String::from_utf8_lossy(&octets).into_owned()))
}

/// L'image que porte le presse-papiers : son PNG d'abord, puis tout type d'image que le décodeur
/// sait lire.
pub(super) fn lire_l_image() -> Lu<Image> {
    let octets = match pont()?.selection()? {
        None => return Ok(None),
        // La nôtre sans image seule : rien de cette forme.
        Some(Selection::Notre(offre)) => match offre.octets(Rendu::Png) {
            Ok(png) => png.into_owned(),
            Err(_) => return Ok(None),
        },
        Some(Selection::Autre(s)) => {
            let types = s.mimes.types();
            let Some(type_) = std::iter::once(PNG)
                .chain(types.iter().map(String::as_str))
                .find(|t| t.starts_with("image/") && types.iter().any(|o| o == t))
            else {
                return Ok(None);
            };
            s.recevoir(type_)?
        }
    };
    super::image_collee::lire(octets).map(Some)
}

/// **Les fichiers que porte le presse-papiers** — copiés dans un gestionnaire de fichiers —, ceux
/// qui existent ici.
pub(super) fn lire_les_fichiers() -> Result<Vec<PathBuf>, String> {
    let Some(Selection::Autre(s)) = pont()?.selection()? else {
        return Ok(Vec::new());
    };
    if !s.mimes.porte(LISTE_D_URI) {
        return Ok(Vec::new());
    }
    let liste = s.recevoir(LISTE_D_URI)?;
    let (chemins, _) = super::selection_unix::lire_la_liste(&String::from_utf8_lossy(&liste));
    Ok(chemins.into_iter().filter(|c| c.exists()).collect())
}

/// **Le lot que porte le presse-papiers** : le nôtre se lit ici ; celui d'un autre Glucose, sur le
/// fil du collage ; une autre application n'est jamais sollicitée.
pub(super) fn lire_un_lot() -> Lu<super::presse_papiers::LotALire> {
    Ok(match pont()?.selection()? {
        None => None,
        Some(Selection::Notre(offre)) => {
            let lot = offre.lot().to_vec();
            (!lot.is_empty()).then(|| super::presse_papiers::lot_deja_la(lot))
        }
        Some(Selection::Autre(s)) => s
            .mimes
            .porte(LOT)
            .then(|| -> super::presse_papiers::LotALire { Box::new(move || s.recevoir(LOT).ok()) }),
    })
}

/// La sélection, telle qu'un collage la lit.
enum Selection {
    /// La nôtre : elle se sert sans tuyau.
    Notre(Arc<Offre<String>>),
    /// Celle d'une autre application.
    Autre(Autre),
}

/// La sélection d'une autre application, et de quoi la lire.
struct Autre {
    connexion: Connection,
    offre: WlDataOffer,
    mimes: Arc<Mimes>,
}

impl Autre {
    /// **Reçoit ce type** : le bout d'écriture d'un tuyau part à l'application qui a copié, on lit
    /// l'autre jusqu'à ce qu'elle le ferme.
    fn recevoir(&self, type_: &str) -> Result<Vec<u8>, String> {
        recevoir(
            &self.connexion,
            &self.offre,
            type_,
            super::selection::RENONCE,
        )
    }
}

/// Reçoit ce type d'une offre — de sélection ou de dépôt.
fn recevoir(
    connexion: &Connection,
    offre: &WlDataOffer,
    type_: &str,
    en_tout: Duration,
) -> Result<Vec<u8>, String> {
    use std::os::fd::AsFd;
    let (lecteur, ecrivain) = std::io::pipe().map_err(|e| e.to_string())?;
    offre.receive(type_.to_string(), ecrivain.as_fd());
    connexion.flush().map_err(|e| e.to_string())?;
    // Notre bout d'écriture se ferme : seul celui de l'autre application tient le tuyau ouvert.
    drop(ecrivain);
    tuyau::lire_tout(lecteur, PLAFOND, en_tout)
}

impl Pont {
    /// **Une source qui offre ceci**, et sa marque.
    fn source(&self, offre: Offre<String>) -> (WlDataSource, (String, Arc<Offre<String>>)) {
        let n = PROCHAINE.fetch_add(1, Ordering::Relaxed);
        let marque = format!("{MARQUE};n={}.{n}", std::process::id());
        let offre = Arc::new(offre);
        let servie = Servie {
            offre: Arc::clone(&offre),
            marque: marque.clone(),
            icone: OnceLock::new(),
        };
        let source: WlDataSource = self.gestionnaire.create_data_source(&self.qh, servie);
        for cible in offre.cibles() {
            source.offer(cible);
        }
        source.offer(marque.clone());
        (source, (marque, offre))
    }

    /// **L'icône de ce glisser**, tenue par sa source jusqu'à la fin du geste. Une ombre qui ne
    /// se fait pas se dit, et le glisser part sans elle.
    fn icone<'s>(
        &self,
        source: &'s WlDataSource,
        ombre: Option<&crate::plateforme::Ombre>,
    ) -> Option<&'s icone::Icone> {
        use wayland_client::Proxy;
        let (fabrique, ombre) = (self.fabrique.as_ref()?, ombre?);
        let servie = source.data::<Servie>()?;
        match icone::Icone::nouvelle(fabrique, &self.qh, ombre) {
            Ok(i) => {
                let _ = servie.icone.set(i);
                servie.icone.get()
            }
            Err(e) => {
                crate::dire!("[Glucose] l'ombre du glisser ne se fait pas : {e}");
                None
            }
        }
    }

    /// **Pose cette offre comme sélection**, et attend que le compositeur l'annonce.
    fn poser(&self, offre: Offre<String>) -> Result<(), String> {
        let (source, (marque, offre)) = self.source(offre);
        let courant = self.partage.courant();
        self.appareil.set_selection(Some(&source), courant.serial);
        self.connexion.flush().map_err(|e| e.to_string())?;
        let (mut courant, attente) = self
            .partage
            .annonce
            .wait_timeout_while(courant, ANNONCE, |c| {
                !c.selection.as_ref().is_some_and(|(_, m)| m.porte(&marque))
            })
            .unwrap_or_else(PoisonError::into_inner);
        if attente.timed_out() {
            drop(courant);
            source.destroy();
            let _ = self.connexion.flush();
            return Err("le bureau n'a pas pris la copie".into());
        }
        courant.notre = Some((marque, offre));
        Ok(())
    }

    /// La sélection que le compositeur annonce : la nôtre, ou celle d'une autre application.
    /// La sélection en cours ; aucune : un presse-papiers vide, pas un échec.
    fn selection(&self) -> Lu<Selection> {
        let courant = self.partage.courant();
        let Some((offre, mimes)) = courant.selection.clone() else {
            return Ok(None);
        };
        if let Some((marque, notre)) = &courant.notre {
            if mimes.porte(marque) {
                return Ok(Some(Selection::Notre(Arc::clone(notre))));
            }
        }
        Ok(Some(Selection::Autre(Autre {
            connexion: self.connexion.clone(),
            offre,
            mimes,
        })))
    }
}
