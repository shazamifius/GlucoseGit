//! **COPIER-1 — la sélection sous toutes les formes qu'une autre application sait prendre,
//! fabriquées quand elle les demande** (fiche 59). Le même objet part au presse-papiers
//! (`OleSetClipboard`) et dans un glisser (`DoDragDrop`).
//!
//! # Ce que Chromium lit, à la source
//!
//! Discord, Google Docs, tout navigateur : Chromium (`data_object.cc`, `clipboard_win.cc`) fait
//! de chaque fichier d'un `CF_HDROP` une pièce jointe — et d'un bitmap présent (`CF_DIB`, que
//! Windows tire de `CF_DIBV5`) **une de plus**. D'où, au presse-papiers :
//!
//! * **une image seule** : un PNG sous le format « PNG », que Chromium lit d'abord, et ses
//!   pixels en `CF_DIBV5`, pour tout logiciel qui ne lit que le bitmap (Paint, Word) — ce que
//!   pose « Copier l'image » d'un navigateur ;
//! * **plusieurs images** : la liste de leurs fichiers, comme l'explorateur copie des fichiers —
//!   et pas de bitmap, qui ferait une pièce jointe de trop ;
//! * **toujours** le lot de Glucose, que Glucose lit avant tout le reste : un bloc recolle un
//!   bloc ; et le texte des nœuds de texte.
//!
//! Le glisser emporte les fichiers dès une image : une cible de dépôt prend des fichiers
//! (Discord, Docs, l'explorateur, le bureau). Et « l'effet préféré » dit *copier* : une cible
//! qui déplacerait les fichiers les retirerait du dossier d'où d'autres collages les liront.
//!
//! Les fichiers s'écrivent au premier collage qui les veut, une fois, et le dossier d'un lot vit
//! jusqu'au suivant ([`super::copies`]). À la fermeture, `OleFlushClipboard` rend tout, pour
//! qu'un collage après coup trouve encore la sélection.

use super::copies::EnFichiers;
use super::depot_windows::Bloc;
use super::moisson::OCTETS_MAX;
use crate::plateforme::selection::{Forme, Formes, Pour};
use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use windows::core::{implement, HSTRING};
use windows::Win32::Foundation::{
    DATA_S_SAMEFORMATETC, DV_E_FORMATETC, DV_E_TYMED, E_FAIL, E_INVALIDARG, E_NOTIMPL,
    OLE_E_ADVISENOTSUPPORTED, STG_E_MEDIUMFULL, S_OK,
};
use windows::Win32::System::Com::{
    IAdviseSink, IDataObject, IDataObject_Impl, IEnumFORMATETC, IEnumSTATDATA, DATADIR_GET,
    DVASPECT_CONTENT, FORMATETC, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Ole::{
    OleFlushClipboard, OleSetClipboard, ReleaseStgMedium, CF_DIBV5, CF_HDROP, CF_UNICODETEXT,
    DROPEFFECT_COPY,
};
use windows::Win32::UI::Shell::SHCreateStdEnumFmtEtc;

/// Ce que l'objet fabrique pour un format : les formes de la sélection, dites comme Windows les
/// veut — l'image seule en PNG **et** en pixels, les fichiers avec l'effet qu'ils préfèrent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rendu {
    Lot,
    Texte,
    Png,
    Pixels,
    Fichiers,
    EffetPrefere,
}

/// La sélection, et ce qu'elle a déjà écrit.
#[implement(IDataObject)]
pub struct Selection {
    formes: Formes,
    /// Chaque format offert, et ce qui le remplit.
    offertes: Vec<(u16, Rendu)>,
    /// Ses images en fichiers, écrits quand on les demande.
    fichiers: EnFichiers,
    /// **Ce que d'autres y rangent** (`SetData`), rendu à qui le demande : l'image du glisser,
    /// que le gestionnaire de Windows y garde pour chaque fenêtre survolée (fiche 156), et ce que
    /// la cible dit du dépôt (« Copier vers Bureau »). Nos propres formats passent avant.
    rangees: RefCell<Vec<(u16, Vec<u8>)>>,
}

thread_local! {
    /// L'objet que ce fil a confié au presse-papiers.
    static AU_PRESSE_PAPIERS: RefCell<Option<IDataObject>> = const { RefCell::new(None) };
}

/// Le numéro d'un format enregistré.
fn format_nomme(nom: &str) -> Result<u16, String> {
    // SAFETY: le nom finit par un zéro et vit pendant l'appel.
    match unsafe { RegisterClipboardFormatW(&HSTRING::from(nom)) } {
        0 => Err(format!("le format « {nom} » n'a pas pu être enregistré")),
        f => u16::try_from(f).map_err(|_| "format hors d'atteinte".into()),
    }
}

impl Selection {
    /// L'objet d'une sélection, pour le presse-papiers ou pour un glisser.
    pub fn nouvelle(formes: Formes, pour: Pour) -> Result<Self, String> {
        Ok(Self {
            offertes: offertes(&formes, pour)?,
            fichiers: EnFichiers::pour(formes.date, pour),
            formes,
            rangees: RefCell::default(),
        })
    }

    /// Ce qu'un autre a rangé sous ce format, s'il le demande en mémoire globale.
    fn rangee(&self, demande: &FORMATETC) -> Option<Vec<u8>> {
        let globale = demande.tymed & TYMED_HGLOBAL.0 as u32 != 0;
        let rangees = self.rangees.borrow();
        let trouvee = rangees.iter().find(|(f, _)| *f == demande.cfFormat);
        trouvee
            .filter(|_| globale)
            .map(|(_, octets)| octets.clone())
    }

    fn rendu(&self, demande: &FORMATETC) -> Option<Rendu> {
        let accepte =
            demande.tymed & TYMED_HGLOBAL.0 as u32 != 0 && demande.dwAspect == DVASPECT_CONTENT.0;
        accepte
            .then(|| self.offertes.iter().find(|(f, _)| *f == demande.cfFormat))
            .flatten()
            .map(|(_, rendu)| *rendu)
    }

    /// Les octets d'un format, fabriqués maintenant.
    fn octets(&self, rendu: Rendu) -> Result<Vec<u8>, String> {
        use super::presse_papiers::{dib_v5, envelopper_le_lot, texte_large};
        let image = || self.formes.image.as_ref().ok_or("aucune image seule");
        Ok(match rendu {
            Rendu::Lot => envelopper_le_lot(&self.formes.lot),
            Rendu::Texte => texte_large(self.formes.texte.as_deref().unwrap_or("")),
            Rendu::Png => image()?.png.clone(),
            Rendu::Pixels => {
                let i = image()?;
                dib_v5(i.largeur, i.hauteur, &i.rgba)
            }
            Rendu::Fichiers => liste_de_fichiers(&self.fichiers_ecrits()?),
            Rendu::EffetPrefere => DROPEFFECT_COPY.0.to_le_bytes().to_vec(),
        })
    }

    /// **Les fichiers, écrits au premier collage qui les veut**, et jamais deux fois.
    pub fn fichiers_ecrits(&self) -> Result<Vec<PathBuf>, String> {
        self.fichiers.ecrits(&self.formes.fichiers)
    }
}

/// Les formats qu'une sélection offre : les formes qui partent ([`Formes::offertes`]), dites
/// dans les formats de Windows.
fn offertes(formes: &Formes, pour: Pour) -> Result<Vec<(u16, Rendu)>, String> {
    let mut v = Vec::new();
    for forme in formes.offertes(pour) {
        match forme {
            Forme::Lot => v.push((format_nomme("Glucose.Lot")?, Rendu::Lot)),
            Forme::Texte => v.push((CF_UNICODETEXT.0, Rendu::Texte)),
            Forme::Image => {
                v.push((format_nomme("PNG")?, Rendu::Png));
                v.push((CF_DIBV5.0, Rendu::Pixels));
            }
            Forme::Fichiers => {
                v.push((CF_HDROP.0, Rendu::Fichiers));
                v.push((format_nomme("Preferred DropEffect")?, Rendu::EffetPrefere));
            }
        }
    }
    Ok(v)
}

/// **Un `CF_HDROP`** : l'en-tête `DROPFILES` — vingt octets, les chemins en UTF-16 juste après
/// —, puis chaque chemin terminé par un zéro, et un zéro de plus pour finir la liste.
pub fn liste_de_fichiers(chemins: &[PathBuf]) -> Vec<u8> {
    const EN_TETE: u32 = 20;
    let mut o = Vec::new();
    o.extend_from_slice(&EN_TETE.to_le_bytes()); // pFiles
    o.extend_from_slice(&[0u8; 8]); // pt
    o.extend_from_slice(&0u32.to_le_bytes()); // fNC
    o.extend_from_slice(&1u32.to_le_bytes()); // fWide
    for chemin in chemins {
        for unite in chemin.as_os_str().encode_wide().chain(std::iter::once(0)) {
            o.extend_from_slice(&unite.to_le_bytes());
        }
    }
    o.extend_from_slice(&0u16.to_le_bytes());
    o
}

/// **Confie la sélection au presse-papiers** : il ne reçoit qu'un objet, qui fabriquera chaque
/// forme quand une application la lui demandera. Sur le fil de la fenêtre, qui tient OLE.
pub fn confier_au_presse_papiers(formes: Formes) -> Result<(), String> {
    let objet: IDataObject = Selection::nouvelle(formes, Pour::PressePapiers)?.into();
    // SAFETY: `objet` est une référence COM vivante, et OLE prend la sienne ; on est sur le fil de
    // la fenêtre, qui tient OLE.
    unsafe { OleSetClipboard(&objet) }.map_err(|e| e.to_string())?;
    AU_PRESSE_PAPIERS.with(|p| *p.borrow_mut() = Some(objet));
    Ok(())
}

/// **À la fermeture** : ce que Glucose a confié au presse-papiers y est rendu une fois pour
/// toutes — un collage après coup le trouve encore. Sans effet si rien n'est parti d'ici.
pub fn rendre_avant_de_quitter() {
    if AU_PRESSE_PAPIERS.with(|p| p.borrow_mut().take()).is_some() {
        // SAFETY: aucun pointeur ; l'objet était dans la case de ce fil : c'est lui qui l'a confié
        // à OLE.
        let _ = unsafe { OleFlushClipboard() };
    }
}

// Les noms sont ceux de l'interface COM ; et les pointeurs viennent de l'appelant, qui en
// garantit la validité le temps de l'appel — c'est le contrat d'`IDataObject`, que la signature
// imposée ne permet pas de marquer `unsafe`. Chacun est lu par `as_ref`, qui refuse le nul.
#[allow(non_snake_case, clippy::not_unsafe_ptr_arg_deref)]
impl IDataObject_Impl for Selection_Impl {
    fn GetData(&self, demande: *const FORMATETC) -> windows::core::Result<STGMEDIUM> {
        // SAFETY: nul ou valide le temps de l'appel, c'est le contrat d'`IDataObject` ; `as_ref`
        // refuse le nul.
        let demande = unsafe { demande.as_ref() }.ok_or(windows::core::Error::from(E_FAIL))?;
        let octets = match self.rendu(demande) {
            Some(rendu) => self
                .octets(rendu)
                .map_err(|_| windows::core::Error::from(E_FAIL))?,
            None => self
                .rangee(demande)
                .ok_or(windows::core::Error::from(DV_E_FORMATETC))?,
        };
        let bloc = super::presse_papiers::bloc_global(&octets)
            .map_err(|_| windows::core::Error::from(E_FAIL))?;
        Ok(STGMEDIUM {
            tymed: TYMED_HGLOBAL.0 as u32,
            u: STGMEDIUM_0 { hGlobal: bloc },
            pUnkForRelease: ManuallyDrop::new(None),
        })
    }

    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn QueryGetData(&self, demande: *const FORMATETC) -> windows::core::HRESULT {
        // SAFETY: nul ou valide le temps de l'appel, comme dans `GetData`.
        match unsafe { demande.as_ref() } {
            Some(d) if self.rendu(d).is_some() || self.rangee(d).is_some() => S_OK,
            _ => DV_E_FORMATETC,
        }
    }

    fn GetCanonicalFormatEtc(
        &self,
        entree: *const FORMATETC,
        sortie: *mut FORMATETC,
    ) -> windows::core::HRESULT {
        // SAFETY: nuls ou valides le temps de l'appel, comme dans `GetData` ; la sortie est une
        // structure à part, que l'appelant nous laisse écrire.
        if let (Some(e), Some(s)) = unsafe { (entree.as_ref(), sortie.as_mut()) } {
            *s = *e;
            s.ptd = std::ptr::null_mut();
        }
        DATA_S_SAMEFORMATETC
    }

    /// Range une copie des octets ; `liberer` nous confie le support, rendu aussitôt.
    fn SetData(
        &self,
        format: *const FORMATETC,
        medium: *const STGMEDIUM,
        liberer: windows::core::BOOL,
    ) -> windows::core::Result<()> {
        // SAFETY: nuls ou valides le temps de l'appel, comme dans `GetData` ; `as_ref` refuse le
        // nul.
        let (Some(format), Some(support)) =
            (unsafe { format.as_ref() }, unsafe { medium.as_ref() })
        else {
            return Err(E_INVALIDARG.into());
        };
        if support.tymed != TYMED_HGLOBAL.0 as u32 {
            return Err(DV_E_TYMED.into());
        }
        // SAFETY: un `STGMEDIUM` en mémoire globale porte une poignée valide le temps de l'appel.
        let bloc = unsafe { Bloc::prendre(support.u.hGlobal) };
        // Tout ce qu'on nous confie tient dans une seule borne (🐞 306) ; refusé, le support reste à l'appelant.
        let autres: usize = (self.rangees.borrow().iter())
            .filter(|(f, _)| *f != format.cfFormat)
            .map(|(_, o)| o.len())
            .sum();
        if (bloc.as_ref()).is_some_and(|b| b.taille() > OCTETS_MAX.saturating_sub(autres)) {
            return Err(STG_E_MEDIUMFULL.into());
        }
        let lu = bloc.map(|bloc| bloc.copier());
        if liberer.as_bool() {
            // SAFETY: `liberer` nous confie le support, à rendre par nous seuls ; il est copié, et
            // `support` n'est plus lu.
            unsafe { ReleaseStgMedium(medium.cast_mut()) };
        }
        let mut rangees = self.rangees.borrow_mut();
        rangees.retain(|(f, _)| *f != format.cfFormat);
        rangees.push((format.cfFormat, lu.unwrap_or_default()));
        Ok(())
    }

    fn EnumFormatEtc(&self, direction: u32) -> windows::core::Result<IEnumFORMATETC> {
        if direction != DATADIR_GET.0 as u32 {
            return Err(E_NOTIMPL.into());
        }
        let rangees = self.rangees.borrow();
        let formats: Vec<FORMATETC> = (self.offertes.iter().map(|(f, _)| *f))
            .chain(rangees.iter().map(|(f, _)| *f))
            .map(|f| FORMATETC {
                cfFormat: f,
                ptd: std::ptr::null_mut(),
                dwAspect: DVASPECT_CONTENT.0,
                lindex: -1,
                tymed: TYMED_HGLOBAL.0 as u32,
            })
            .collect();
        // SAFETY: la tranche porte sa longueur, et l'énumérateur copie les formats, dont le `ptd`
        // est nul.
        unsafe { SHCreateStdEnumFmtEtc(&formats) }
    }

    fn DAdvise(
        &self,
        _: *const FORMATETC,
        _: u32,
        _: windows::core::Ref<IAdviseSink>,
    ) -> windows::core::Result<u32> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }

    fn DUnadvise(&self, _: u32) -> windows::core::Result<()> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }

    fn EnumDAdvise(&self) -> windows::core::Result<IEnumSTATDATA> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }
}

#[cfg(test)]
mod tests;
