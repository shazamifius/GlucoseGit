//! **Une note sur un geste, à sa main** (fiche 204 ; demandé : « les mêmes droits ») : ce que
//! `glucose_noter` donne à une IA, le pied de la Time Machine le donne à sa main — sur le geste
//! regardé, signée de sa main, relue par les IA dans l'histoire.

use super::tests::trois_gestes;
use crate::app::GlucoseApp;
use crate::dock::temps::TempsIntent;
use glucose_core::persist::histoire;
use std::path::Path;
use winit::keyboard::{Key, NamedKey};

fn taper_au_pied(app: &mut GlucoseApp, texte: &str) {
    app.agir_dans_le_temps(TempsIntent::CommencerAuPied);
    for c in texte.chars() {
        assert!(app.frapper_dans_un_champ(&Key::Character(c.to_string().into()), None));
    }
    assert!(app.frapper_dans_un_champ(&Key::Named(NamedKey::Enter), None));
    assert!(
        app.dock_manager.temps.nom.is_none(),
        "Entrée ferme le champ"
    );
}

fn relue(chemin: &Path) -> histoire::Ouvert {
    let f = std::fs::File::open(chemin).unwrap();
    histoire::ouvrir(&mut std::io::BufReader::new(f)).unwrap()
}

/// **Sur un geste du passé, le pied note ce geste** : l'écrit vise le geste regardé, se lit
/// aussitôt dans le panneau, s'écrit dans le fichier signé de sa main — pas d'un agent —, et
/// aucun jalon ne naît.
#[test]
fn note_204_sa_main_note_le_geste_regarde() {
    let (mut app, chemin, _) = trois_gestes("note-204");
    let jalons = app.dock_manager.temps.jalons.len();
    app.agir_dans_le_temps(TempsIntent::Voir(2));
    assert_eq!(app.dock_manager.temps.geste_a_noter(), Some(1));
    taper_au_pied(&mut app, "  à revoir  ");

    assert_eq!(
        app.dock_manager.temps.regarde,
        Some(2),
        "on regarde toujours ce geste"
    );
    assert_eq!(app.ui.toast_message(), Some("Note posée sur ce geste"));
    let t = &app.dock_manager.temps;
    assert_eq!(t.jalons.len(), jalons, "une note n'est pas un jalon");
    let lignes = t.detail();
    assert!(
        lignes.iter().any(|l| l.contains("à revoir")),
        "le panneau la montre : {lignes:?}"
    );

    let o = relue(&chemin);
    let note = o.notes.iter().find(|n| n.texte == "à revoir");
    let note = note.expect("la note est dans le fichier, sans ses blancs");
    assert_eq!(note.geste, 1, "elle vise le geste regardé, le deuxième");
    assert_eq!(
        note.auteur, o.gestes[1].auteur,
        "signée de sa main, celle de ses gestes"
    );
    let agent = o.auteurs.get(&note.auteur).is_some_and(|a| a.agent);
    assert!(!agent, "pas d'un agent");
}

/// **Au présent, le pied marque toujours un jalon** ; un champ vide ne pose rien.
#[test]
fn note_204_au_present_le_pied_reste_un_jalon() {
    let (mut app, chemin, _) = trois_gestes("note-204-present");
    assert_eq!(app.dock_manager.temps.geste_a_noter(), None);
    taper_au_pied(&mut app, "   ");
    let avant = relue(&chemin);
    taper_au_pied(&mut app, "Avant la suite");
    let o = relue(&chemin);
    assert_eq!(o.notes.len(), avant.notes.len(), "aucune note au présent");
    assert!(o.jalons.iter().any(|(_, j)| j.libelle == "Avant la suite"));
    // Avant le premier geste, rien à noter : le pied reste un jalon.
    app.agir_dans_le_temps(TempsIntent::Voir(0));
    assert_eq!(app.dock_manager.temps.geste_a_noter(), None);
}
