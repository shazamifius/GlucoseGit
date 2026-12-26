//! **Les touches, telles que winit les donne sous Android**, ramenées à ce qu'elles sont ailleurs.

pub mod mac;

use winit::keyboard::{Key, NamedKey};
#[cfg(any(target_os = "android", test))]
use winit::{
    event::ElementState,
    keyboard::{KeyCode, ModifiersState, PhysicalKey},
};

/// **Une touche porte son nom, même quand elle écrit.** La table des claviers d'Android rend un
/// caractère à Entrée, à Tab et à la barre d'espace : winit 0.30 les donne alors pour des lettres,
/// et d'un clavier branché à une tablette aucune question n'entendait Entrée.
pub(crate) fn touche_nommee(touche: &Key) -> Key {
    let Key::Character(c) = touche else {
        return touche.clone();
    };
    Key::Named(match c.as_str() {
        "\n" | "\r" => NamedKey::Enter,
        "\t" => NamedKey::Tab,
        " " => NamedKey::Space,
        _ => return touche.clone(),
    })
}

/// **Les modificateurs qu'une touche fait changer** (fiche 171 § 4). Sous Android, winit 0.30
/// n'envoie jamais `ModifiersChanged` : Ctrl, Maj, Alt et Méta n'y existaient pas, et aucun
/// raccourci ne marchait d'un clavier branché à une tablette — Ctrl+V tapait un « v ». Leurs
/// appuis et relâchements les disent ; le focus perdu les efface, comme ailleurs.
#[cfg(any(target_os = "android", test))]
pub(crate) fn modificateurs_suivis(
    etat: ModifiersState,
    touche: &PhysicalKey,
    appui: ElementState,
) -> ModifiersState {
    let drapeau = match touche {
        PhysicalKey::Code(KeyCode::ControlLeft | KeyCode::ControlRight) => ModifiersState::CONTROL,
        PhysicalKey::Code(KeyCode::ShiftLeft | KeyCode::ShiftRight) => ModifiersState::SHIFT,
        PhysicalKey::Code(KeyCode::AltLeft | KeyCode::AltRight) => ModifiersState::ALT,
        PhysicalKey::Code(KeyCode::SuperLeft | KeyCode::SuperRight) => ModifiersState::SUPER,
        _ => return etat,
    };
    let mut etat = etat;
    etat.set(drapeau, appui == ElementState::Pressed);
    etat
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Entrée, Tab et l'espace gardent leur nom** quand Android les écrit ; une lettre reste une
    /// lettre, une touche déjà nommée ne change pas.
    #[test]
    fn touche_246_ce_qu_android_ecrit_garde_son_nom() {
        for (ecrit, nom) in [
            ("\n", NamedKey::Enter),
            ("\r", NamedKey::Enter),
            ("\t", NamedKey::Tab),
            (" ", NamedKey::Space),
        ] {
            assert_eq!(
                touche_nommee(&Key::Character(ecrit.into())),
                Key::Named(nom)
            );
        }
        for telle in [
            Key::Character("n".into()),
            Key::Character("\u{a0}".into()),
            Key::Named(NamedKey::Backspace),
        ] {
            assert_eq!(touche_nommee(&telle), telle);
        }
    }

    /// **Ctrl, Maj, Alt et Méta se suivent à leurs touches**, et rien d'autre ne les change :
    /// Ctrl appuyé puis V, c'est Ctrl+V au téléphone (fiche 171 § 4).
    #[test]
    fn android_les_modificateurs_se_suivent_a_leurs_touches() {
        let touche =
            |etat, code, appui| modificateurs_suivis(etat, &PhysicalKey::Code(code), appui);
        let vide = ModifiersState::empty();
        let ctrl = touche(vide, KeyCode::ControlRight, ElementState::Pressed);
        assert_eq!(ctrl, ModifiersState::CONTROL);
        assert_eq!(touche(ctrl, KeyCode::KeyV, ElementState::Pressed), ctrl);
        let maj = touche(ctrl, KeyCode::ShiftLeft, ElementState::Pressed);
        assert_eq!(maj, ModifiersState::CONTROL | ModifiersState::SHIFT);
        assert_eq!(
            touche(maj, KeyCode::ControlLeft, ElementState::Released),
            ModifiersState::SHIFT
        );
        let tout = [KeyCode::AltLeft, KeyCode::SuperRight]
            .into_iter()
            .fold(vide, |e, c| touche(e, c, ElementState::Pressed));
        assert_eq!(tout, ModifiersState::ALT | ModifiersState::SUPER);
    }
}
