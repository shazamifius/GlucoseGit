//! **Dire ce qu'une coupe a laissé** (🐞 503) ; ce qui part se décide dans le noyau (`Store::ce_que_le_lot_porte`).

use glucose_core::store::coupe::Part;

/// Ce qui n'est pas parti, et pourquoi ; rien, si tout est parti.
pub(super) fn dire_ce_qui_reste(part: &Part) -> Option<String> {
    let mut dits = Vec::new();
    match part.changes {
        0 => {}
        1 => dits.push("un texte a changé pendant la copie".to_string()),
        n => dits.push(format!("{n} textes ont changé pendant la copie")),
    }
    match part.illisibles {
        0 => {}
        1 => dits.push("une photo n'a pas pu être lue".to_string()),
        n => dits.push(format!("{n} photos n'ont pas pu être lues")),
    }
    (!dits.is_empty()).then(|| format!("Une partie reste ici : {}", dits.join(", ")))
}
