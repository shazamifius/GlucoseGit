//! **Glisser des nœuds hors de la fenêtre** (fiche 51 § 2) : la source du glisser-déposer, dont
//! [`super::depot_windows`] est la cible.
//!
//! # Ce que Windows fournit, et ce qu'on écrit
//!
//! L'objet qui porte les données est celui du presse-papiers ([`super::selection_windows`],
//! COPIER-1, fiche 59) : le lot sous « Glucose.Lot », pour une autre fenêtre de Glucose ; le
//! texte des nœuds, pour un traitement de texte ; et les images **en fichiers**, pour tout le
//! reste — Discord, Google Docs, l'explorateur, le bureau. Il les fabrique quand la cible les
//! demande : rien ne s'écrit pour un dépôt dans Glucose.
//!
//! # L'ombre des nœuds sous la main
//!
//! Le gestionnaire d'images du glisser (`CLSID_DragDropHelper`) range l'ombre dans l'objet
//! (`SetData`) ; chaque fenêtre qui coopère la montre sous la main — l'explorateur, Chromium,
//! Glucose ([`super::depot_windows`]) ; sur les autres, le curseur seul (Q10, fiche 156).
//!
//! On écrit la **source** : deux questions auxquelles `DoDragDrop` revient à chaque mouvement.
//! Continuer ? Tant que le bouton gauche est tenu ; lâché, on dépose ; `Échap`, on renonce. Et
//! quel curseur ? Celui de Windows.
//!
//! # Glisser copie
//!
//! Les nœuds reviennent à leur place dans la fenêtre d'où ils partent, et une copie se pose là
//! où l'on lâche : rien ne peut se perdre en route, même si l'autre fenêtre se ferme pendant
//! le geste. Un déplacement qui retire l'original demanderait de croire l'autre fenêtre sur
//! parole.
//!
//! # Une fenêtre ne se dépose pas sur elle-même
//!
//! Tant qu'un glisser part d'ici, la cible de ce processus refuse les lots : ressortir puis
//! revenir doit rendre les nœuds à leur place, pas en poser une copie par-dessus.
//!
//! # Pendant le geste, la fenêtre d'origine se tait
//!
//! `DoDragDrop` tient sa boucle de messages **à l'intérieur** du gestionnaire d'événements de
//! `winit`. Un `WM_PAINT` qui y arrive ne peut pas nous être livré — le gestionnaire est pris —,
//! et `winit` 0.30 le redemande aussitôt (`RedrawWindow(RDW_INTERNALPAINT)` après
//! `DefWindowProcW`) : la boucle de `DoDragDrop`, qui tire ses messages par `GetMessage`,
//! le reçoit dès que sa file est vide, et un cœur tournait à vide pendant tout le geste. La
//! fenêtre restait aussi figée sur les nœuds tenus au bord, là où ils étaient sortis.
//!
//! L'appelant peint donc l'image où les nœuds sont revenus à leur place **avant** de partir,
//! et [`glisser`] tait la peinture que cette image laissait en attente : il n'y a rien à
//! redessiner pendant le geste, et la boucle de `DoDragDrop` dort entre deux mouvements.
//! Au retour, l'appelant redemande une image, et `winit` la livre comme toute autre.

use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::{implement, BOOL, HRESULT};
use windows::Win32::Foundation::{
    COLORREF, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, HWND, POINT, SIZE,
    S_OK,
};
use windows::Win32::Graphics::Gdi::{
    CreateDIBSection, DeleteObject, RedrawWindow, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, HBITMAP, RDW_NOINTERNALPAINT,
};
use windows::Win32::System::Com::{CoCreateInstance, IDataObject, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Ole::{
    DoDragDrop, IDropSource, IDropSource_Impl, DROPEFFECT, DROPEFFECT_COPY,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{CLSID_DragDropHelper, IDragSourceHelper, SHDRAGIMAGE};

/// Un glisser part-il de ce processus en ce moment ?
static EN_COURS: AtomicBool = AtomicBool::new(false);

/// Un glisser part-il d'ici ? La cible de ce processus refuse alors les lots.
pub fn part_d_ici() -> bool {
    EN_COURS.load(Ordering::Relaxed)
}

/// **Glisse cette sélection** hors de cette fenêtre, jusqu'au lâcher ou à `Échap`. Rend vrai
/// s'il a été déposé quelque part.
///
/// Bloquant : `DoDragDrop` tient sa propre boucle de messages jusqu'à la fin du geste. La
/// fenêtre doit avoir été peinte juste avant (voir l'en-tête).
pub fn glisser(
    fenetre: *mut core::ffi::c_void,
    formes: crate::plateforme::selection::Formes,
    ombre: Option<super::Ombre>,
) -> Result<bool, String> {
    use super::selection_windows::Selection;
    use crate::plateforme::selection::Pour;
    let objet: IDataObject = Selection::nouvelle(formes, Pour::Glisser)?.into();
    if let Some(Err(e)) = ombre.map(|o| poser_l_ombre(&objet, &o)) {
        // Une ombre en moins n'empêche pas de glisser : le curseur le dit encore.
        crate::dire_erreur!("[Glucose] glisser : l'ombre des noeuds ne se pose pas ({e})");
    }
    let source: IDropSource = Source.into();
    let mut effet = DROPEFFECT::default();
    taire_la_peinture_en_attente(HWND(fenetre));
    EN_COURS.store(true, Ordering::Relaxed);
    // SAFETY: OLE est ouvert sur ce fil, celui de la fenêtre (`winit` l'ouvre pour son dépôt) ; l'objet, la
    // source et `effet` vivent ici jusqu'au retour de l'appel, qui bloque.
    let rendu = unsafe { DoDragDrop(&objet, &source, DROPEFFECT_COPY, &mut effet) };
    EN_COURS.store(false, Ordering::Relaxed);
    Ok(rendu == DRAGDROP_S_DROP)
}

/// **Confie l'ombre au gestionnaire d'images du glisser**, qui la range dans `objet`. Le point
/// sous la main est `ptOffset` ; `crColorKey` ne sert pas, l'alpha dit ce qui est transparent.
fn poser_l_ombre(objet: &IDataObject, ombre: &super::Ombre) -> Result<(), String> {
    let pixels = super::ombre_bgra::en_bgra_droit(&ombre.rgba);
    let image = bitmap(ombre.largeur, ombre.hauteur, &pixels)?;
    let forme = SHDRAGIMAGE {
        sizeDragImage: SIZE {
            cx: ombre.largeur as i32,
            cy: ombre.hauteur as i32,
        },
        ptOffset: POINT {
            x: ombre.point.0,
            y: ombre.point.1,
        },
        hbmpDragImage: image,
        crColorKey: COLORREF(0xFFFF_FFFF),
    };
    // SAFETY: OLE est ouvert sur ce fil (celui de la fenêtre) ; `forme` vit pendant l'appel.
    let pose = unsafe {
        CoCreateInstance::<_, IDragSourceHelper>(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER)
            .and_then(|aide| aide.InitializeFromBitmap(&forme, objet))
    };
    pose.map_err(|e| {
        // Le gestionnaire ne prend l'image qu'en réussissant : sinon, elle est encore à nous.
        // SAFETY: un `HBITMAP` n'est pas un pointeur : s'il était déjà détruit, l'appel échouerait sans rien
        // toucher. Personne ici ne s'en sert après.
        let _ = unsafe { DeleteObject(image.into()) };
        e.to_string()
    })
}

/// **Une image de 32 bits** que Windows sait lire, de haut en bas (une hauteur négative), où ces
/// pixels — bleu, vert, rouge, alpha — sont copiés.
fn bitmap(largeur: u32, hauteur: u32, bgra: &[u8]) -> Result<HBITMAP, String> {
    if bgra.len() != largeur as usize * hauteur as usize * 4 {
        return Err(format!(
            "{} octets pour {largeur} × {hauteur} pixels",
            bgra.len()
        ));
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: largeur as i32,
            biHeight: -(hauteur as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    // SAFETY: `info` décrit l'image ; Windows y réserve largeur × hauteur × 4 octets.
    let image = unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) }
        .map_err(|e| e.to_string())?;
    if bits.is_null() {
        // SAFETY: l'image vient d'être créée, rien d'autre ne la tient, et on ne la rend pas.
        let _ = unsafe { DeleteObject(image.into()) };
        return Err("une image sans pixels".into());
    }
    // SAFETY: `bits` porte exactement `bgra.len()` octets (vérifié plus haut), à nous seuls.
    unsafe { std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits.cast::<u8>(), bgra.len()) };
    Ok(image)
}

/// **Retire la peinture que cette fenêtre attend**, celle qu'un `request_redraw` de `winit` a
/// demandée (`RDW_INTERNALPAINT`) : l'image vient d'être peinte, et la redemander pendant
/// `DoDragDrop` ferait tourner sa boucle à vide (voir l'en-tête).
fn taire_la_peinture_en_attente(fenetre: HWND) {
    // Sans effet sur une région réellement invalide : seul le drapeau interne tombe.
    // SAFETY: la fenêtre est vivante et de ce fil (l'appelant la tient) ; ni rectangle ni région à lire.
    let _ = unsafe { RedrawWindow(Some(fenetre), None, None, RDW_NOINTERNALPAINT) };
}

/// Les deux questions de `DoDragDrop`.
#[implement(IDropSource)]
struct Source;

#[allow(non_snake_case)]
impl IDropSource_Impl for Source_Impl {
    fn QueryContinueDrag(&self, echap: BOOL, touches: MODIFIERKEYS_FLAGS) -> HRESULT {
        if echap.as_bool() {
            DRAGDROP_S_CANCEL
        } else if touches.0 & MK_LBUTTON.0 == 0 {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }

    fn GiveFeedback(&self, _effet: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Le glisser part sans peinture en attente** : celle que `request_redraw` de `winit`
    /// pose (`RDW_INTERNALPAINT`) ne sort plus de la file de messages — c'est elle que la
    /// boucle de `DoDragDrop` tirait sans fin.
    ///
    /// Windows ne peint jamais une fenêtre invisible : celle-ci est montrée, mais à −32 000
    /// pixels, hors de tout écran, sans bouton dans la barre des tâches et sans jamais prendre
    /// la main. Sa vraie zone à peindre est validée d'abord : seule la demande de `winit` compte.
    #[test]
    fn test_la_peinture_demandee_par_winit_ne_sort_plus_de_la_file() {
        let _seule = crate::plateforme::une_fenetre_a_la_fois();
        use windows::core::w;
        use windows::Win32::Graphics::Gdi::{ValidateRect, RDW_INTERNALPAINT};
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GetQueueStatus, SetWindowPos, QS_PAINT, SWP_NOACTIVATE,
            SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, WS_EX_NOACTIVATE,
            WS_EX_TOOLWINDOW, WS_POPUP,
        };
        // SAFETY: « STATIC » est une classe du système, les deux textes sont constants et terminés par
        // un zéro ; ni parent, ni menu, ni donnée à faire vivre.
        let fenetre = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                w!("STATIC"),
                w!("glucose-epreuve"),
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
        .expect("une fenetre hors de l'ecran");
        let drapeaux = SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER;
        // SAFETY: la fenêtre que ce fil vient de créer, détruite seulement à la fin.
        let _ = unsafe { SetWindowPos(fenetre, None, 0, 0, 0, 0, drapeaux) };
        // SAFETY: la même fenêtre ; sans rectangle, il n'y a rien à lire.
        let _ = unsafe { ValidateRect(Some(fenetre), None) };
        // La file se lit sans y toucher : `PeekMessageW`, même sans retirer, consomme la
        // peinture interne qu'il trouve, et l'épreuve ne voyait plus rien (sabotage du 07/10).
        // SAFETY: l'appel ne prend qu'un drapeau, et ne lit que la file de ce fil.
        let attend_une_peinture = || (unsafe { GetQueueStatus(QS_PAINT) } >> 16) & QS_PAINT.0 != 0;
        let au_repos = attend_une_peinture();
        // Ce que fait `Window::request_redraw` de `winit` 0.30 sous Windows.
        // SAFETY: la même fenêtre, toujours vivante ; ni rectangle ni région à lire.
        let _ = unsafe { RedrawWindow(Some(fenetre), None, None, RDW_INTERNALPAINT) };
        let demandee = attend_une_peinture();
        taire_la_peinture_en_attente(fenetre);
        let apres = attend_une_peinture();
        // SAFETY: la même fenêtre, détruite une seule fois, par le fil qui l'a créée.
        let _ = unsafe { DestroyWindow(fenetre) };
        assert!(!au_repos, "la fenetre attendait deja une peinture");
        assert!(
            demandee,
            "la demande de winit ne posait pas de peinture : l'epreuve ne prouve rien"
        );
        assert!(!apres, "la peinture demandee attend toujours dans la file");
    }
}
