//! **La Corbeille de Windows**, par `IFileOperation`, la porte de l'explorateur : elle tient sa fiche, et dit où elle a mis le fichier.
//!
//! **Un fichier qui n'irait pas à la Corbeille ne part pas.** Sur un partage réseau, ou trop gros pour elle, Windows l'effacerait
//! pour de bon. Il l'annonce juste avant, par l'absence de `TSF_DELETE_RECYCLE_IF_POSSIBLE` : on refuse alors, comme Chromium.

use super::Jete;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use windows::core::{implement, Ref, Result as Dit, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::E_ABORT;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IBindCtx, CLSCTX_ALL,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{
    FileOperation, IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl,
    IShellItem, SHCreateItemFromParsingName, FILEOPERATION_FLAGS, FOFX_EARLYFAILURE,
    FOFX_RECYCLEONDELETE, FOF_ALLOWUNDO, FOF_NO_UI, FOF_RENAMEONCOLLISION, SIGDN_FILESYSPATH,
    TSF_DELETE_RECYCLE_IF_POSSIBLE,
};

const PAS_DE_CORBEILLE: &str = "ce disque n'a pas de corbeille, ou il est trop gros pour elle";

/// **L'appartement du fil**, sans lequel Windows refuse toute opération. `winit` ouvre celui de la fenêtre en y posant sa cible de
/// dépôt : on n'en dépend pas. Déjà ouvert, celui-ci ne fait que compter un de plus, et le rend.
struct Appartement(bool);

impl Appartement {
    fn ouvrir() -> Self {
        // SAFETY: aucun pointeur ; chaque ouverture réussie est rendue une fois, sur ce même fil.
        Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}

impl Drop for Appartement {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: rend l'ouverture réussie plus haut ; né le premier, il part après tout ce qu'il a servi.
            unsafe { CoUninitialize() }
        }
    }
}

/// Ce que l'opération raconte : où le fichier est arrivé, et si la Corbeille n'en voulait pas.
#[derive(Default)]
struct Recit {
    ou: Option<PathBuf>,
    refuse: bool,
}

#[implement(IFileOperationProgressSink)]
struct Ecoute(Arc<Mutex<Recit>>);

impl Ecoute_Impl {
    fn arrive(&self, fait: HRESULT, item: Ref<IShellItem>) {
        if let (true, Some(item)) = (fait.is_ok(), item.as_ref()) {
            self.0.lock().unwrap_or_else(PoisonError::into_inner).ou = chemin_de(item);
        }
    }
}

#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for Ecoute_Impl {
    fn StartOperations(&self) -> Dit<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> Dit<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Dit<()> {
        Ok(())
    }
    fn PostRenameItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Dit<()> {
        Ok(())
    }
    fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Dit<()> {
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        fait: HRESULT,
        arrive: Ref<IShellItem>,
    ) -> Dit<()> {
        self.arrive(fait, arrive);
        Ok(())
    }
    fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Dit<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Dit<()> {
        Ok(())
    }
    fn PreDeleteItem(&self, comment: u32, _: Ref<IShellItem>) -> Dit<()> {
        if comment & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
            self.0.lock().unwrap_or_else(PoisonError::into_inner).refuse = true;
            return Err(E_ABORT.into());
        }
        Ok(())
    }
    fn PostDeleteItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        fait: HRESULT,
        arrive: Ref<IShellItem>,
    ) -> Dit<()> {
        self.arrive(fait, arrive);
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Dit<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Dit<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> Dit<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> Dit<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Dit<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Dit<()> {
        Ok(())
    }
}

fn chemin_de(item: &IShellItem) -> Option<PathBuf> {
    // SAFETY: Windows alloue ce texte et nous le donne ; il se lit avant d'être rendu, une fois.
    unsafe {
        let nom = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let dit = nom.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(nom.0.cast_const().cast()));
        dit
    }
}

fn item(chemin: &Path) -> Dit<IShellItem> {
    // SAFETY: une chaîne terminée par un zéro, qui vit pendant l'appel ; aucun contexte.
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(chemin.as_os_str()), None::<&IBindCtx>) }
}

/// Une opération sans fenêtre, ce qu'elle a raconté, et pourquoi elle a échoué.
fn operer(
    comment: FILEOPERATION_FLAGS,
    quoi: impl FnOnce(&IFileOperation) -> Dit<()>,
) -> (Recit, Dit<()>) {
    let recit = Arc::new(Mutex::new(Recit::default()));
    let ecoute: IFileOperationProgressSink = Ecoute(Arc::clone(&recit)).into();
    // SAFETY: l'appelant tient l'appartement du fil ; l'écoute vit jusqu'à la fin de l'opération.
    let fait = (|| unsafe {
        let operation: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        operation.SetOperationFlags(FOF_NO_UI | FOFX_EARLYFAILURE | comment)?;
        let ecoutee = operation.Advise(&ecoute)?;
        quoi(&operation)?;
        let fait = operation.PerformOperations();
        let _ = operation.Unadvise(ecoutee);
        fait
    })();
    let recit = std::mem::take(&mut *recit.lock().unwrap_or_else(PoisonError::into_inner));
    (recit, fait)
}

pub(super) fn jeter(fichier: &Path) -> Result<Jete, String> {
    let _appartement = Appartement::ouvrir();
    let jete = item(fichier).map_err(|e| e.message())?;
    // SAFETY: l'élément vit jusqu'à la fin de l'opération.
    let (recit, fait) = operer(FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE, |o| unsafe {
        o.DeleteItem(&jete, None::<&IFileOperationProgressSink>)
    });
    if recit.refuse {
        return Err(PAS_DE_CORBEILLE.into());
    }
    fait.map_err(|e| e.message())?;
    Ok(Jete {
        dou: fichier.to_path_buf(),
        ou: recit.ou.ok_or("la Corbeille ne dit pas où elle l'a mis")?,
        fiche: None,
    })
}

/// La même porte le sort : la Corbeille retire alors sa fiche elle-même.
pub(super) fn reprendre(ou: &Path, noms: impl Iterator<Item = PathBuf>) -> Result<PathBuf, String> {
    let _appartement = Appartement::ouvrir();
    let mut libres = noms.filter(|n| std::fs::symlink_metadata(n).is_err());
    let place = libres.next().ok_or("aucun nom libre")?;
    let jete = item(ou).map_err(|e| e.message())?;
    let dossier = item(place.parent().unwrap_or(Path::new(""))).map_err(|e| e.message())?;
    let nom = HSTRING::from(place.file_name().unwrap_or_default());
    // SAFETY: les éléments et le nom vivent jusqu'à la fin de l'opération. Un nom pris entre-temps en prend un autre.
    let (recit, fait) = operer(FOF_RENAMEONCOLLISION, |o| unsafe {
        o.MoveItem(&jete, &dossier, &nom, None::<&IFileOperationProgressSink>)
    });
    fait.map_err(|e| e.message())?;
    // Windows rend le chemin récrit à sa façon (`RUNNER~1` devient `runneradmin`) : son partage se retrouve sous celui qu'on
    // connaît. Seul le nom est à lire, s'il a dû en prendre un autre.
    let ou = recit.ou.as_deref().and_then(Path::file_name);
    Ok(ou.map_or(place.clone(), |nom| place.with_file_name(nom)))
}
