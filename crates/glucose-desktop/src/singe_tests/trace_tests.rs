//! Une commande pressée pendant qu'une flèche se trace (graine 7548, fiche 230 § 4).

use super::gestes_tests::Geste as G;
use super::jouer;
use winit::event::MouseButton::Left;
use winit::keyboard::{Key, ModifiersState};

/// La graine 7548 : la flèche se trace (bouton tenu, le geste du journal ouvert) quand `Ctrl+Alt+G`
/// groupe — le groupement fermait le geste de la flèche, qui entrait deux fois dans l'histoire ;
/// la Time Machine montrait ensuite « arrow-4 » deux fois.
#[test]
fn singe_230_une_commande_arrete_le_trace_de_la_fleche() {
    let lettre = |c: &str| G::Touche(Key::Character(c.into()));
    let note = r#"{"texte":"Une note du singe"}"#;
    let gestes = [
        G::Deposer(233, 165),
        G::Aller(761.96, 370.36),
        lettre("a"),
        G::Tenir(ModifiersState::CONTROL | ModifiersState::ALT),
        G::Deposer(337, 198),
        G::Appuyer(Left),
        lettre("h"),
        lettre("a"),
        lettre("g"),
        G::Aller(639.14, 542.08),
        G::Deposer(224, 180),
        G::Outil("glucose_noter", note.into()),
        G::Aller(188.42, 160.33),
        G::Appuyer(Left),
    ];
    if let Some(c) = jouer(&gestes) {
        panic!("{} : {}", c.regle, c.detail);
    }
}
