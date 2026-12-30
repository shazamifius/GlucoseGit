//! **Couper ne retire que ce que le lot porte vraiment** (🐞 503). La copie se prépare à côté : pendant ce temps, un texte a pu changer,
//! et une photo n'a pas pu se lire. Le lot porte l'ancien texte, ou un cadre sans image : les retirer perdrait le neuf, ou la photo.

use glucose_core::store::Store;
use glucose_core::types::Project;

/// Ce qui se retire du tableau, et ce qui y reste.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Part {
    pub images: Vec<String>,
    pub annotations: Vec<String>,
    changes: usize,
    illisibles: usize,
}

/// Compare le lot à ce que le tableau montre maintenant. Un nœud déplacé entre-temps se retire : ce qu'il dit est dans le lot.
pub(super) fn ce_que_le_lot_porte(
    store: &Store,
    board: &str,
    lot: &Project,
    absentes: &[String],
) -> Part {
    let mut part = Part::default();
    let Some(ici) = store.board(board) else {
        return part;
    };
    for b in &lot.boards {
        for i in &b.images {
            match i
                .cles_qui_voyagent()
                .any(|c| absentes.iter().any(|a| a == c))
            {
                true => part.illisibles += 1,
                false => part.images.push(i.id.clone()),
            }
        }
        for a in &b.annotations {
            let change = |la: &glucose_core::types::Annotation| la.own_text() != a.own_text();
            match ici.annotation(a.id()).is_some_and(change) {
                true => part.changes += 1,
                false => part.annotations.push(a.id().to_string()),
            }
        }
    }
    part
}

impl Part {
    /// Ce qui n'est pas parti, et pourquoi ; rien, si tout est parti.
    pub(super) fn dire_ce_qui_reste(&self) -> Option<String> {
        let mut dits = Vec::new();
        match self.changes {
            0 => {}
            1 => dits.push("un texte a changé pendant la copie".to_string()),
            n => dits.push(format!("{n} textes ont changé pendant la copie")),
        }
        match self.illisibles {
            0 => {}
            1 => dits.push("une photo n'a pas pu être lue".to_string()),
            n => dits.push(format!("{n} photos n'ont pas pu être lues")),
        }
        (!dits.is_empty()).then(|| format!("Une partie reste ici : {}", dits.join(", ")))
    }
}
