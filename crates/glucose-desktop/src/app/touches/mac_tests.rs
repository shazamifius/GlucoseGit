//! La porte d'un Mac, jouée sur n'importe quelle machine : les frappes et les clics d'un Mac, et ce que Glucose en lit.

use super::*;
use crate::interactions::text_edit::keys::Command;
use glucose_core::text::selection::{Direction, Motion};

const CMD: ModifiersState = ModifiersState::SUPER;
const CTRL: ModifiersState = ModifiersState::CONTROL;
const MAJ: ModifiersState = ModifiersState::SHIFT;
const OPTION: ModifiersState = ModifiersState::ALT;
const RIEN: ModifiersState = ModifiersState::empty();

fn lettre(c: &str) -> Key {
    Key::Character(c.into())
}

/// `Cmd` est `Ctrl` ; le vrai `Ctrl` le reste ; rien d'autre ne change.
#[test]
fn mac_374_cmd_est_la_touche_des_raccourcis() {
    let lu = |m| Porte::default().modificateurs(m);
    assert_eq!(lu(CMD), CTRL);
    assert_eq!(lu(CMD | MAJ | OPTION), CTRL | MAJ | OPTION);
    assert_eq!(lu(CTRL), CTRL);
    assert_eq!(lu(CTRL | CMD), CTRL);
    assert_eq!(lu(MAJ | OPTION), MAJ | OPTION);
    assert_eq!(lu(RIEN), RIEN);
}

/// `Ctrl` et un clic : un clic droit, dont le relâchement suit l'appui. `Cmd` et un clic : le clic qui ajoute.
#[test]
fn mac_374_ctrl_et_un_clic_est_un_clic_droit() {
    use ElementState::{Pressed, Released};
    use MouseButton::{Left, Middle, Right};
    let mut p = Porte::default();
    p.modificateurs(CTRL);
    assert_eq!(p.bouton(Left, Pressed), (Right, true));
    p.modificateurs(RIEN);
    assert_eq!(p.bouton(Left, Released), (Right, true), "Ctrl lâché avant");
    assert_eq!(p.bouton(Left, Pressed), (Left, false), "le clic d'après");
    p.modificateurs(CTRL);
    assert_eq!(p.bouton(Left, Released), (Left, false), "Ctrl pris après");
    assert_eq!(p.bouton(Middle, Pressed), (Middle, false));
    for m in [CMD, CMD | CTRL] {
        p.modificateurs(m);
        assert_eq!(p.bouton(Left, Pressed), (Left, false), "{m:?}");
        assert_eq!(p.bouton(Left, Released), (Left, false), "{m:?}");
    }
}

/// Ce que l'écriture d'un nœud fait d'une frappe de Mac.
fn dans_un_texte(touche: &Key, tenus: ModifiersState, ecrit: Option<&str>) -> Option<Command> {
    let mods = Porte::default().modificateurs(tenus);
    let (touche, mods) = frappe(touche, &lettre("5"), mods, OnEcrit::Texte);
    Command::of(&touche, &mods, ecrit).map(|(c, _)| c)
}

/// **`{` s'écrit** : sur un clavier français, `Option` est le seul moyen. `Cmd+Z` annule, et n'écrit pas « z ».
#[test]
fn mac_374_option_ecrit_et_cmd_commande() {
    for c in ["{", "[", "|", "\\", "~", "«"] {
        assert_eq!(
            dans_un_texte(&lettre(c), OPTION, Some(c)),
            Some(Command::Insert(c.into()))
        );
        let maj = dans_un_texte(&lettre(c), OPTION | MAJ, Some(c));
        assert_eq!(maj, Some(Command::Insert(c.into())), "avec Maj");
    }
    let espace = dans_un_texte(&Key::Named(NamedKey::Space), OPTION, Some("\u{a0}"));
    assert!(matches!(espace, Some(Command::Insert(_))), "{espace:?}");
    assert_eq!(
        dans_un_texte(&lettre("z"), CMD, Some("z")),
        Some(Command::Undo)
    );
    assert_eq!(
        dans_un_texte(&lettre("v"), CMD, Some("v")),
        Some(Command::Paste)
    );
}

/// `Option` et une flèche : un mot. `Cmd` et une flèche : le bout de la ligne, ou du texte.
#[test]
fn mac_374_les_fleches_d_un_texte() {
    use Direction::{Backward, Forward};
    use NamedKey::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Backspace, Delete};
    for (touche, tenus, voulu) in [
        (ArrowLeft, OPTION, Command::Move(Motion::Word, Backward)),
        (ArrowRight, OPTION, Command::Move(Motion::Word, Forward)),
        (Backspace, OPTION, Command::Delete(Motion::Word, Backward)),
        (Delete, OPTION, Command::Delete(Motion::Word, Forward)),
        (ArrowLeft, CMD, Command::MoveVisualEdge(Backward)),
        (ArrowRight, CMD | MAJ, Command::MoveVisualEdge(Forward)),
        (ArrowUp, CMD, Command::Move(Motion::DocEdge, Backward)),
        (ArrowDown, CMD, Command::Move(Motion::DocEdge, Forward)),
        (ArrowLeft, RIEN, Command::Move(Motion::Char, Backward)),
    ] {
        let lu = dans_un_texte(&Key::Named(touche), tenus, None);
        assert_eq!(lu, Some(voulu), "{touche:?} {tenus:?}");
    }
}

/// Hors d'une saisie, `Option` est l'`Alt` des raccourcis, et la touche se lit sans elle ; dans un champ, elle écrit.
#[test]
fn mac_374_option_f_cadre_tout() {
    let lu = |ou| frappe(&lettre("ƒ"), &lettre("f"), OPTION, ou);
    assert_eq!(lu(OnEcrit::Rien), (lettre("f"), OPTION));
    assert_eq!(lu(OnEcrit::Champ), (lettre("ƒ"), RIEN));
    let gauche = Key::Named(NamedKey::ArrowLeft);
    let telle = (gauche.clone(), OPTION);
    assert_eq!(
        frappe(&gauche, &gauche, OPTION, OnEcrit::Champ),
        telle,
        "les pastilles d'une question gardent Alt"
    );
    let cmd = frappe(&lettre("z"), &lettre("z"), CTRL, OnEcrit::Rien);
    assert_eq!(cmd, (lettre("z"), CTRL));
}

/// La porte sait ce qu'on écrit.
#[test]
fn mac_374_la_porte_sait_ou_l_on_ecrit() {
    let mut app = crate::app::GlucoseApp::new();
    assert_eq!(app.on_ecrit(), OnEcrit::Rien);
    app.start_text_edit("welcome-card".into(), "un texte".into());
    assert_eq!(app.on_ecrit(), OnEcrit::Texte);
    app.commit_editing();
    app.executer(crate::commandes::Commande::Palette);
    assert_eq!(app.on_ecrit(), OnEcrit::Champ);
}
