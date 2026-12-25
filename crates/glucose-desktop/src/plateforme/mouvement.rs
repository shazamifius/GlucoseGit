//! **Le mouvement réduit** (GIF-3, fiche 159 § 8) : le réglage du système qui demande moins
//! d'animations — les GIF restent alors sur la toile qu'ils montrent. Relu au lancement, puis
//! chaque fois que la fenêtre revient au premier plan : c'est là qu'on revient d'avoir changé le
//! réglage. Linux : le portail du bureau (`org.freedesktop.appearance`, `reduced-motion`), sinon
//! l'interrupteur de GNOME ; Windows : `SPI_GETCLIENTAREAANIMATION` ; le Mac : « réduire les
//! animations » (`NSWorkspace`) ; Android : le lecteur que son pont Java installe
//! (`ValueAnimator.areAnimatorsEnabled`, `glucose-android`).

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};

static REDUIT: AtomicBool = AtomicBool::new(false);
static REVEIL: Mutex<Option<super::Reveil>> = Mutex::new(None);

/// **Le système demande-t-il moins de mouvement ?** Faux tant qu'il n'a rien dit.
pub fn reduit() -> bool {
    REDUIT.load(Relaxed)
}

/// De quoi réveiller la boucle quand le réglage change, donné au lancement ; puis sa lecture.
pub fn brancher(reveil: super::Reveil) {
    *REVEIL.lock().unwrap_or_else(PoisonError::into_inner) = Some(reveil);
    relire();
}

/// **Relit le réglage sur un fil** : le portail répond en quelques millisecondes, jamais sur le
/// fil qui dessine.
pub fn relire() {
    let _ = std::thread::Builder::new()
        .name("mouvement".into())
        .spawn(|| {
            if let Some(reduit) = natif::lire() {
                poser(reduit);
            }
        });
}

/// Ce que le système vient de dire. Privé : à tout le processus, une épreuve qui le posait
/// faisait tomber celles qui le lisaient au même instant (🐞 134, fiche 368).
fn poser(reduit: bool) {
    if REDUIT.swap(reduit, Relaxed) == reduit {
        return;
    }
    crate::dire!(
        "[Glucose] mouvement réduit : {}",
        if reduit { "oui" } else { "non" }
    );
    if let Some(reveil) = REVEIL
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
    {
        reveil();
    }
}

#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
mod natif {
    /// Le portail d'abord (xdg-desktop-portal 1.21, janvier 2026 : `1` demande moins de
    /// mouvement) ; un portail plus ancien n'a pas la clé, l'interrupteur de GNOME la remplace.
    pub fn lire() -> Option<bool> {
        use super::super::dbus::{valeur::Valeur, Bus};
        let mut bus = Bus::session().ok()?;
        match bus.reglage("org.freedesktop.appearance", "reduced-motion") {
            Ok(Valeur::U32(valeur)) => Some(valeur == 1),
            _ => match bus.reglage("org.gnome.desktop.interface", "enable-animations") {
                Ok(Valeur::Booleen(anime)) => Some(!anime),
                _ => None,
            },
        }
    }
}

#[cfg(windows)]
mod natif {
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };

    /// « Afficher les animations dans Windows » (Accessibilité, Effets visuels).
    pub fn lire() -> Option<bool> {
        let mut anime = windows::core::BOOL::default();
        let ou = std::ptr::from_mut(&mut anime).cast();
        let sans_rien_ecrire = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
        // SAFETY: pour cette question, Windows écrit un `BOOL` : `ou` pointe sur `anime`, qui en est un, local
        // et vivant pendant l'appel.
        unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(ou), sans_rien_ecrire) }
            .ok()?;
        Some(!anime.as_bool())
    }
}

#[cfg(target_os = "macos")]
mod natif {
    /// « Réduire les animations » (Accessibilité, Affichage).
    pub fn lire() -> Option<bool> {
        let espace = objc2_app_kit::NSWorkspace::sharedWorkspace();
        Some(espace.accessibilityDisplayShouldReduceMotion())
    }
}

#[cfg(target_os = "android")]
pub use natif::installer;

#[cfg(target_os = "android")]
mod natif {
    use std::sync::OnceLock;

    /// Ce qui lit le réglage par Java : seul le pont du téléphone sait parler à Java.
    static LECTEUR: OnceLock<fn() -> Option<bool>> = OnceLock::new();

    /// Le pont Java donne son lecteur, avant le lancement.
    pub fn installer(lecteur: fn() -> Option<bool>) {
        let _ = LECTEUR.set(lecteur);
    }

    pub fn lire() -> Option<bool> {
        LECTEUR.get().and_then(|lire| lire())
    }
}

#[cfg(test)]
mod tests {
    /// **Sur un bureau qui a son portail** (pas la CI) : la lecture rend une réponse — vérifié le
    /// 25/11 sous niri, portail en version 2 (sans la clé : l'interrupteur de GNOME répond).
    #[test]
    fn gif_3_le_portail_repond() {
        #[cfg(target_os = "linux")]
        if !crate::plateforme::dbus::tests::bureau_present() {
            return;
        }
        let lu = super::natif::lire();
        crate::dire!("[Glucose] mouvement réduit, lu : {lu:?}");
        assert!(lu.is_some(), "le portail doit répondre");
    }
}
