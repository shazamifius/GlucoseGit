//! **CEDER-1 — le fil qui dessine passe devant l'atelier.**
//!
//! # Ce que la chronique montrait sans pouvoir le nommer
//!
//! Depuis la mémoire par étages, les pires images d'un zoom portaient 21 à 34 ms sur un poste
//! qui n'en coûte d'ordinaire qu'un : `docks`, puis `relever`, juste après. C'est dans ce poste
//! que le magasin confie à l'atelier les niveaux à offrir, à reprendre ou à redécoder — et
//! qu'il **réveille ses ouvriers**, un par ordre.
//!
//! L'atelier lance un ouvrier par cœur sauf un, « pour que celui qui reste tienne la
//! cadence ». Mais rien ne réserve ce cœur : les ouvriers ont la priorité du fil qui dessine,
//! Windows dope un fil qu'on réveille — davantage encore dans l'application au premier plan
//! —, et les bandes que chaque image lance pour se composer attendent leur tour derrière eux.
//! Un tour, c'est un quantum de l'ordonnanceur : 16 à 31 ms.
//!
//! # Mesuré avant d'être cru (`bench_ceder`)
//!
//! Sur la machine de l'utilisateur (16 fils logiques, donc 15 ouvriers), une image de 2 ms
//! pendant que l'atelier est plein : **22,4 ms en médiane, 33,9 au p99** avec des ouvriers de
//! même priorité — les chiffres de sa chronique ; **2,7 ms en médiane, 3,4 au p99** quand ils
//! cèdent. La même image, le même travail d'atelier : seul l'ordre de passage change.
//!
//! # Ce qui est demandé au système, et pourquoi pas davantage
//!
//! Un cran sous la normale, et **pas de dopage au réveil** : l'ouvrier ne passe jamais devant
//! le fil qui dessine, ni devant ceux des autres applications — c'est la charte, qui veut que
//! Glucose se niche là où il reste des ressources, et ne dispute jamais une machine à Blender.
//! Pas plus bas : le mode « arrière-plan » de Windows baisse aussi la priorité des lectures et
//! des pages, et une photo qu'on vient de zoomer doit se décoder vite. Un fil qui cède n'est
//! pas un fil qui s'arrête : il prend tout ce que les autres laissent, et Windows relève
//! lui-même un fil qui attend depuis quatre secondes.
//!
//! # Linux et Android
//!
//! La priorité y est à chaque fil (`setpriority` sur soi) : dix crans sous celle de l'application. À un fil qui cède ainsi, le
//! noyau laisse un dixième du cœur qu'il dispute au fil qui dessine.
//!
//! **Le gain n'y est pas mesuré.** Sous Linux, `bench_ceder` donne la même image avec et sans (4,9 ms en médiane, sur huit
//! cœurs), et autant de décodages finis : l'ordonnanceur de Linux sert déjà vite un fil qui se réveille. C'est ce que
//! l'atelier promettait, tenu partout ; le gel d'un téléphone à l'ouverture a sans doute une autre cause (fiche 752). Sous
//! macOS, rien encore : ce sera une classe de service, `utility`.

/// Fait céder le fil courant au fil qui dessine — et aux autres applications. À appeler au
/// début d'un fil qui travaille pour plus tard : un ouvrier de l'atelier.
pub fn ceder_au_fil_qui_dessine() {
    natif::ceder();
}

/// Le fil courant cède-t-il ? Ce que le système en dit, pour que l'épreuve le lise au lieu de
/// le supposer. `None` là où l'on ne sait pas le demander.
pub fn cede() -> Option<bool> {
    natif::cede()
}

#[cfg(windows)]
mod natif {
    use windows::Win32::System::Threading::{
        GetCurrentThread, GetThreadPriority, GetThreadPriorityBoost, SetThreadPriority,
        SetThreadPriorityBoost, THREAD_PRIORITY_BELOW_NORMAL,
    };

    pub fn ceder() {
        // SAFETY: le pseudo-handle du fil courant : il ne s'ouvre ni ne se ferme. Un refus laisse le
        // fil à sa priorité — il travaille, simplement sans céder.
        let moi = unsafe { GetCurrentThread() };
        // SAFETY: le même pseudo-handle, celui du fil qui appelle, et une valeur de Windows.
        let _ = unsafe { SetThreadPriority(moi, THREAD_PRIORITY_BELOW_NORMAL) };
        // SAFETY: le même pseudo-handle, et un booléen.
        let _ = unsafe { SetThreadPriorityBoost(moi, true) };
    }

    pub fn cede() -> Option<bool> {
        // SAFETY: le pseudo-handle du fil courant ne s'ouvre ni ne se ferme.
        let moi = unsafe { GetCurrentThread() };
        // SAFETY: le même pseudo-handle, que l'appel ne fait que lire.
        let priorite = unsafe { GetThreadPriority(moi) };
        let mut sans_dopage = windows::core::BOOL::default();
        // SAFETY: le même pseudo-handle ; `sans_dopage` est local et du type que l'appel remplit.
        unsafe { GetThreadPriorityBoost(moi, &mut sans_dopage) }.ok()?;
        Some(priorite == THREAD_PRIORITY_BELOW_NORMAL.0 && sans_dopage.as_bool())
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
mod natif {
    /// Le poids d'un fil baisse d'un cinquième par cran : à dix, il pèse un dixième. C'est le cran qu'Android donne au travail
    /// de fond.
    const CRANS: i32 = 10;

    /// La priorité d'un fil, zéro étant le fil courant ; celle du processus est celle de son premier fil.
    fn politesse(fil: libc::id_t) -> i32 {
        // SAFETY: ne fait que lire ; un fil inconnu rend -1, et rien n'est écrit chez nous.
        unsafe { libc::getpriority(libc::PRIO_PROCESS, fil) }
    }

    fn du_processus() -> i32 {
        politesse(std::process::id())
    }

    pub fn ceder() {
        // SAFETY: trois nombres, et le fil courant seul. Un refus le laisse à sa priorité : il travaille, simplement sans céder.
        let _ = unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, du_processus() + CRANS) };
    }

    pub fn cede() -> Option<bool> {
        Some(politesse(0) > du_processus())
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
mod natif {
    pub fn ceder() {}

    pub fn cede() -> Option<bool> {
        None
    }
}

#[cfg(test)]
mod tests {
    /// Le système dit que le fil cède, une fois qu'on le lui a demandé — et pas avant : un
    /// fil neuf garde la priorité normale, celle du fil qui dessine.
    #[test]
    fn test_un_fil_qui_cede_le_dit_au_systeme() {
        let (avant, apres) = std::thread::spawn(|| {
            let avant = super::cede();
            super::ceder_au_fil_qui_dessine();
            (avant, super::cede())
        })
        .join()
        .expect("le fil d'épreuve");
        if cfg!(any(windows, target_os = "linux", target_os = "android")) {
            assert_eq!(avant, Some(false), "un fil neuf ne cède pas");
            assert_eq!(apres, Some(true));
        }
    }
}
