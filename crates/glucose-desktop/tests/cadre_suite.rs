//! **BARRE-1 — le vrai Glucose, sous un vrai Windows, sans sa barre** (fiche 85).
//!
//! Cette machine de développement n'a plus Windows : seule la CI joue ce chemin. Une fenêtre
//! ordinaire pour le système, une bande qui la déplace, et trois boutons qui font ce qu'ils disent.
#![cfg(windows)]

use std::time::{Duration, Instant};
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClientRect, GetSystemMetrics, GetWindowLongW, GetWindowRect, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed, PostMessageW, SendMessageW,
    ShowWindow, GWL_STYLE, HTCAPTION, HTCLIENT, SM_CYCAPTION, SW_RESTORE, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCHITTEST, WS_CAPTION,
};

/// Le programme, tué si l'épreuve tombe avant lui.
struct Programme(std::process::Child);

impl Drop for Programme {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

/// Les fenêtres visibles de ce processus : leur poignée, leur titre, leur style.
fn fenetres_de(processus: u32) -> Vec<(HWND, String, u32)> {
    struct Cherche(u32, Vec<(HWND, String, u32)>);
    unsafe extern "system" fn une(fenetre: HWND, cherche: LPARAM) -> BOOL {
        // SAFETY: `fenetres_de` passe l'adresse de son `Cherche`, qu'elle ne touche pas tant que
        // l'énumération dure.
        let c = unsafe { &mut *(cherche.0 as *mut Cherche) };
        let mut proprietaire = 0;
        // SAFETY: `proprietaire` est à nous ; une fenêtre disparue entre-temps donne une erreur,
        // rien de plus.
        unsafe { GetWindowThreadProcessId(fenetre, Some(&raw mut proprietaire)) };
        // SAFETY: aucun pointeur ; Windows vérifie lui-même la poignée.
        if proprietaire == c.0 && unsafe { IsWindowVisible(fenetre) }.as_bool() {
            let mut titre = [0u16; 128];
            // SAFETY: la tranche porte sa longueur : Windows n'écrit pas au-delà des 128 unités.
            let lu = unsafe { GetWindowTextW(fenetre, &mut titre) }.max(0) as usize;
            // SAFETY: un nombre lu chez Windows (`GWL_STYLE`), jamais un pointeur ; il vérifie la
            // poignée.
            let style = unsafe { GetWindowLongW(fenetre, GWL_STYLE) } as u32;
            c.1.push((fenetre, String::from_utf16_lossy(&titre[..lu]), style));
        }
        BOOL(1)
    }
    let mut cherche = Cherche(processus, Vec::new());
    // SAFETY: `EnumWindows` n'appelle `une` que pendant l'appel, sur ce fil : `cherche` y vit
    // encore.
    let _ = unsafe { EnumWindows(Some(une), LPARAM(&raw mut cherche as isize)) };
    cherche.1
}

/// **La fenêtre de Glucose** : celle qui porte son nom, et non la première venue.
fn fenetre_de(processus: u32) -> Option<HWND> {
    fenetres_de(processus)
        .into_iter()
        .find(|(_, titre, _)| titre.contains("Glucose") || titre.contains("GLUCOSE"))
        .map(|(fenetre, _, _)| fenetre)
}

fn attendre(quoi: &str, condition: impl Fn() -> bool) {
    let limite = Instant::now() + Duration::from_secs(30);
    while !condition() {
        assert!(
            Instant::now() < limite,
            "{quoi} : rien après trente secondes"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn point_ecran(fenetre: HWND, x: i32, y: i32) -> LPARAM {
    let mut p = POINT { x, y };
    // SAFETY: `p` est à nous et vit pendant l'appel ; une fenêtre disparue ferait tomber l'épreuve.
    assert!(unsafe { ClientToScreen(fenetre, &raw mut p) }.as_bool());
    LPARAM(((p.y as isize & 0xffff) << 16) | (p.x as isize & 0xffff))
}

fn zone(fenetre: HWND, x: i32, y: i32) -> u32 {
    // SAFETY: le message ne porte que des nombres (le point, dans `LPARAM`) : rien n'est prêté à
    // l'autre processus.
    unsafe {
        SendMessageW(
            fenetre,
            WM_NCHITTEST,
            None,
            Some(point_ecran(fenetre, x, y)),
        )
    }
    .0 as u32
}

/// Un clic par les messages que Windows enverrait : l'épreuve ne dépend pas de ce qui a le focus.
fn cliquer(fenetre: HWND, x: i32, y: i32) {
    let dedans = LPARAM(((y as isize & 0xffff) << 16) | (x as isize & 0xffff));
    // SAFETY: ces messages de souris ne portent que des nombres : rien n'a à vivre jusqu'à leur
    // lecture.
    let poster = |message, bouton| unsafe {
        PostMessageW(Some(fenetre), message, WPARAM(bouton), dedans).expect("un message");
        std::thread::sleep(Duration::from_millis(250));
    };
    poster(WM_MOUSEMOVE, 0);
    poster(WM_LBUTTONDOWN, 1);
    poster(WM_LBUTTONUP, 0);
}

#[test]
fn test_barre_1_la_fenetre_sans_barre_se_deplace_et_ses_boutons_font_ce_qu_ils_disent() {
    let dossier = std::env::temp_dir().join(format!("glucose-cadre-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dossier);
    std::fs::create_dir_all(dossier.join("Glucose")).expect("le dossier");
    // Jamais de télémétrie depuis une épreuve.
    std::fs::write(
        dossier.join("Glucose").join("telemetrie.txt"),
        "envoyer=non\nvue=oui\ninstallation=00000000000000000000000000000abc\n",
    )
    .expect("l'accord");
    let mut programme = Programme(
        std::process::Command::new(env!("CARGO_BIN_EXE_glucose-desktop"))
            .env("LOCALAPPDATA", &dossier)
            .spawn()
            .expect("Glucose"),
    );
    let processus = programme.0.id();
    attendre("sa fenêtre", || fenetre_de(processus).is_some());
    let fenetre = fenetre_de(processus).expect("sa fenêtre");
    std::thread::sleep(Duration::from_secs(5)); // sa première image a posé les zones

    // **Une fenêtre ordinaire pour le système** : l'application NVIDIA ne la prend pas pour un jeu.
    // SAFETY: un nombre lu chez Windows, qui vérifie la poignée.
    let style = unsafe { GetWindowLongW(fenetre, GWL_STYLE) } as u32;
    let vues: Vec<_> = fenetres_de(processus)
        .into_iter()
        .map(|(_, titre, style)| format!("« {titre} » {style:#x}"))
        .collect();
    assert_ne!(
        style & WS_CAPTION.0,
        0,
        "elle garde WS_CAPTION (fiche 52) ; fenêtres vues : {vues:?}"
    );

    // **Sans la barre** : ce qui sépare la fenêtre de sa zone cliente n'a plus sa hauteur.
    let (mut dehors, mut dedans) = (RECT::default(), RECT::default());
    // SAFETY: les deux rectangles sont à nous et vivent pendant les appels.
    unsafe {
        GetWindowRect(fenetre, &raw mut dehors).expect("sa taille");
        GetClientRect(fenetre, &raw mut dedans).expect("sa zone");
    }
    let ecart = (dehors.bottom - dehors.top) - dedans.bottom;
    assert!(
        // SAFETY: une mesure du système, sans pointeur ni poignée.
        ecart < unsafe { GetSystemMetrics(SM_CYCAPTION) },
        "la barre du système prend encore {ecart} pixels"
    );

    let largeur = dedans.right;
    // Le titre « GLUCOSE » déplace ; le bouton de fermeture et le canevas reçoivent le clic.
    assert_eq!(zone(fenetre, 30, 20), HTCAPTION, "le titre de la bande");
    assert_eq!(zone(fenetre, largeur - 10, 20), HTCLIENT, "fermer");
    assert_eq!(
        zone(fenetre, largeur / 2, dedans.bottom / 2),
        HTCLIENT,
        "le canevas"
    );

    let (agrandir, reduire, fermer) = (largeur - 69, largeur - 115, largeur - 23);
    cliquer(fenetre, agrandir, 20);
    // SAFETY: aucun pointeur ; Windows vérifie la poignée.
    attendre("agrandir", || unsafe { IsZoomed(fenetre) }.as_bool());
    std::thread::sleep(Duration::from_secs(1));
    let mut agrandie = RECT::default();
    // SAFETY: `agrandie` est à nous et vit pendant l'appel.
    unsafe { GetClientRect(fenetre, &raw mut agrandie) }.expect("sa zone");
    cliquer(fenetre, agrandie.right - 69, 20);
    // SAFETY: aucun pointeur ; Windows vérifie la poignée.
    attendre("restaurer", || !unsafe { IsZoomed(fenetre) }.as_bool());
    std::thread::sleep(Duration::from_secs(1));

    cliquer(fenetre, reduire, 20);
    // SAFETY: aucun pointeur ; Windows vérifie la poignée.
    attendre("réduire", || unsafe { IsIconic(fenetre) }.as_bool());
    // SAFETY: aucun pointeur ; Windows vérifie la poignée.
    let _ = unsafe { ShowWindow(fenetre, SW_RESTORE) };
    // SAFETY: aucun pointeur ; Windows vérifie la poignée.
    attendre("revenir", || !unsafe { IsIconic(fenetre) }.as_bool());
    std::thread::sleep(Duration::from_secs(1));

    cliquer(fenetre, fermer, 20);
    let limite = Instant::now() + Duration::from_secs(30);
    let statut = loop {
        if let Some(s) = programme.0.try_wait().expect("son état") {
            break s;
        }
        assert!(Instant::now() < limite, "fermer n'a rien fermé");
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(statut.success(), "il finit proprement : {statut}");
    let _ = std::fs::remove_dir_all(&dossier);
}
