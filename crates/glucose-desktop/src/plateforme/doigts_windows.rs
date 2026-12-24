//! **La souris que Windows simule pour un doigt, écartée** (DOIGTS-WINDOWS-1, fiche 212).
//!
//! # Ce que Windows fait
//!
//! Une fenêtre inscrite au toucher (`RegisterTouchWindow`, que `winit` appelle) reçoit chaque
//! doigt en `WM_TOUCH`, que `winit` rend en `WindowEvent::Touch` ; **et** Windows simule la
//! souris du premier doigt, pour les applications qui ignorent le toucher — un même geste
//! arriverait deux fois (fiche 54 § 7). `winit` ne trie pas : un `WM_LBUTTONDOWN` simulé lui est
//! un clic comme un autre.
//!
//! # Comment on la reconnaît
//!
//! Microsoft le dit (« System Events and Mouse Messages ») : pendant un message de souris,
//! `GetMessageExtraInfo` porte la signature `MI_WP_SIGNATURE` (`0xFF515700`) sous le masque
//! `0xFFFFFF00` quand le message vient d'un stylet ou d'un doigt ; le bit `0x80` dit le doigt.
//! SDL fait le même tri. **On écarte la signature seule, stylet compris** : sous Windows 10, le bit
//! du doigt manque parfois (Microsoft Q&A, « GetMessageExtraInfo signature missing for touch
//! input ») — exiger le bit laisserait passer ces doublons. Et le stylet arrive déjà à `winit` en
//! `WM_POINTER`, rendu en `Touch` lui aussi : le garder en souris le doublerait de même.
//!
//! # Où
//!
//! La signature ne se lit que **pendant** le message : une procédure glissée devant celle de
//! `winit` (la forme de `fin::session_windows`) l'avale avant qu'il le voie. Lue plus tard, dans
//! `aiguiller`, elle serait fausse dès que `winit` met un événement de côté (une boucle modale).
//!
//! # `unsafe`, et où il s'arrête
//!
//! Tout l'appel à Windows est ici ; la décision est [`simulee`], pure.

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, GetMessageExtraInfo, GetPropW, GetWindowLongPtrW, RemovePropW, SetPropW,
    SetWindowLongPtrW, GWLP_WNDPROC, WM_MOUSEFIRST, WM_MOUSEHWHEEL, WM_MOUSELAST, WM_MOUSEWHEEL,
    WM_NCDESTROY, WNDPROC,
};

/// La procédure qui était là avant la nôtre.
const ANCIENNE: PCWSTR = w!("Glucose.Doigts.Procedure");
/// `MI_WP_SIGNATURE` : un stylet ou un doigt a fait ce message de souris.
const SIGNATURE: u32 = 0xFF51_5700;
/// `SIGNATURE_MASK` : le reste dit lequel (le bit `0x80`, le doigt) et son numéro.
const MASQUE: u32 = 0xFFFF_FF00;

/// **Ce message de souris vient-il d'un doigt ou d'un stylet ?** `extra` : ce que
/// `GetMessageExtraInfo` rend pendant ce message. Seuls ses 32 bits bas portent la signature.
pub(crate) fn simulee(extra: isize) -> bool {
    (extra as u32) & MASQUE == SIGNATURE
}

/// Un message que la souris simulée porte : bouger, appuyer, lâcher, double-cliquer. La molette
/// n'en est pas — aucun doigt ne la simule, et un vrai pavé la donne.
fn de_la_souris(message: u32) -> bool {
    (WM_MOUSEFIRST..=WM_MOUSELAST).contains(&message)
        && message != WM_MOUSEWHEEL
        && message != WM_MOUSEHWHEEL
}

fn poignee(fenetre: isize) -> HWND {
    HWND(fenetre as *mut _)
}

/// **Glisse notre procédure devant celle qui est en place.** Rend `false` si Windows refuse —
/// les doigts restent alors à la souris simulée, comme avant.
pub(crate) fn ecarter_la_souris_simulee(fenetre: isize) -> bool {
    let fenetre = poignee(fenetre);
    // SAFETY: `fenetre` est une fenêtre vivante de ce fil (celle de `winit`, ou une fenêtre
    // d'épreuve) ; la procédure posée ne lit qu'une propriété qu'elle retire avec elle.
    unsafe {
        let actuelle = GetWindowLongPtrW(fenetre, GWLP_WNDPROC);
        if actuelle == 0 || SetPropW(fenetre, ANCIENNE, Some(HANDLE(actuelle as *mut _))).is_err() {
            return false;
        }
        SetWindowLongPtrW(fenetre, GWLP_WNDPROC, procedure as *const () as isize) != 0
    }
}

/// **La souris simulée s'arrête ici** ; tout le reste suit son chemin. Au dernier message de la
/// fenêtre, la propriété part avec elle, et la procédure d'avant reprend sa place si nous sommes
/// devant.
unsafe extern "system" fn procedure(
    fenetre: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: lire une propriété de la fenêtre vivante à qui Windows adresse ce message.
    let brute = unsafe { GetPropW(fenetre, ANCIENNE) }.0;
    // SAFETY: la propriété porte la procédure qui était là avant nous ; elle n'en part qu'au
    // dernier message, après lequel plus rien n'arrive.
    let ancienne: WNDPROC =
        unsafe { std::mem::transmute::<*mut core::ffi::c_void, WNDPROC>(brute) };
    // SAFETY: lire l'information du message en cours n'exige rien.
    if de_la_souris(message) && simulee(unsafe { GetMessageExtraInfo() }.0) {
        return LRESULT(0);
    }
    if message == WM_NCDESTROY {
        // SAFETY: la fenêtre vit jusqu'au retour de ce message.
        unsafe {
            if GetWindowLongPtrW(fenetre, GWLP_WNDPROC) == procedure as *const () as isize {
                SetWindowLongPtrW(fenetre, GWLP_WNDPROC, brute as isize);
            }
            let _ = RemovePropW(fenetre, ANCIENNE);
        }
    }
    // SAFETY: `ancienne` était posée avant notre procédure, et lue avant que la propriété parte ; les
    // arguments sont ceux que Windows nous donne.
    unsafe { CallWindowProcW(ancienne, fenetre, message, wparam, lparam) }
}

#[cfg(test)]
mod tests;
