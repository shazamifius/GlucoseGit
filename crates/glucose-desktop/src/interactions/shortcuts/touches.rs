//! **Une touche du clavier, telle qu'un accord la nomme** : ce que winit en dit, traduit pour les raccourcis.

use glucose_core::raccourcis::{Nommee, Touche};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey, SmolStr};

/// Le chiffre que porte cette touche **physique**, quel que soit le clavier branché.
///
/// # Pourquoi la touche logique ne pouvait pas marcher, et pourquoi personne ne l'a vu
///
/// Sur un clavier **AZERTY**, la rangée du haut ne produit pas de chiffres sans `Maj` : la
/// touche marquée « 3 » rend `"`, celle marquée « 2 » rend `é`. Un raccourci qui attend
/// `Key::Character("3")` n'est donc **jamais** déclenché sur un clavier français — et pas
/// davantage sur un QWERTZ allemand ou un clavier russe.
///
/// Les tests ne pouvaient pas l'attraper : ils appellent le routage avec un caractère qu'ils
/// fabriquent eux-mêmes, donc ils décrivent un clavier américain sans le dire. La suite était
/// verte, le geste n'existait pas. C'est ce qui est arrivé aux prédicats de flèche, qui
/// tiennent les chiffres `1` à `6` depuis leur écriture sans que personne n'ait pu s'en
/// servir, puis aux signets de vue le jour de leur livraison.
///
/// # Ce que cette fonction répare, au-delà des signets
///
/// Un raccourci numérique est **positionnel** : ce que l'on vise est la touche *marquée* 3,
/// pas le caractère `3`. La lire sur `physical_key` dit exactement cela, et le pavé numérique
/// y répond de la même façon — ce que la fiche 14 § J.8 demandait déjà.
pub(super) fn chiffre_de_la_touche(physique: PhysicalKey) -> Option<char> {
    let PhysicalKey::Code(code) = physique else {
        return None;
    };
    Some(match code {
        KeyCode::Digit0 | KeyCode::Numpad0 => '0',
        KeyCode::Digit1 | KeyCode::Numpad1 => '1',
        KeyCode::Digit2 | KeyCode::Numpad2 => '2',
        KeyCode::Digit3 | KeyCode::Numpad3 => '3',
        KeyCode::Digit4 | KeyCode::Numpad4 => '4',
        KeyCode::Digit5 | KeyCode::Numpad5 => '5',
        KeyCode::Digit6 | KeyCode::Numpad6 => '6',
        KeyCode::Digit7 | KeyCode::Numpad7 => '7',
        KeyCode::Digit8 | KeyCode::Numpad8 => '8',
        KeyCode::Digit9 | KeyCode::Numpad9 => '9',
        _ => return None,
    })
}

/// **La touche telle que les raccourcis la lisent** : les chiffres sur la touche **physique**,
/// et c'est tout l'objet de [`chiffre_de_la_touche`] — un raccourci numérique est positionnel.
pub(super) fn touche_des_raccourcis(physique: PhysicalKey, logique: &Key) -> Key {
    match chiffre_de_la_touche(physique) {
        Some(chiffre) => Key::Character(SmolStr::new(chiffre.to_string())),
        None => logique.clone(),
    }
}

/// **La touche d'un évènement**, pour un accord : une touche nommée, ou le caractère qu'elle
/// porte. Une touche que Glucose ne lie pas (une touche multimédia) n'en a pas.
pub(crate) fn touche_de(key: &Key) -> Option<Touche> {
    let nommee = match key {
        Key::Character(c) => {
            let mut lettres = c.chars();
            return match (lettres.next(), lettres.next()) {
                (Some(c), None) => Some(Touche::du_caractere(c)),
                _ => None,
            };
        }
        Key::Named(n) => n,
        _ => return None,
    };
    Some(Touche::Nommee(match nommee {
        NamedKey::Space => Nommee::Espace,
        NamedKey::Escape => Nommee::Echap,
        NamedKey::Enter => Nommee::Entree,
        NamedKey::Tab => Nommee::Tab,
        NamedKey::Delete => Nommee::Suppr,
        NamedKey::Backspace => Nommee::Effacer,
        NamedKey::ArrowLeft => Nommee::Gauche,
        NamedKey::ArrowRight => Nommee::Droite,
        NamedKey::ArrowUp => Nommee::Haut,
        NamedKey::ArrowDown => Nommee::Bas,
        NamedKey::Home => Nommee::Debut,
        NamedKey::End => Nommee::Fin,
        NamedKey::PageUp => Nommee::PageHaut,
        NamedKey::PageDown => Nommee::PageBas,
        autre => return touche_de_fonction(autre),
    }))
}

/// `F1` à `F12` : les touches de fonction que winit nomme.
fn touche_de_fonction(n: &NamedKey) -> Option<Touche> {
    const F: [NamedKey; 12] = [
        NamedKey::F1,
        NamedKey::F2,
        NamedKey::F3,
        NamedKey::F4,
        NamedKey::F5,
        NamedKey::F6,
        NamedKey::F7,
        NamedKey::F8,
        NamedKey::F9,
        NamedKey::F10,
        NamedKey::F11,
        NamedKey::F12,
    ];
    let rang = F.iter().position(|f| f == n)?;
    Some(Touche::Nommee(Nommee::F(rang as u8 + 1)))
}
