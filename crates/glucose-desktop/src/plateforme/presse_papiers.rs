//! **Un lot de nœuds dans le presse-papiers du système** (fiche 51 § 2) : ce qu'`arboard` ne
//! sait pas dire.
//!
//! # Pourquoi un format à soi, et pas du HTML
//!
//! Le lot est un petit `.glucose`, images comprises : il pèse ce que pèsent ses photos. Les
//! logiciels sur le web (tldraw, Figma) le glissent dans du HTML, parce qu'un navigateur n'a pas
//! d'autre canal ; mais tout logiciel qui colle du HTML — Word, un client de courrier — recevrait
//! alors des mégaoctets de base64 qu'il ne sait pas lire. Le système offre ce que le web n'a
//! pas : un **format à soi**, que les autres logiciels ne demandent jamais, et qui porte les
//! octets tels quels — sous Windows un format enregistré (`RegisterClipboardFormat`), sous X11 un
//! type (`application/x-glucose-lot`). Le texte des nœuds et les images l'accompagnent : c'est ce
//! que les autres logiciels collent, par un objet qui fabrique chaque forme quand on la lui
//! demande (COPIER-1 : [`super::selection_windows`], et `selection_x11` sous Linux).
//!
//! Sous macOS, `arboard` ne connaît pas de format à soi : le lot y voyage encore dans du HTML,
//! comme chez tldraw, avec le même texte de repli.
//!
//! # La longueur voyage avec le lot
//!
//! `GlobalSize` rend la taille du **bloc**, que Windows peut arrondir : huit octets de longueur
//! précèdent donc le lot, et la lecture n'en prend pas un de plus.

use super::disque_d_ici::CheminDAutrui;

/// Le nom du format. Il ne change jamais : deux versions de Glucose doivent se reconnaître, et
/// c'est le `.glucose` qu'il porte qui dit son schéma.
#[cfg(windows)]
const FORMAT: &str = "Glucose.Lot";

/// **Confie la sélection au presse-papiers du système**, sous toutes les formes qu'il sait
/// porter (COPIER-1).
pub fn ecrire_la_selection(formes: crate::plateforme::selection::Formes) -> Result<Prise, String> {
    let ecrit = imp::ecrire_la_selection(formes);
    #[cfg(not(target_os = "android"))]
    let ecrit = ecrit.map(|()| Prise::Entiere);
    ecrit
}

/// **Ce que le système a pris d'une copie.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prise {
    /// Toutes ses formes.
    Entiere,
    /// Les nœuds, sans leur texte pour les autres applications : Android refuse un texte trop
    /// long. Glucose, lui, les colle en entier.
    SansTexte,
}

/// **Ce qu'une lecture du presse-papiers rend** (🐞 151, fiche 386) : `Ok(Some(…))` ce qu'il
/// porte ; `Ok(None)` rien de cette forme — il est vide, ou porte autre chose ; `Err(cause)` un
/// échec (le système refuse, la connexion tombe, ce qu'il porte ne se lit pas). Les deux derniers
/// ne se confondent jamais : un échec se dit, au geste qui l'a demandé ; un vide se tait.
pub type Lu<T> = Result<Option<T>, String>;

/// Ce qu'`arboard` rend, en [`Lu`] : seul « rien de cette forme » est un vide.
#[cfg(not(target_os = "android"))]
fn lu<T>(r: Result<T, arboard::Error>) -> Lu<T> {
    match r {
        Ok(v) => Ok(Some(v)),
        Err(arboard::Error::ContentNotAvailable) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

pub use porte::{porte_quelque_chose, porte_un_texte};

/// **Le presse-papiers du système est-il là ?** Sous Wayland, dès que le pont est posé (fiche
/// 100) ; ailleurs, quand `arboard` en ouvre un.
pub fn disponible() -> Result<(), String> {
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
    if super::selection_wayland::actif() {
        return Ok(());
    }
    #[cfg(not(target_os = "android"))]
    return arboard::Clipboard::new()
        .map(|_| ())
        .map_err(|e| e.to_string());
    #[cfg(target_os = "android")]
    telephone::disponible()
}

/// Le texte que porte le presse-papiers du système.
pub fn lire_le_texte() -> Lu<String> {
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
    if super::selection_wayland::actif() {
        return super::selection_wayland::lire_le_texte();
    }
    #[cfg(not(target_os = "android"))]
    return lu(arboard::Clipboard::new().and_then(|mut c| c.get_text()));
    #[cfg(target_os = "android")]
    telephone::lire_le_texte()
}

/// L'image que porte le presse-papiers du système : ses octets où il les donne, ses pixels où `arboard` les a déjà décodés.
pub fn lire_l_image() -> Lu<crate::plateforme::selection::Image> {
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
    if super::selection_wayland::actif() {
        return super::selection_wayland::lire_l_image();
    }
    #[cfg(windows)]
    return imp::lire_l_image();
    #[cfg(not(any(windows, target_os = "android")))]
    return lu(arboard::Clipboard::new().and_then(|mut c| c.get_image())).map(|i| {
        i.map(|i| {
            crate::plateforme::selection::Image::Pixels(crate::plateforme::selection::Pixels {
                width: i.width,
                height: i.height,
                bytes: i.bytes.into_owned(),
            })
        })
    });
    // Android ne donne jamais de pixels : une image y voyage par son adresse, et se colle par le
    // chemin d'un partage ([`telephone::coller`]).
    #[cfg(target_os = "android")]
    Ok(None)
}

/// **Les fichiers que porte le presse-papiers**, copiés dans un gestionnaire de fichiers (fiche 100) : ceux qui se
/// proposent ([`CheminDAutrui::se_propose`]).
pub fn lire_les_fichiers() -> Result<Vec<CheminDAutrui>, String> {
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
    if super::selection_wayland::actif() {
        let liste = super::selection_wayland::lire_les_fichiers()?;
        return Ok(liste.into_iter().map(CheminDAutrui::from).collect());
    }
    #[cfg(windows)]
    let liste = imp::lire_les_fichiers();
    #[cfg(not(any(windows, target_os = "android")))]
    let liste = lu(arboard::Clipboard::new().and_then(|mut c| c.get().file_list()))
        .map(|l| l.map(|l| l.into_iter().map(CheminDAutrui::from).collect::<Vec<_>>()));
    #[cfg(not(target_os = "android"))]
    return liste.map(|l| {
        (l.unwrap_or_default().into_iter())
            .filter(CheminDAutrui::se_propose)
            .collect()
    });
    #[cfg(target_os = "android")]
    Ok(Vec::new())
}

/// **Écrit un texte seul** dans le presse-papiers du système : ce qu'on copie d'un texte qu'on
/// écrit.
pub fn ecrire_le_texte(texte: String) -> Result<(), String> {
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
    if super::selection_wayland::actif() {
        return super::selection_wayland::confier_le_texte(texte);
    }
    #[cfg(not(target_os = "android"))]
    return arboard::Clipboard::new()
        .and_then(|mut c| c.set_text(texte))
        .map_err(|e| e.to_string());
    #[cfg(target_os = "android")]
    telephone::ecrire_le_texte(&texte)
}

/// **Le presse-papiers du système, tenu pour toute la vie de l'application** (fiche 60).
///
/// Sous Linux, c'est le programme qui a copié qui sert chaque collage, tant que l'objet
/// d'`arboard` vit — sa documentation le dit : ne pas le lâcher aussitôt. Glucose en ouvrait un
/// par geste et le lâchait sur-le-champ : `arboard` tentait alors de confier la copie au
/// gestionnaire du système (jusqu'à 100 ms d'attente), et là où il n'y en a pas, ce qu'on
/// venait de copier disparaissait. Ceux de chaque geste partagent celui-ci, qui garde le
/// serveur d'`arboard` en vie.
#[cfg(not(target_os = "android"))]
static TENU: std::sync::Mutex<Option<arboard::Clipboard>> = std::sync::Mutex::new(None);

/// **Tient le presse-papiers du système**, au lancement de l'application.
pub fn tenir() {
    #[cfg(not(target_os = "android"))]
    if let Ok(mut tenu) = TENU.lock() {
        *tenu = match arboard::Clipboard::new() {
            Ok(c) => Some(c),
            Err(e) => {
                // Sous Wayland sans X, `arboard` ne s'ouvre pas et rien ne manque : le pont du
                // compositeur sert seul (fiche 100). La phrase le dit, pour ne pas alarmer.
                crate::dire!(
                    "[Glucose] presse-papiers : arboard ne s'ouvre pas ({e}) ; sous Wayland, le pont du compositeur s'en passe"
                );
                None
            }
        };
    }
}

/// Le lâche : sous Linux, le dernier objet d'`arboard` qui part confie la copie au
/// gestionnaire du système.
fn lacher() {
    #[cfg(not(target_os = "android"))]
    if let Ok(mut tenu) = TENU.lock() {
        tenu.take();
    }
}

/// Le presse-papiers du système est-il tenu ?
#[cfg(all(test, not(target_os = "android")))]
fn est_tenu() -> bool {
    TENU.lock().is_ok_and(|t| t.is_some())
}

/// **À la fermeture** : ce que Glucose a confié au presse-papiers y reste, rendu une fois pour
/// toutes — un collage après coup le trouve encore. Sous Linux, lâcher l'objet tenu est
/// l'instant où `arboard` confie la copie au gestionnaire du système, qui la servira après nous.
pub fn rendre_avant_de_quitter() {
    #[cfg(windows)]
    super::selection_windows::rendre_avant_de_quitter();
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
    super::selection_x11::rendre_avant_de_quitter();
    lacher();
}

/// **Un lot que le presse-papiers porte** : déjà là, ou à lire chez un autre Glucose (sous X11,
/// c'est lui qui le sert) — toujours lu sur le fil du collage, jamais sur celui qui dessine.
pub type LotALire = Box<dyn FnOnce() -> Option<Vec<u8>> + Send>;

/// Le lot que porte le presse-papiers, s'il en porte un.
pub fn lire_un_lot() -> Lu<LotALire> {
    imp::lire_un_lot()
}

/// Un lot déjà là.
pub fn lot_deja_la(lot: Vec<u8>) -> LotALire {
    Box::new(move || Some(lot))
}

/// **Le lot, précédé de sa longueur** : le presse-papiers et le glisser l'emportent ainsi.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn envelopper_le_lot(lot: &[u8]) -> Vec<u8> {
    let mut enveloppe = Vec::with_capacity(8 + lot.len());
    enveloppe.extend_from_slice(&(lot.len() as u64).to_le_bytes());
    enveloppe.extend_from_slice(lot);
    enveloppe
}

/// **Le lot qu'une enveloppe porte**, sans les octets qu'un bloc arrondi ajoute après lui.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn deballer_le_lot(tout: &[u8]) -> Option<Vec<u8>> {
    let n = usize::try_from(u64::from_le_bytes(tout.get(..8)?.try_into().ok()?)).ok()?;
    tout.get(8..8usize.checked_add(n)?).map(<[u8]>::to_vec)
}

/// Un texte comme `CF_UNICODETEXT` le veut : les fins de ligne de Windows, en UTF-16, et le zéro
/// final que le format exige.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn texte_large(texte: &str) -> Vec<u8> {
    texte
        .replace('\n', "\r\n")
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect()
}

/// Le numéro que Windows donne au format du lot, sur cette session.
#[cfg(windows)]
pub(crate) fn format_du_lot() -> Result<u32, String> {
    imp::format()
}

/// **Un bloc de mémoire globale qui porte ces octets** : ce que le presse-papiers et le
/// glisser confient au système. Une fois confié, il est à lui.
#[cfg(windows)]
pub(crate) fn bloc_global(octets: &[u8]) -> Result<windows::Win32::Foundation::HGLOBAL, String> {
    imp::bloc_global(octets)
}

#[cfg(windows)]
mod imp {
    use super::super::{depot_windows::Bloc, fichiers_poses, image_collee};
    use super::FORMAT;
    use windows::core::HSTRING;
    use windows::Win32::Foundation::{GlobalFree, HGLOBAL};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
        RegisterClipboardFormatW,
    };
    use windows::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
    };
    use windows::Win32::System::Ole::{CF_DIBV5, CF_HDROP, CF_UNICODETEXT};

    /// Windows le dit sans ouvrir le presse-papiers.
    pub(super) fn porte_un_texte() -> bool {
        // SAFETY: l'appel ne prend qu'un numéro de format, et ne rend qu'un oui ou un non.
        unsafe { IsClipboardFormatAvailable(u32::from(CF_UNICODETEXT.0)) }.is_ok()
    }

    /// Chaque forme qu'un collage sait lire, demandée de même.
    pub(super) fn porte_quelque_chose() -> bool {
        // SAFETY: le nom est une `HSTRING`, finie par un zéro, qui vit jusqu'au retour de l'appel.
        let png = unsafe { RegisterClipboardFormatW(&HSTRING::from("PNG")) };
        let connus = [CF_UNICODETEXT, CF_HDROP, CF_DIBV5].map(|f| u32::from(f.0));
        let tous = connus.into_iter().chain([png, format().unwrap_or(0)]);
        // SAFETY: l'appel ne prend qu'un numéro de format, et ne rend qu'un oui ou un non.
        (tous.filter(|f| *f != 0)).any(|f| unsafe { IsClipboardFormatAvailable(f) }.is_ok())
    }

    pub(super) fn format() -> Result<u32, String> {
        // SAFETY: le nom est une `HSTRING`, finie par un zéro, qui vit jusqu'au retour de l'appel.
        match unsafe { RegisterClipboardFormatW(&HSTRING::from(FORMAT)) } {
            0 => Err("le format de Glucose n'a pas pu être enregistré".into()),
            f => Ok(f),
        }
    }

    /// Le presse-papiers ouvert ; il se referme quand on le lâche, quoi qu'il arrive.
    struct Ouvert;

    impl Ouvert {
        /// Un autre logiciel peut le tenir un instant : on réessaie, brièvement, comme arboard.
        fn prendre() -> Result<Self, String> {
            for _ in 0..10 {
                // SAFETY: sans fenêtre, l'appel ne prend rien ; `Ouvert` ne naît que s'il a réussi, et referme.
                if unsafe { OpenClipboard(None) }.is_ok() {
                    return Ok(Self);
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            Err("le presse-papiers est tenu par un autre logiciel".into())
        }

        /// Les octets qu'il porte sous ce format ; rien, s'il ne l'a pas.
        fn copier(&self, format: u32) -> Option<Vec<u8>> {
            // SAFETY: `self` tient le presse-papiers ouvert : le bloc qu'il prête est une mémoire globale valide, copiée
            // avant qu'il se referme.
            unsafe {
                let donnee = GetClipboardData(format).ok()?;
                Bloc::prendre(HGLOBAL(donnee.0)).map(|b| b.copier())
            }
        }
    }

    impl Drop for Ouvert {
        fn drop(&mut self) {
            // SAFETY: `Ouvert` n'existe que si ce fil a ouvert le presse-papiers ; il le referme une fois.
            let _ = unsafe { CloseClipboard() };
        }
    }

    pub fn ecrire_la_selection(formes: crate::plateforme::selection::Formes) -> Result<(), String> {
        super::super::selection_windows::confier_au_presse_papiers(formes)
    }

    pub(super) fn bloc_global(octets: &[u8]) -> Result<HGLOBAL, String> {
        // SAFETY: le bloc vient d'être réservé, d'au moins `octets.len()` octets, et n'est écrit que
        // verrouillé, à une adresse non nulle ; il ne se libère que si on ne le rend pas.
        unsafe {
            let bloc =
                GlobalAlloc(GMEM_MOVEABLE, octets.len().max(1)).map_err(|e| e.to_string())?;
            let ou = GlobalLock(bloc).cast::<u8>();
            if ou.is_null() {
                let _ = GlobalFree(Some(bloc));
                return Err("mémoire du presse-papiers refusée".into());
            }
            std::ptr::copy_nonoverlapping(octets.as_ptr(), ou, octets.len());
            let _ = GlobalUnlock(bloc);
            Ok(bloc)
        }
    }

    /// Les fichiers copiés : la liste se lit dans son bloc, jamais au-delà (🐞 303).
    pub(super) fn lire_les_fichiers() -> super::Lu<Vec<super::CheminDAutrui>> {
        let ouvert = Ouvert::prendre()?;
        Ok(ouvert
            .copier(u32::from(CF_HDROP.0))
            .map(|o| fichiers_poses::chemins(&o)))
    }

    /// L'image copiée : son PNG tel quel, sinon son bitmap, chacun lu sous une limite (🐞 304).
    pub(super) fn lire_l_image() -> super::Lu<crate::plateforme::selection::Image> {
        let ouvert = Ouvert::prendre()?;
        // SAFETY: le nom est une `HSTRING`, finie par un zéro, qui vit jusqu'au retour de l'appel.
        let png = unsafe { RegisterClipboardFormatW(&HSTRING::from("PNG")) };
        if let Some(octets) = (png != 0).then(|| ouvert.copier(png)).flatten() {
            return image_collee::lire(octets).map(Some);
        }
        let bitmap = ouvert.copier(u32::from(CF_DIBV5.0));
        let pixels = bitmap.map(image_collee::lire_un_bitmap).transpose()?;
        Ok(pixels.map(crate::plateforme::selection::Image::Pixels))
    }

    pub fn lire_un_lot() -> super::Lu<super::LotALire> {
        let format = format()?;
        let _ouvert = Ouvert::prendre()?;
        // SAFETY: le presse-papiers est ouvert jusqu'à la fin de la fonction (`_ouvert`) : son bloc reste
        // vivant, n'est lu que verrouillé, et le lot en est copié avant de le déverrouiller.
        unsafe {
            // Le format absent : le presse-papiers ne porte pas de lot, il n'a pas échoué.
            let Ok(donnee) = GetClipboardData(format) else {
                return Ok(None);
            };
            let bloc = HGLOBAL(donnee.0);
            let taille = GlobalSize(bloc);
            let ou = GlobalLock(bloc).cast::<u8>().cast_const();
            if ou.is_null() {
                return Err("le lot du presse-papiers ne se lit pas".into());
            }
            // SAFETY: le système garantit `taille` octets lisibles tant que le bloc est verrouillé.
            let lot = super::deballer_le_lot(std::slice::from_raw_parts(ou, taille));
            let _ = GlobalUnlock(bloc);
            lot.map(|l| Some(super::lot_deja_la(l)))
                .ok_or_else(|| "le lot du presse-papiers est tronqué".into())
        }
    }
}

/// Sous Linux et les autres Unix : Glucose sert toutes les formes lui-même — par Wayland quand la
/// fenêtre y vit (fiche 100), par X11 sinon (COPIER-1, fiche 61).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
mod imp {
    use super::super::{selection_wayland as wayland, selection_x11 as x11};

    pub fn ecrire_la_selection(formes: crate::plateforme::selection::Formes) -> Result<(), String> {
        if wayland::actif() {
            return wayland::confier(formes);
        }
        x11::confier_au_presse_papiers(formes)
    }

    pub fn lire_un_lot() -> super::Lu<super::LotALire> {
        if wayland::actif() {
            return wayland::lire_un_lot();
        }
        x11::lire_un_lot()
    }
}

#[cfg(target_os = "macos")]
mod imp {
    /// L'attribut qui porte le lot, en base64, dans le HTML.
    const ATTRIBUT: &str = "data-glucose-lot";

    /// `arboard` ne pose qu'une forme à la fois : le lot, dans du HTML, avec le texte de repli.
    /// Les images attendent `NSPasteboard` à plusieurs types (COPIER-1, fiche 61).
    pub fn ecrire_la_selection(formes: crate::plateforme::selection::Formes) -> Result<(), String> {
        let texte = formes.texte.as_deref();
        let html = super::html::envelopper(ATTRIBUT, texte.unwrap_or(""), &formes.lot);
        arboard::Clipboard::new()
            .and_then(|mut c| c.set_html(html, formes.texte.clone()))
            .map_err(|e| e.to_string())
    }

    /// Un HTML sans l'attribut de Glucose ne porte pas de lot : un vide, pas un échec.
    pub fn lire_un_lot() -> super::Lu<super::LotALire> {
        let Some(html) = super::lu(arboard::Clipboard::new().and_then(|mut c| c.get().html()))?
        else {
            return Ok(None);
        };
        Ok(super::html::deballer(ATTRIBUT, &html).map(super::lot_deja_la))
    }
}

/// Sous Android, Glucose n'atteint pas encore le presse-papiers du système (fiche 54) : son
/// propre presse-papiers le remplace ([`crate::interactions::presse_papiers`]), et ces portes ne
/// sont jamais appelées — elles le disent si elles l'étaient.
#[cfg(target_os = "android")]
mod imp {
    pub use super::telephone::{ecrire_la_selection, lire_un_lot};
}

/// **Le presse-papiers d'Android**, par la porte que Java branche (fiche 171).
mod porte;
#[cfg(any(target_os = "android", test))]
pub mod telephone;

/// **Les pixels en `CF_DIBV5`** : l'en-tête `BITMAPV5HEADER`, puis les rangées **du bas vers le
/// haut**, en bleu-vert-rouge-alpha. Une hauteur négative dirait « du haut vers le bas » sans
/// rien retourner, mais Word et WordPad refusent alors de coller — arboard l'a appris avant nous.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn dib_v5(largeur: u32, hauteur: u32, rgba: &[u8]) -> Vec<u8> {
    const EN_TETE: u32 = 124;
    const BI_BITFIELDS: u32 = 3;
    const LCS_SRGB: u32 = 0x7352_4742;
    const LCS_GM_IMAGES: u32 = 4;
    let taille = 4 * largeur * hauteur;
    let mut o = Vec::with_capacity((EN_TETE + taille) as usize);
    for mot in [EN_TETE, largeur, hauteur] {
        o.extend_from_slice(&mot.to_le_bytes());
    }
    o.extend_from_slice(&1u16.to_le_bytes()); // plans
    o.extend_from_slice(&32u16.to_le_bytes()); // bits par pixel
    for mot in [BI_BITFIELDS, taille, 0, 0, 0, 0] {
        o.extend_from_slice(&mot.to_le_bytes());
    }
    for masque in [
        0x00ff_0000u32,
        0x0000_ff00,
        0x0000_00ff,
        0xff00_0000,
        LCS_SRGB,
    ] {
        o.extend_from_slice(&masque.to_le_bytes());
    }
    o.extend_from_slice(&[0u8; 36]); // les extrémités, ignorées hors LCS_CALIBRATED_RGB
    for mot in [0u32, 0, 0, LCS_GM_IMAGES, 0, 0, 0] {
        o.extend_from_slice(&mot.to_le_bytes());
    }
    debug_assert_eq!(o.len(), EN_TETE as usize);
    for rangee in rgba.chunks_exact(4 * largeur as usize).rev() {
        for p in rangee.as_chunks::<4>().0 {
            o.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
        }
    }
    o
}

/// Le lot dans du HTML, pour les systèmes où le presse-papiers n'a pas encore de format à soi.
/// Écrit partout, pour que ses épreuves tournent aussi sous Windows.
// Le Mac seul le porte encore : Windows et X11 ont leur format, Android pas encore de porte.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) mod html {
    /// Le texte visible, échappé, et le lot dans un attribut — que le navigateur ignore.
    pub fn envelopper(attribut: &str, texte: &str, lot: &[u8]) -> String {
        let visible: String = texte
            .chars()
            .map(|c| match c {
                '<' => "&lt;".to_string(),
                '>' => "&gt;".to_string(),
                '&' => "&amp;".to_string(),
                '\n' => "<br>".to_string(),
                c => c.to_string(),
            })
            .collect();
        format!(
            "<meta charset=\"utf-8\"><div {attribut}=\"{}\">{visible}</div>",
            base64(lot)
        )
    }

    /// Le lot qu'un HTML porte, s'il en porte un.
    pub fn deballer(attribut: &str, html: &str) -> Option<Vec<u8>> {
        let debut = html.find(&format!("{attribut}=\""))? + attribut.len() + 2;
        let fin = debut + html[debut..].find('"')?;
        glucose_core::encodage::base64(&html[debut..fin])
    }

    /// Le base64 standard (RFC 4648), que le noyau sait relire.
    fn base64(octets: &[u8]) -> String {
        const ALPHABET: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::with_capacity(octets.len().div_ceil(3) * 4);
        for bloc in octets.chunks(3) {
            let n = bloc
                .iter()
                .enumerate()
                .fold(0u32, |n, (i, &o)| n | u32::from(o) << (16 - 8 * i));
            for i in 0..4 {
                if i <= bloc.len() {
                    s.push(char::from(ALPHABET[(n >> (18 - 6 * i)) as usize & 63]));
                } else {
                    s.push('=');
                }
            }
        }
        s
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// **Le lot traverse le HTML intact**, toutes longueurs de reste comprises, et le texte
        /// visible ne peut pas fermer la balise qui le porte.
        #[test]
        fn test_le_lot_traverse_le_html() {
            for n in 0..9u8 {
                let lot: Vec<u8> = (0..n).map(|i| i.wrapping_mul(37)).collect();
                let html = envelopper("data-x", "a <b> & \"c\"\nd", &lot);
                assert_eq!(deballer("data-x", &html), Some(lot));
                assert!(html.contains("a &lt;b&gt; &amp;"));
            }
        }
    }
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use super::*;

    /// **🐞 151 — ce qu'`arboard` rend** : seul « rien de cette forme » est un vide ; tout autre
    /// refus est un échec, qui garde sa cause.
    #[test]
    fn bug_151_seul_le_contenu_absent_est_un_vide() {
        assert_eq!(lu(Ok(7)), Ok(Some(7)));
        assert_eq!(lu::<u8>(Err(arboard::Error::ContentNotAvailable)), Ok(None));
        let occupe = lu::<u8>(Err(arboard::Error::ClipboardOccupied));
        assert_eq!(occupe, Err(arboard::Error::ClipboardOccupied.to_string()));
    }

    /// **Le presse-papiers du système se tient, puis se lâche à la fermeture** (fiche 60) :
    /// sous Linux, un objet lâché sitôt le geste fait perdre la copie là où aucun gestionnaire
    /// ne la reprend. Tenu dès que le système en offre un ; lâché à la fermeture seulement.
    #[test]
    fn test_le_presse_papiers_se_tient_et_se_lache_a_la_fermeture() {
        tenir();
        assert_eq!(
            est_tenu(),
            arboard::Clipboard::new().is_ok(),
            "tenu dès que le système en offre un"
        );
        lacher();
        assert!(!est_tenu(), "lâché à la fermeture");
    }
}
