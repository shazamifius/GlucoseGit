//! **De quoi montrer un essai sans fenêtre** (fiche 715) : ce que seule l'application calcule — les familles de sens, les traces des
//! textes effacés, la fenêtre des essais — pour `examples/apercu_essais.rs`.

use crate::app::GlucoseApp;
use crate::essais::trace::Trace;
use crate::essais::{Essais, PAPIER_CLAIR};
use crate::renderer::Renderer;
use crate::theme::Theme;
use crate::ui::question::{Question, Suite};
use crate::ui::UiState;
use glucose_core::store::Store;
use std::path::Path;

/// Les couleurs que l'IA de Glucose donne à chaque texte.
pub fn lire_le_sens(renderer: &mut Renderer, store: &Store) {
    renderer.sens_des_textes.suivre(store);
}

/// Où des textes effacés ont vécu, d'après l'histoire de ce fichier.
pub fn traces_de(chemin: &Path) -> Vec<Trace> {
    crate::app::feuille::traces_de(chemin)
}

/// Les couleurs de Glucose, ou son papier clair.
pub fn theme(clair: bool) -> Theme {
    let mut theme = Theme::default();
    if clair {
        theme.poser(PAPIER_CLAIR);
    }
    theme
}

/// La fenêtre des essais, ceux-là allumés.
pub fn fenetre(essais: Essais) -> Option<(Question, Suite)> {
    let mut app = GlucoseApp::new();
    app.ui.essais = essais;
    app.montrer_les_essais(None);
    app.ui.question.take()
}

/// **Un mot cherché, et tous les textes qui le portent allumés** (fiche 714), comme la dernière rangée de la recherche le fait.
pub fn allumer(store: &mut Store, ui: &mut UiState, mot: &str) {
    let mut app = GlucoseApp::new();
    std::mem::swap(&mut app.store, store);
    std::mem::swap(&mut app.ui, ui);
    app.allumer_le_mot(mot);
    // Un grand document se relit par morceaux, un par image.
    (0..10_000).for_each(|_| app.suivre_l_allumage());
    std::mem::swap(&mut app.store, store);
    std::mem::swap(&mut app.ui, ui);
}
