//! La souris simulée, reconnue et écartée — sous Wine ici (`outils/essai_wine.sh doigts_212`),
//! sur une vraie tablette jamais : c'est son écran qui le jugera.

use super::*;
use std::cell::Cell;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, SendMessageW, SetMessageExtraInfo, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_RBUTTONUP, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};

/// Un doigt (le bit `0x80`), numéro 3.
const DOIGT: isize = 0xFF51_5783_u32 as isize;
/// Un stylet, numéro 1.
const STYLET: isize = 0xFF51_5701_u32 as isize;

#[test]
fn test_doigts_212_la_signature_seule_dit_la_souris_simulee() {
    assert!(simulee(DOIGT), "un doigt");
    assert!(simulee(STYLET), "un stylet : il arrive déjà en toucher");
    assert!(
        simulee(0xFF51_5700_u32 as isize),
        "le bit du doigt manquant (Windows 10)"
    );
    assert!(
        simulee(0xFFFF_FFFF_FF51_5780_u64 as isize),
        "étendue à 64 bits : seuls les 32 bits bas comptent"
    );
    assert!(!simulee(0), "une vraie souris");
    assert!(!simulee(0xFF51_5600_u32 as isize), "une autre signature");
    assert!(!simulee(0x0051_5780), "le haut de la signature manque");
}

#[test]
fn test_doigts_212_la_molette_n_est_pas_simulee() {
    assert!(de_la_souris(WM_MOUSEMOVE) && de_la_souris(WM_LBUTTONDOWN));
    assert!(
        de_la_souris(WM_RBUTTONUP),
        "l'appui long de Windows simule un clic droit"
    );
    assert!(!de_la_souris(WM_MOUSEWHEEL) && !de_la_souris(WM_MOUSEHWHEEL));
    assert!(!de_la_souris(WM_KEYDOWN));
}

thread_local! {
    /// Les messages que la procédure d'avant (celle de `winit`) a reçus, sur ce fil.
    static VUS: Cell<usize> = const { Cell::new(0) };
    /// Au dernier message : la procédure en place était-elle la sienne, la propriété partie ?
    static RENDUE: Cell<Option<bool>> = const { Cell::new(None) };
}

unsafe extern "system" fn temoin(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_LBUTTONDOWN || m == WM_MOUSEMOVE || m == WM_MOUSEWHEEL || m == WM_KEYDOWN {
        VUS.with(|v| v.set(v.get() + 1));
        return LRESULT(0);
    }
    if m == WM_NCDESTROY {
        // SAFETY : la fenêtre vit jusqu'au retour de ce message.
        let rendue = unsafe {
            GetWindowLongPtrW(f, GWLP_WNDPROC) == temoin as *const () as isize
                && GetPropW(f, ANCIENNE).0.is_null()
        };
        RENDUE.with(|r| r.set(Some(rendue)));
    }
    // SAFETY : la procédure par défaut, pour tout ce que le témoin ne compte pas.
    unsafe { DefWindowProcW(f, m, w, l) }
}

/// Une fenêtre hors de l'écran, sous le témoin, puis sous notre procédure.
fn fenetre_ecartee() -> HWND {
    VUS.with(|v| v.set(0));
    // SAFETY : une fenêtre de ce fil, dont on remplace la procédure avant tout message envoyé.
    let f = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("STATIC"),
            w!("glucose-epreuve-doigts"),
            WS_POPUP,
            -32_000,
            -32_000,
            8,
            8,
            None,
            None,
            None,
            None,
        )
    }
    .expect("une fenêtre hors de l'écran");
    // SAFETY : la fenêtre vient de naître, sur ce fil.
    unsafe { SetWindowLongPtrW(f, GWLP_WNDPROC, temoin as *const () as isize) };
    assert!(ecarter_la_souris_simulee(f.0 as isize), "Windows accepte");
    f
}

/// Envoie `message` comme s'il venait de `extra` ; rend combien le témoin en a vu en plus.
fn vus_apres(f: HWND, message: u32, extra: isize) -> usize {
    let avant = VUS.with(Cell::get);
    // SAFETY : une fenêtre témoin de ce fil ; le message est traité avant le retour.
    unsafe {
        SetMessageExtraInfo(LPARAM(extra));
        SendMessageW(f, message, Some(WPARAM(0)), Some(LPARAM(0)));
        SetMessageExtraInfo(LPARAM(0));
    }
    VUS.with(Cell::get) - avant
}

/// **DOIGTS-WINDOWS-1, par la vraie procédure** : le clic et le mouvement d'un doigt ou d'un
/// stylet n'atteignent jamais `winit` ; ceux d'une souris, la molette et le clavier, toujours.
#[test]
fn test_doigts_212_la_souris_simulee_n_atteint_pas_winit() {
    let _seule = crate::plateforme::une_fenetre_a_la_fois();
    let f = fenetre_ecartee();
    assert_eq!(vus_apres(f, WM_LBUTTONDOWN, DOIGT), 0, "le doigt, avalé");
    assert_eq!(vus_apres(f, WM_MOUSEMOVE, STYLET), 0, "le stylet, avalé");
    assert_eq!(vus_apres(f, WM_LBUTTONDOWN, 0), 1, "la souris passe");
    assert_eq!(vus_apres(f, WM_MOUSEMOVE, 0), 1, "son mouvement aussi");
    assert_eq!(vus_apres(f, WM_MOUSEWHEEL, DOIGT), 1, "la molette passe");
    assert_eq!(vus_apres(f, WM_KEYDOWN, DOIGT), 1, "le clavier passe");
    // SAFETY : la fenêtre témoin, de ce fil.
    let _ = unsafe { DestroyWindow(f) };
}

/// **Au dernier message, la procédure d'avant reprend sa place**, et la propriété part : le
/// témoin le lit pendant la vraie destruction.
#[test]
fn test_doigts_212_le_dernier_message_rend_la_procedure() {
    let _seule = crate::plateforme::une_fenetre_a_la_fois();
    let f = fenetre_ecartee();
    RENDUE.with(|r| r.set(None));
    // SAFETY : une fenêtre vivante de ce fil.
    let posee = unsafe { GetWindowLongPtrW(f, GWLP_WNDPROC) };
    assert_eq!(
        posee, procedure as *const () as isize,
        "la nôtre est devant"
    );
    // SAFETY : la fenêtre témoin, de ce fil.
    let _ = unsafe { DestroyWindow(f) };
    assert_eq!(
        RENDUE.with(Cell::get),
        Some(true),
        "celle d'avant reprend sa place"
    );
}
