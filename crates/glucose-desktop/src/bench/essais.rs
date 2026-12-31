//! **De quoi montrer un essai sans fenêtre** (fiche 715) : ce que seule l'application calcule — les familles de sens, les traces des
//! textes effacés, la fenêtre des essais — pour `examples/apercu_essais.rs`.

use crate::app::GlucoseApp;
use crate::essais::trace::Trace;
use crate::essais::{Essais, PAPIER_CLAIR};
use crate::renderer::Renderer;
use crate::theme::Theme;
use crate::ui::question::{Question, Suite};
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
