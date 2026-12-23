//! **Un fichier glissé de VS Code, sous Windows.** Chromium annonce ses fichiers (`CF_HDROP`) et refuse de les donner
//! tant que la cible n'a pas dit qu'elle les attendra (`IDataObjectAsyncCapability::StartOperation`) ; il en livre alors
//! une **copie**, qu'il efface ensuite, et le premier seulement.
//!
//! Le vrai fichier est dans l'adresse d'à côté. Elle n'est crue que si son contenu est celui de la copie : pourquoi, dans
//! [`crate::plateforme::chromium`].
//!
//! # Comparer, c'est déjà ouvrir
//!
//! Ouvrir un fichier d'une autre machine lui envoie de quoi connaître le compte de l'utilisateur. Un chemin qui n'est pas
//! sur un disque de cet appareil, ou qui passe par un lien, est donc refusé **sans être touché** : Windows dit ce qu'est
//! une lettre de lecteur sans aller la voir.

use super::{adresse_large, fichiers_reels, formats, Moisson, Recu, OCTETS_MAX};
use crate::plateforme::chromium::{
    self, chemin_de_windows, combien_de_vscode, meme_contenu, sans_lien,
};
use std::path::{Path, PathBuf};
use windows::core::{Interface, HSTRING};
use windows::Win32::Foundation::S_OK;
use windows::Win32::Storage::FileSystem::QueryDosDeviceW;
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::DROPEFFECT_COPY;
use windows::Win32::UI::Shell::IDataObjectAsyncCapability;

/// Ce que Glucose dit quand plusieurs fichiers étaient glissés.
const LE_PREMIER_SEUL: &str = "VS Code n'en donne qu'un à la fois : prends les autres depuis \
                               l'explorateur de fichiers";
/// Ce que Glucose dit d'une adresse de fichier que rien n'accompagne : un dossier de VS Code.
const UNE_ADRESSE_SEULE: &str = "Ce qui est glissé ne donne pas son contenu : prends-le depuis \
                                 l'explorateur de fichiers";

/// **L'adresse d'un fichier de cet appareil**, si ce glisser en porte une.
pub(super) fn fichier_annonce(objet: &IDataObject) -> Option<PathBuf> {
    adresse_large(objet, formats::format_enregistre("UniformResourceLocatorW"))
        .and_then(|a| chemin_de_windows(&a))
}

/// **Le fichier que l'éditeur livre**, sous son vrai chemin s'il s'en montre digne, sinon ses octets seuls.
pub(super) fn recolter(objet: &IDataObject, annonce: PathBuf) -> Option<Moisson> {
    let (nom, contenu) = copie_livree(objet)?;
    let glisses = combien_de_vscode(&donnees(objet));
    let mut moisson = Moisson {
        remarque: (glisses > 1).then(|| LE_PREMIER_SEUL.to_string()),
        ..Moisson::default()
    };
    if est_celui_ci(&annonce, &contenu) {
        moisson.chemins = vec![annonce];
    } else {
        moisson.recus = vec![Recu::nouveau(&nom, contenu)?];
    }
    Some(moisson)
}

/// **Le fichier annoncé est-il celui de la copie ?**
fn est_celui_ci(annonce: &Path, contenu: &[u8]) -> bool {
    si_c_est_ici(annonce, |ici| sans_lien(ici) && meme_contenu(ici, contenu))
}

/// **Rien ne se regarde avant qu'on sache que c'est ici** : `regarder` n'est appelé que sur un disque de cet appareil.
fn si_c_est_ici(chemin: &Path, regarder: impl FnOnce(&Path) -> bool) -> bool {
    sur_un_disque_d_ici(chemin) && regarder(chemin)
}

/// **Cette lettre est-elle un disque de cet appareil ?** Un lecteur réseau, ou une lettre qui en remplace une autre, se
/// nomme autrement dans la table de Windows.
fn sur_un_disque_d_ici(chemin: &Path) -> bool {
    let Some(lecteur) = chemin.to_str().and_then(|c| c.get(..2)) else {
        return false;
    };
    let mut cible = [0u16; 512];
    // SAFETY : le nom et le tampon vivent pendant l'appel, qui connaît la taille du tampon.
    let ecrit = unsafe { QueryDosDeviceW(&HSTRING::from(lecteur), Some(&mut cible)) };
    ecrit > 0 && String::from_utf16_lossy(&cible).starts_with(r"\Device\HarddiskVolume")
}

/// **Ce qu'il faut dire d'un glisser dont rien ne se pose** ; rien, s'il reste des adresses à suivre.
pub(super) fn refus(objet: &IDataObject, annonce: bool) -> Option<&'static str> {
    if annonce {
        return Some(UNE_ADRESSE_SEULE);
    }
    let donnees = donnees(objet);
    if donnees.is_empty() {
        return None;
    }
    let raison = chromium::refus(&donnees);
    let a_suivre = raison == chromium::ILLISIBLE && !formats::adresses_portees(objet).is_empty();
    (!a_suivre).then_some(raison)
}

fn donnees(objet: &IDataObject) -> Vec<u8> {
    let format = formats::format_enregistre("Chromium Web Custom MIME Data Format");
    formats::octets_du_format(objet, format)
}

/// Le nom et le contenu de la copie, lue avant que Chromium ne l'efface.
fn copie_livree(objet: &IDataObject) -> Option<(String, Vec<u8>)> {
    let attente: IDataObjectAsyncCapability = objet.cast().ok()?;
    // SAFETY : l'objet vit pendant tout l'appel, et l'opération commencée ici s'y finit.
    unsafe { attente.StartOperation(None) }.ok()?;
    let copie = fichiers_reels(objet).into_iter().next();
    let lue = copie.and_then(|chemin| {
        let petite = std::fs::metadata(&chemin).ok()?.len() <= OCTETS_MAX as u64;
        let nom = chemin.file_name()?.to_string_lossy().into_owned();
        Some((nom, petite.then(|| std::fs::read(&chemin).ok())??))
    });
    // SAFETY : la même opération, finie ; son résultat ne change plus rien pour nous.
    let _ = unsafe { attente.EndOperation(S_OK, None, DROPEFFECT_COPY.0) };
    lue
}

#[cfg(test)]
mod tests;
