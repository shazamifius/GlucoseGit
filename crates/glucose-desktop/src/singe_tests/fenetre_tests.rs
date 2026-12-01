//! La fenêtre des liens ouverte au milieu d'un geste (graine 7180, fiche 230 § 4).

use super::gestes_tests::Geste as G;
use super::jouer;
use winit::event::MouseButton::{Left, Middle};
use winit::keyboard::{Key, ModifiersState, NamedKey};

/// La graine 7180 : la flèche se trace encore (le bouton est tenu) quand `B` ouvre la fenêtre des
/// liens ; le pas suivant posait la pointe sur une copie de la fenêtre, et la flèche du document
/// visait une identité qui n'existe que là.
#[test]
fn singe_230_la_fenetre_des_liens_ne_s_ouvre_pas_sous_une_fleche_qu_on_trace() {
    let lettre = |c: &str| G::Touche(Key::Character(c.into()));
    let gestes = [
        G::Tenir(ModifiersState::SHIFT),
        G::Touche(Key::Named(NamedKey::F11)),
        G::Appuyer(Left),
        G::Aller(190.54, 274.67),
        G::Deposer(189, 233),
        G::Appuyer(Middle),
        G::Tenir(ModifiersState::empty()),
        lettre("a"),
        G::Aller(670.17, 681.09),
        G::Appuyer(Left),
        G::Lacher(Middle),
        G::Aller(272.19, 231.43),
        lettre("b"),
        G::Aller(767.08, 648.26),
    ];
    if let Some(c) = jouer(&gestes) {
        panic!("{} : {}", c.regle, c.detail);
    }
}

/// La graine 19618 : un bout de flèche est tenu (glisser) quand `B` ouvre la fenêtre des liens ; le
/// bout suivait la main sur les copies de la fenêtre, et la flèche du document visait « ⟨copie⟩ … ».
#[test]
fn singe_230_la_fenetre_des_liens_ne_s_ouvre_pas_sous_un_bout_tenu() {
    let lettre = |c: &str| G::Touche(Key::Character(c.into()));
    let gestes = [
        G::Deposer(239, 351),
        G::Aller(740.97, 537.05),
        lettre("a"),
        G::Appuyer(Left),
        G::Aller(268.18, 338.62),
        G::Appuyer(Left),
        G::Aller(179.25, 63.84),
        lettre("b"),
        G::Aller(348.74, 148.49),
    ];
    if let Some(c) = jouer(&gestes) {
        panic!("{} : {}", c.regle, c.detail);
    }
}
