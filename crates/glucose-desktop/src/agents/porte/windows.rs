//! **La porte sous Windows** : un tuyau nommé (*named pipe*), le canal local que Windows réserve
//! aux processus d'une même machine — et, ici, d'un même compte (AGENTS-2).
//!
//! * Il ne s'ouvre qu'au compte qui l'a créé : son descripteur de sécurité ne nomme que lui
//!   (`D:P(A;;GA;;;<son SID>)`), au lieu de la lecture laissée à tous par défaut ;
//! * il refuse les clients du réseau (`PIPE_REJECT_REMOTE_CLIENTS`) ;
//! * sa première instance exige que le nom soit libre (`FILE_FLAG_FIRST_PIPE_INSTANCE`) : un
//!   second Glucose ouvert ne prend pas la porte du premier ;
//! * et le relais, en se connectant, vérifie que le processus qui tient le tuyau est du même
//!   compte que lui ([`connecter`]) : un autre compte qui aurait pris le nom le premier ne
//!   recevrait rien de ce qu'un agent écrit.
//!
//! Une instance par connexion : sitôt un agent branché, la suivante attend le prochain.

use crate::agents::Boite;
use std::fs::File;
use std::os::windows::io::FromRawHandle;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, LocalFree, ERROR_NO_DATA, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL,
    INVALID_HANDLE_VALUE,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetTokenInformation, TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY,
    TOKEN_USER,
};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeServerProcessId, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};

/// Ce que le tampon d'une instance garde dans chaque sens. Une indication au système, qui
/// l'agrandit au besoin : elle ne borne pas un message.
const TAMPON: u32 = 64 * 1024;

/// **La porte ouverte** : le fil qui écoute vit autant qu'elle.
#[derive(Debug)]
pub struct Porte {
    nom: String,
    fermee: Arc<AtomicBool>,
}

/// Ce que fait une porte de chaque connexion, sur un fil à elle.
type Servir = Arc<dyn Fn(File) + Send + Sync>;

impl Porte {
    /// **Ouvre la porte des agents** sous ce nom — `None` si un autre la tient déjà, ou si
    /// Windows refuse.
    pub fn ouvrir(nom: &str, boite: Boite) -> Option<Self> {
        Self::ouvrir_pour(nom, move |flux| super::servir(&flux, &flux, &boite))
    }

    /// **Ouvre une porte sous ce nom**, et sert chaque connexion sur un fil à elle par `servir`.
    pub fn ouvrir_pour(nom: &str, servir: impl Fn(File) + Send + Sync + 'static) -> Option<Self> {
        // SAFETY: la pseudo-poignée du processus courant, toujours valide et jamais à fermer.
        let sid = sid_du_processus(unsafe { GetCurrentProcess() })?;
        let premiere = creer_une_instance(nom, &sid, true)?;
        let (n, s) = (nom.to_string(), sid);
        let fermee = Arc::new(AtomicBool::new(false));
        let (f, servir): (_, Servir) = (Arc::clone(&fermee), Arc::new(servir));
        // Une poignée n'est qu'un nombre pour passer d'un fil à l'autre ; elle n'appartient
        // qu'au fil qui écoute.
        let premiere = premiere.0 as isize;
        std::thread::Builder::new()
            .name("glucose-porte".into())
            .spawn(move || ecouter(&n, &s, HANDLE(premiere as *mut _), &f, &servir))
            .ok()?;
        Some(Self {
            nom: nom.to_string(),
            fermee,
        })
    }

    pub fn nom(&self) -> &str {
        &self.nom
    }
}

impl Drop for Porte {
    /// La porte qu'on ferme frappe elle-même pour réveiller le fil qui attend : il part sans
    /// créer d'instance suivante, et le nom se libère.
    fn drop(&mut self) {
        self.fermee.store(true, Ordering::SeqCst);
        let _ = super::tuyau::Tuyau::ouvrir(&self.nom);
    }
}

/// **Le nom de la porte des agents de ce compte** : un par utilisateur de la machine.
pub fn nom_par_defaut() -> Option<String> {
    nom_de_ce_compte("agents")
}

/// **Un tuyau propre à ce compte** : `\\.\pipe\glucose-<quoi>-<sid>`.
pub fn nom_de_ce_compte(quoi: &str) -> Option<String> {
    // SAFETY: comme dans `ouvrir_pour`, une pseudo-poignée toujours valide, jamais à fermer.
    let sid = sid_du_processus(unsafe { GetCurrentProcess() })?;
    Some(format!(r"\\.\pipe\glucose-{quoi}-{sid}"))
}

/// Attend une connexion sur chaque instance, et la sert sur un fil à elle.
fn ecouter(nom: &str, sid: &str, mut instance: HANDLE, fermee: &AtomicBool, servir: &Servir) {
    loop {
        // SAFETY: l'instance vient de `creer_une_instance` et n'est qu'à ce fil ; créée sans
        // `FILE_FLAG_OVERLAPPED`, elle s'attend sans `OVERLAPPED`.
        let branchee = a_frappe(unsafe { ConnectNamedPipe(instance, None) });
        if fermee.load(Ordering::SeqCst) {
            // SAFETY: l'instance n'a été confiée à aucun `File`, et le fil s'arrête ici : fermée
            // une seule fois.
            let _ = unsafe { CloseHandle(instance) };
            return;
        }
        let suivante = creer_une_instance(nom, sid, false);
        if branchee {
            // SAFETY: l'instance est à nous seuls, et le fichier la fermera.
            let flux = unsafe { File::from_raw_handle(instance.0) };
            let s = Arc::clone(servir);
            let _ = std::thread::Builder::new()
                .name("glucose-agent".into())
                .spawn(move || s(flux));
        } else {
            // SAFETY: pas de client, donc pas de `File` qui la tienne ; `instance` est remplacée ou
            // abandonnée juste après.
            let _ = unsafe { CloseHandle(instance) };
        }
        match suivante {
            Some(h) => instance = h,
            None => return,
        }
    }
}

/// **Quelqu'un a-t-il frappé à cette instance ?** Ce que rend `ConnectNamedPipe` : un client
/// branché pendant l'attente ; ou déjà là avant elle (`ERROR_PIPE_CONNECTED`) ; ou venu **et déjà
/// reparti** avant elle (`ERROR_NO_DATA`) — c'est ce que fait une fenêtre qui frappe à la porte
/// d'un document : se connecter, puis refermer (🐞 56, fiche 386). Sur un vrai Windows, la frappe
/// arrive souvent avant que ce fil n'attende — la CI de la bêta 14 l'a montré, Wine non : prise
/// pour « personne », elle était perdue (fiche 390). Un client reparti donne un flux fermé, que
/// celui qui sert lit vide.
fn a_frappe(connexion: windows::core::Result<()>) -> bool {
    match connexion {
        Ok(()) => true,
        Err(e) => [ERROR_PIPE_CONNECTED, ERROR_NO_DATA]
            .iter()
            .any(|c| e.code() == c.to_hresult()),
    }
}

/// Une instance du tuyau, qui ne s'ouvre qu'à ce compte.
fn creer_une_instance(nom: &str, sid: &str, premiere: bool) -> Option<HANDLE> {
    let sddl = HSTRING::from(format!("D:P(A;;GA;;;{sid})"));
    let mut descripteur = PSECURITY_DESCRIPTOR::default();
    // SAFETY: `sddl` vit pendant l'appel ; le descripteur que Windows alloue est à nous, rendu plus
    // bas par `LocalFree`.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &sddl,
            SDDL_REVISION_1,
            &mut descripteur,
            None,
        )
    }
    .ok()?;
    let attributs = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descripteur.0,
        bInheritHandle: false.into(),
    };
    let mut ouverture = PIPE_ACCESS_DUPLEX;
    if premiere {
        ouverture |= FILE_FLAG_FIRST_PIPE_INSTANCE;
    }
    let mode = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
    // SAFETY: le nom vit pendant l'appel ; `attributs` annonce sa taille, et son descripteur n'est
    // rendu qu'après.
    let h = unsafe {
        CreateNamedPipeW(
            &HSTRING::from(nom),
            ouverture,
            mode,
            PIPE_UNLIMITED_INSTANCES,
            TAMPON,
            TAMPON,
            0,
            Some(&attributs),
        )
    };
    // SAFETY: ce descripteur, alloué par la conversion plus haut, n'est rendu qu'ici ; le tuyau en
    // a gardé sa propre copie.
    unsafe { LocalFree(Some(HLOCAL(descripteur.0))) };
    (h != INVALID_HANDLE_VALUE && !h.is_invalid()).then_some(h)
}

/// **Se connecte à la porte**, et vérifie que celui qui la tient est de ce compte (AGENTS-2).
pub fn connecter(nom: &str) -> std::io::Result<super::tuyau::Tuyau> {
    let flux = super::tuyau::Tuyau::ouvrir(nom)?;
    let mut pid = 0u32;
    // SAFETY: `flux` tient sa poignée ouverte jusqu'à la fin de la fonction ; `pid` est à nous.
    unsafe { GetNamedPipeServerProcessId(flux.poignee(), &mut pid) }
        .map_err(std::io::Error::other)?;
    // SAFETY: aucun pointeur ; un processus déjà parti donne une erreur, et la poignée rendue est à
    // nous.
    let serveur = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        .map_err(std::io::Error::other)?;
    let le_sien = sid_du_processus(serveur);
    // SAFETY: ouverte juste au-dessus, elle n'est fermée qu'ici ; `le_sien` est un texte à part.
    let _ = unsafe { CloseHandle(serveur) };
    // SAFETY: une pseudo-poignée toujours valide, jamais à fermer.
    let le_mien = sid_du_processus(unsafe { GetCurrentProcess() });
    if le_sien.is_none() || le_sien != le_mien {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "la porte est tenue par un autre compte de cette machine",
        ));
    }
    Ok(flux)
}

/// **Le compte d'un processus**, en texte (`S-1-5-21-…`).
fn sid_du_processus(processus: HANDLE) -> Option<String> {
    let mut jeton = HANDLE::default();
    // SAFETY: l'appelant garde `processus` ouvert pendant l'appel ; `jeton` est à nous et reçoit la
    // poignée.
    unsafe { OpenProcessToken(processus, TOKEN_QUERY, &mut jeton) }.ok()?;
    let mut taille = 0u32;
    // SAFETY: sans tampon et avec une longueur nulle, Windows n'écrit que `taille`.
    let _ = unsafe { GetTokenInformation(jeton, TokenUser, None, 0, &mut taille) };
    // Des mots de huit octets : la structure porte un pointeur, qu'il faut lire aligné.
    let mut tampon = vec![0u64; (taille as usize).div_ceil(8)];
    // SAFETY: le tampon a au moins `taille` octets (arrondis au mot de huit au-dessus), et Windows
    // n'écrit pas au-delà.
    let lu = unsafe {
        GetTokenInformation(
            jeton,
            TokenUser,
            Some(tampon.as_mut_ptr().cast()),
            taille,
            &mut taille,
        )
    };
    // SAFETY: le jeton ouvert plus haut, fermé une seule fois et plus lu ensuite.
    let _ = unsafe { CloseHandle(jeton) };
    lu.ok()?;
    // SAFETY: Windows vient d'écrire une `TOKEN_USER` au début du tampon, aligné.
    let utilisateur = unsafe { &*tampon.as_ptr().cast::<TOKEN_USER>() };
    let mut texte = PWSTR::null();
    // SAFETY: le SID pointe dans `tampon`, qui vit jusqu'à la fin de la fonction ; `texte` reçoit
    // un bloc à nous.
    unsafe { ConvertSidToStringSidW(utilisateur.User.Sid, &mut texte) }.ok()?;
    // SAFETY: l'appel a réussi : `texte` est une chaîne finie par un zéro, rendue seulement à
    // l'instruction d'après.
    let sid = unsafe { texte.to_string() }.ok();
    // SAFETY: le bloc que `ConvertSidToStringSidW` a alloué, déjà copié dans `sid`, rendu une seule
    // fois.
    unsafe { LocalFree(Some(HLOCAL(texte.0.cast()))) };
    sid
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **🐞 56, la frappe déjà repartie** (fiche 390) : un client se connecte et referme avant que
    /// le serveur n'attende — ce qu'une fenêtre qui frappe fait d'ordinaire. La doc de
    /// `ConnectNamedPipe` ne dit pas ce qu'une instance neuve rend alors ; l'épreuve le demande
    /// au système, à la tâche Windows de la CI, et exige que la frappe soit vue.
    #[test]
    fn test_56_une_frappe_deja_repartie_reste_une_frappe() {
        let nom = format!(r"\\.\pipe\glucose-epreuve-frappe-{}", std::process::id());
        // SAFETY: une pseudo-poignée toujours valide, jamais à fermer.
        let sid = sid_du_processus(unsafe { GetCurrentProcess() }).expect("le compte");
        let instance = creer_une_instance(&nom, &sid, true).expect("l'instance");
        drop(super::super::tuyau::Tuyau::ouvrir(&nom).expect("frapper"));
        // SAFETY: l'instance, ouverte juste au-dessus sans `FILE_FLAG_OVERLAPPED`, n'est qu'à cette
        // épreuve.
        let connexion = unsafe { ConnectNamedPipe(instance, None) };
        let vu = format!("{connexion:?}");
        // SAFETY: aucun `File` ne tient cette instance ; elle est fermée ici, une seule fois.
        let _ = unsafe { CloseHandle(instance) };
        assert!(a_frappe(connexion), "la frappe repartie est perdue : {vu}");
    }

    /// **Une porte fermée n'écoute plus**, avant même qu'un visiteur ne passe : c'est elle qui a
    /// réveillé son fil. Un seul essai — sans ce réveil, le premier visiteur le ferait à sa place,
    /// et le second ne verrait plus rien.
    #[test]
    fn test_56_une_porte_fermee_n_ecoute_plus() {
        let nom = format!(r"\\.\pipe\glucose-epreuve-fermee-{}", std::process::id());
        let porte = Porte::ouvrir_pour(&nom, drop).expect("la porte");
        drop(porte);
        assert!(super::super::tuyau::Tuyau::ouvrir(&nom).is_err());
    }
}
