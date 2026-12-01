//! Un geste encore ouvert, et l'histoire qu'on écrit sous lui (graine 7548, fiche 230 § 4).

use super::gestes_tests::Geste as G;
use super::jouer;
use winit::event::MouseButton::Left;
use winit::keyboard::{Key, ModifiersState};

/// La graine 7548 : la flèche se trace (bouton tenu, le geste du journal ouvert) quand `Ctrl+Alt+G`
/// groupe et ferme ce geste ; l'instantané déjà posé contenait la flèche, que la Time Machine
/// rejouait par-dessus : « arrow-4 » deux fois.
#[test]
fn singe_230_un_instantane_pendant_le_trace_ne_double_pas_la_fleche() {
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

/// La graine 7548, après la première réparation : la flèche est terminée par `Ctrl+Alt+H`, mais
/// l'instantané posé pendant son tracé la contenait déjà — la Time Machine, qui rejoue le geste de
/// la flèche par-dessus, la montrait deux fois.
#[test]
fn singe_230_un_instantane_ne_se_pose_pas_sous_un_geste_ouvert() {
    use winit::keyboard::NamedKey;
    let lettre = |c: &str| G::Touche(Key::Character(c.into()));
    let note = r#"{"texte":"Une note du singe"}"#;
    let domaine = r#"{"nouveau":"eau","ids":["img-2"]}"#;
    let gestes = [
        G::Deposer(233, 165),
        G::Aller(761.96, 370.36),
        lettre("a"),
        G::Tenir(ModifiersState::CONTROL | ModifiersState::ALT),
        G::Deposer(337, 198),
        G::Appuyer(Left),
        G::Outil("glucose_noter", note.into()),
        lettre("h"),
        lettre("a"),
        G::Outil("glucose_poser_domaine", domaine.into()),
        G::Touche(Key::Named(NamedKey::ArrowRight)),
        G::Outil("glucose_noter", note.into()),
        G::Aller(188.42, 160.33),
        G::Appuyer(Left),
    ];
    if let Some(c) = jouer(&gestes) {
        panic!("{} : {}", c.regle, c.detail);
    }
}

/// La graine 10348 : `Maj+R` ouvre la roue de couleur, dont la molette règle la clarté — un geste
/// qui reste ouvert tant que la roue l'est. Le singe comparait le document sans la fermer : ce
/// geste-là n'était pas encore défaisable, et `Ctrl+Z` jusqu'au bout rendait un document
/// déplacé. Les règles de la fin valident la roue, comme la main qui appuie sur Entrée.
#[test]
fn singe_230_la_roue_ouverte_est_validee_avant_de_comparer() {
    let gestes = [
        G::Tenir(ModifiersState::SHIFT),
        G::Touche(Key::Character("r".into())),
        G::Aller(68.70, 104.23),
        G::Appuyer(Left),
        G::Aller(674.57, 391.49),
        G::Appuyer(Left),
        G::Molette(1.214_822_9),
    ];
    if let Some(c) = jouer(&gestes) {
        panic!("{} : {}", c.regle, c.detail);
    }
}

/// La graine 31582 (le singe joue les commandes de la palette) : huit gestes dont une commande. Seule,
/// la réduction passe : la chute n'est rejouée que par une suite de graines depuis 31061 (fiche 230 § 5).
#[test]
fn singe_230_une_commande_de_la_palette_se_defait_en_entier() {
    let lettre = |c: &str| G::Touche(Key::Character(c.into()));
    let gestes = [
        G::Tenir(ModifiersState::CONTROL),
        G::Deposer(306, 242),
        G::Commande(856),
        G::Aller(573.42, 381.03),
        lettre(")"),
        G::Appuyer(Left),
        G::Aller(748.18, 502.61),
        G::Appuyer(Left),
    ];
    if let Some(c) = jouer(&gestes) {
        panic!("{} : {}", c.regle, c.detail);
    }
}
