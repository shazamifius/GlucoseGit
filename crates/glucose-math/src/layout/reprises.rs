//! **Les commandes de KaTeX qui en lisent une autre avant de répondre** (fiche 624).
//!
//! `katex-rs` borne depuis sa 0.4 la profondeur de ce qu'il analyse, de ce qu'il bâtit et de ce
//! qu'il écrit : 32 niveaux, comptés **après** les remplacements, là où ils existent. Il en reste
//! un endroit sans borne, avant l'analyse : une commande écrite en Rust peut demander ce que vaut
//! la suivante (`\dots` regarde ce qui vient pour choisir ses points), et la suivante faire de
//! même. Chaque reprise prend de la pile, et une pile qui déborde n'est pas une panique : rien ne
//! la rattrape, Glucose s'arrête.
//!
//! La caisse laisse redéfinir ses commandes : chacune de celles qui sont écrites en Rust est donc
//! reprise ici telle quelle, sous un compte commun. Toutes, et pas une liste de celles qui se
//! reprennent aujourd'hui : une version suivante peut en ajouter.

use katex::macro_expander::MacroMap;
use katex::macros::builtins::BUILTIN_MACROS;
use katex::macros::{MacroContextInterface, MacroDefinition, MacroExpansionResult};
use katex::types::ParseErrorKind;
use katex::ParseError;
use std::cell::Cell;
use std::sync::Arc;

/// Combien de commandes peuvent s'attendre l'une l'autre.
///
/// Mesuré le 29/12 : cent reprises prennent 180 Ko de pile, les 32 niveaux de la caisse 150 au
/// pire. Un fil ordinaire en a 2 Mo, le plus petit où Glucose dessine 1 Mo.
pub(super) const REPRISES: usize = 100;

thread_local! {
    static EN_COURS: Cell<usize> = const { Cell::new(0) };
}

/// Une reprise en cours : comptée tant qu'elle vit, même si la commande panique.
struct Reprise;

impl Reprise {
    fn entrer() -> Result<Self, ParseError> {
        let deja = EN_COURS.get();
        if deja >= REPRISES {
            return Err(ParseErrorKind::NestingLimitExceeded { limit: REPRISES }.into());
        }
        EN_COURS.set(deja + 1);
        Ok(Self)
    }
}

impl Drop for Reprise {
    fn drop(&mut self) {
        EN_COURS.set(EN_COURS.get() - 1);
    }
}

/// Les commandes de KaTeX écrites en Rust, chacune sous le compte.
pub(super) fn bornees() -> MacroMap {
    BUILTIN_MACROS
        .entries()
        .filter_map(|(nom, definition)| match definition {
            MacroDefinition::StaticFunction(f) => Some(((*nom).to_owned(), sous_le_compte(*f))),
            _ => None,
        })
        .collect()
}

fn sous_le_compte(
    f: fn(&mut dyn MacroContextInterface) -> Result<MacroExpansionResult, ParseError>,
) -> MacroDefinition {
    MacroDefinition::Function(Arc::new(move |contexte| {
        let _reprise = Reprise::entrer()?;
        f(contexte)
    }))
}

#[cfg(test)]
mod tests;
