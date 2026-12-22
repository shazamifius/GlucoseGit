use crate::app::GlucoseApp;
use glucose_core::file_kind::{as_markdown, from_markdown};
use glucose_core::text::selection::Selection;
use glucose_core::types::Annotation;
use winit::keyboard::{Key, ModifiersState, NamedKey};

/// Un texte en cours d'écriture, le curseur juste après `apres`.
fn ecrire(texte: &str, apres: &str) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    let carte = Annotation::text("script", 0.0, 0.0, texte);
    app.store.add_annotation(&b, carte);
    app.start_text_edit("script".into(), texte.into());
    let ou = texte.find(apres).expect("présent") + apres.len();
    app.editing_session.as_mut().expect("ouverte").selection = Selection::at(ou);
    app
}

fn frapper(app: &mut GlucoseApp, touche: NamedKey, mods: ModifiersState) {
    app.modifiers = mods;
    assert!(app.saisie_prend(&Key::Named(touche), true, None));
}

fn code(app: &GlucoseApp) -> String {
    let texte = &app.editing_session.as_ref().expect("ouverte").buffer;
    from_markdown(texte)
        .expect("toujours un script")
        .1
        .to_string()
}

/// **Dans un script** : `Entrée` garde le retrait, `Tab` et `Maj+Tab` le changent, et chacun s'annule d'un `Ctrl+Z`.
#[test]
fn code_2_un_script_s_ecrit_comme_du_code() {
    let rien = ModifiersState::empty();
    let mut app = ecrire(&as_markdown("a.py", "if a:\n  b", false), "  b");
    frapper(&mut app, NamedKey::Enter, rien);
    assert_eq!(code(&app), "if a:\n  b\n  ");
    frapper(&mut app, NamedKey::Tab, rien);
    assert_eq!(code(&app), "if a:\n  b\n    ");
    frapper(&mut app, NamedKey::Tab, ModifiersState::SHIFT);
    frapper(&mut app, NamedKey::Tab, ModifiersState::SHIFT);
    assert_eq!(code(&app), "if a:\n  b\n");
    // Plus rien à retirer : ce geste-là ne prend pas une place dans l'annulation.
    frapper(&mut app, NamedKey::Tab, ModifiersState::SHIFT);
    app.modifiers = ModifiersState::CONTROL;
    app.saisie_prend(&Key::Character("z".into()), true, None);
    assert_eq!(code(&app), "if a:\n  b\n  ");
}

/// **Dans un texte ordinaire, rien n'a changé** : `Entrée` va à la ligne sans retrait, `Tab` n'écrit rien.
#[test]
fn code_2_un_texte_ordinaire_ne_change_pas() {
    let rien = ModifiersState::empty();
    let mut app = ecrire("une liste\n  un point", "point");
    frapper(&mut app, NamedKey::Tab, rien);
    frapper(&mut app, NamedKey::Tab, ModifiersState::SHIFT);
    frapper(&mut app, NamedKey::Enter, rien);
    let texte = &app.editing_session.as_ref().expect("ouverte").buffer;
    assert_eq!(texte, "une liste\n  un point\n");
}
