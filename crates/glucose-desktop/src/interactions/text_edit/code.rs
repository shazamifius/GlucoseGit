//! **La frappe dans un script** (CODE-2, fiche 469) : `Tab`, `Maj+Tab` et `Entrée` y ont le sens d'un éditeur de code.
//!
//! Ce que chacun écrit se décide dans [`glucose_core::text::code`], sans écran ; ici, on ne fait que le demander. Dans un
//! texte ordinaire, `Entrée` va à la ligne et `Tab` ne fait rien, comme avant.

use super::keys::Command;
use crate::app::GlucoseApp;
use glucose_core::text::code;
use glucose_core::text::selection::Direction;

impl GlucoseApp {
    /// **Ce que cette commande veut dire là où l'on écrit** — ou rien, quand elle n'y changerait pas une lettre :
    /// l'annulation ne garde pas de geste vide.
    pub(super) fn dans_le_code(&self, command: Command) -> Option<Command> {
        let Some(session) = &self.editing_session else {
            return Some(command);
        };
        match command {
            Command::Insert(t) if t == "\n" => {
                let suite = code::a_la_ligne(&session.buffer, session.selection);
                Some(Command::Insert(suite.unwrap_or(t)))
            }
            Command::Indent(dir) => {
                let mut essai = session.buffer.clone();
                code::indenter(&mut essai, session.selection, dir == Direction::Backward)?;
                (essai != session.buffer).then_some(command)
            }
            c => Some(c),
        }
    }

    /// Un cran de retrait en plus, ou en moins.
    pub(super) fn indenter(&mut self, dir: Direction) {
        if let Some(session) = &mut self.editing_session {
            let arriere = dir == Direction::Backward;
            if let Some(apres) = code::indenter(&mut session.buffer, session.selection, arriere) {
                session.selection = apres;
            }
        }
    }
}

#[cfg(test)]
mod tests;
