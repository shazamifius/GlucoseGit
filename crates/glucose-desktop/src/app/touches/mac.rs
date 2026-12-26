//! **Le clavier d'un Mac, ramené à celui de Glucose** (🐞 374, fiche 594) — à la porte d'entrée, une seule fois : tout le
//! reste du code lit « Ctrl » et n'a pas à savoir sur quelle machine il est.
//!
//! # MAC-1 — ce que la porte change
//!
//! * **`Cmd` est la touche des raccourcis** : elle arrive comme `Ctrl`. Le vrai `Ctrl` reste lu aussi : le système garde
//!   `Cmd+H` et `Cmd+Q` pour lui, et la Time Machine s'ouvre alors par `Ctrl+H` (`Accord::dire` le dit).
//! * **`Ctrl` et un clic est un clic droit**, partout sur un Mac — `winit` donne l'appui tel quel, gauche.
//! * **`Option` écrit** : sur un clavier français, `{`, `[`, `|`, `\` et `~` ne se tapent pas autrement. Pendant une saisie,
//!   un caractère fait avec elle s'écrit ; hors d'une saisie, elle est l'`Alt` des raccourcis, et la touche se lit sans elle
//!   (`Option+F` donne `ƒ`, qui ne désigne aucune commande).
//! * **Dans un texte**, `Option` et une flèche vont d'un mot, `Cmd` et une flèche au bout de la ligne ou du texte.
//!
//! Tout est pur et se joue sur n'importe quelle machine. *Personne ne l'a vu sur un vrai Mac.*

use winit::event::{ElementState, MouseButton};
use winit::keyboard::ModifiersState;
#[cfg(any(target_os = "macos", test))]
use winit::keyboard::{Key, NamedKey};

/// Ce que la porte retient entre deux évènements.
#[derive(Debug, Default)]
pub struct Porte {
    /// Le vrai `Ctrl` est tenu, sans `Cmd`.
    ctrl_seul: bool,
    /// Un appui gauche a été lu comme un clic droit : son relâchement l'est aussi, `Ctrl` lâché ou non.
    clic_droit: bool,
}

/// Ce qu'on est en train d'écrire.
#[cfg(any(target_os = "macos", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnEcrit {
    Rien,
    /// Un nom, une recherche, le champ d'une question.
    Champ,
    /// Le texte d'un nœud.
    Texte,
}

impl Porte {
    /// Les modificateurs que le système donne, tels que Glucose les lit.
    pub fn modificateurs(&mut self, etat: ModifiersState) -> ModifiersState {
        self.ctrl_seul = etat.control_key() && !etat.super_key();
        let mut lus = etat - ModifiersState::SUPER;
        lus.set(
            ModifiersState::CONTROL,
            etat.control_key() || etat.super_key(),
        );
        lus
    }

    /// Le bouton que Glucose lit, et si `Ctrl` a servi à le dire : il ne modifie alors plus rien.
    pub fn bouton(&mut self, bouton: MouseButton, etat: ElementState) -> (MouseButton, bool) {
        if bouton != MouseButton::Left {
            return (bouton, false);
        }
        let droit = match etat {
            ElementState::Pressed => {
                self.clic_droit = self.ctrl_seul;
                self.clic_droit
            }
            ElementState::Released => std::mem::take(&mut self.clic_droit),
        };
        match droit {
            true => (MouseButton::Right, true),
            false => (bouton, false),
        }
    }
}

/// **Une frappe** : la touche telle qu'elle écrit, la même sans aucun modificateur, les modificateurs déjà lus par la
/// [`Porte`]. Rend la touche et les modificateurs que Glucose doit lire.
#[cfg(any(target_os = "macos", test))]
pub fn frappe(
    touche: &Key,
    sans_rien: &Key,
    mods: ModifiersState,
    on_ecrit: OnEcrit,
) -> (Key, ModifiersState) {
    let (cmd, option) = (mods.control_key(), mods.alt_key());
    let sans = |m: ModifiersState| mods - m;
    let telle = (touche.clone(), mods);
    match (on_ecrit, touche) {
        (OnEcrit::Rien, _) if option && !cmd => (sans_rien.clone(), mods),
        (OnEcrit::Rien, _) => telle,
        (_, Key::Character(_) | Key::Dead(_) | Key::Named(NamedKey::Space)) if option && !cmd => {
            (touche.clone(), sans(ModifiersState::ALT))
        }
        (OnEcrit::Champ, _) => telle,
        (OnEcrit::Texte, Key::Named(n)) => match n {
            NamedKey::ArrowLeft | NamedKey::ArrowRight | NamedKey::Backspace | NamedKey::Delete
                if option && !cmd =>
            {
                (
                    touche.clone(),
                    sans(ModifiersState::ALT) | ModifiersState::CONTROL,
                )
            }
            NamedKey::ArrowLeft if cmd => {
                (Key::Named(NamedKey::Home), sans(ModifiersState::CONTROL))
            }
            NamedKey::ArrowRight if cmd => {
                (Key::Named(NamedKey::End), sans(ModifiersState::CONTROL))
            }
            NamedKey::ArrowUp if cmd => (Key::Named(NamedKey::Home), mods),
            NamedKey::ArrowDown if cmd => (Key::Named(NamedKey::End), mods),
            _ => telle,
        },
        (OnEcrit::Texte, _) => telle,
    }
}

#[cfg(test)]
#[path = "mac_tests.rs"]
mod tests;
