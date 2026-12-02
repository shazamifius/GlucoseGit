//! Les membranes que le singe a fait tourner en rond (graine 328, fiche 230 § 4).

use super::coherence_tests::incoherence;
use super::gestes_tests::Geste as G;
use crate::app::GlucoseApp;
use winit::event::MouseButton::Left;
use winit::keyboard::{Key, ModifiersState, NamedKey};

/// La graine 328 : une membrane dupliquée sur place (`Ctrl+Alt+D`), tout choisi, puis aligné
/// (`Ctrl+Alt+↑`) — les deux membranes, de même boîte, entraient chacune dans l'autre, et
/// `glucose_disposer` faisait déborder la pile en descendant ce cycle.
#[test]
fn singe_230_deux_membranes_de_meme_boite_ne_tournent_pas_en_rond() {
    let mut app = GlucoseApp::new();
    let pose = r#"{"id":"m0","titre":"Bulle","x":833.48,"y":765.81}"#;
    let ctrl_alt = ModifiersState::CONTROL | ModifiersState::ALT;
    for g in [
        G::Outil("glucose_poser_membrane", pose.into()),
        G::Aller(940.53, 970.16),
        G::Appuyer(Left),
        G::Tenir(ctrl_alt),
        G::Lacher(Left),
        G::Touche(Key::Character("d".into())),
        G::Touche(Key::Character("a".into())),
        G::Touche(Key::Named(NamedKey::ArrowUp)),
    ] {
        g.jouer(&mut app);
    }
    let n = app.store.active_board().map_or(0, |b| b.annotations.len());
    assert_eq!(
        n, 3,
        "la membrane n'est plus dupliquée : l'épreuve serait aveugle"
    );
    assert_eq!(incoherence(&app.store.project), None);
}

/// La graine 4845 : `Ctrl+N` ouvre la question « nouveau document » ; le glisser commence sur
/// son bouton, et le relâchement des règles de la fin crée le document neuf — le départ doit
/// être ré-ancré, sans quoi le singe accuse à tort « Ctrl+Z jusqu'au bout ».
#[test]
fn singe_230_un_nouveau_document_cree_a_la_fin_recommence_le_depart() {
    use super::{contenu, regles_de_fin};
    let mut app = GlucoseApp::new();
    let depart = contenu(&app.store.project);
    for g in [
        G::Deposer(312, 300),
        G::Tenir(ModifiersState::CONTROL | ModifiersState::ALT),
        G::Touche(Key::Character("n".into())),
        G::Aller(597.70, 388.95),
        G::Appuyer(Left),
        G::Aller(694.69, 508.48),
    ] {
        g.jouer(&mut app);
    }
    assert_eq!(
        regles_de_fin(&mut app, Some(&depart)).map(|c| c.detail),
        None
    );
}
