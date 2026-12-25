//! **Ce qu'un geste fait aux nœuds** (MCP-NEUF, fiche 144) : pour « quoi de neuf », chaque nœud
//! qu'un geste touche — son tableau, son identifiant, sa sorte, s'il existait avant et après —,
//! et le reste en mots. Comparer le premier « avant » et le dernier « après » d'un nœud sur une
//! suite de gestes dit ce qui a changé sans rejouer l'histoire.

use super::{Edit, Slot, Transaction};
use crate::types::{Annotation, Board};
use std::collections::HashMap;

/// **Un nœud qu'un geste touche.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Touche {
    pub board: String,
    pub id: String,
    /// « texte », « post-it », « flèche », « membrane », « photo », « dossier ».
    pub sorte: &'static str,
    /// Il existait avant ce geste.
    pub avant: bool,
    /// Il existe après ce geste.
    pub apres: bool,
    /// Son texte avant et après ce geste — un texte, un post-it, le titre d'une membrane, ce
    /// qu'une flèche dit (MCP-CHANGE, fiche 180) : de quoi dire ce qui y a changé sans le relire entier.
    pub textes: [Option<String>; 2],
}

/// **Un effet d'un geste** : sur un nœud, ou autre chose, en mots (« déplace des nœuds »).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effet {
    Noeud(Touche),
    Autre(String),
}

impl Transaction {
    /// **Un effet par édition**, dans l'ordre du geste.
    pub fn effets(&self) -> Vec<Effet> {
        self.edits.iter().map(effet).collect()
    }

    /// **Les nœuds que ce geste touche, un tableau posé ou retiré d'un coup compris** : ceux qu'il contient. Ce qui
    /// part d'un tableau vient avant ce qui y arrive. Pour savoir qui a écrit (MCP-AUTEUR) ; « quoi de neuf », lui,
    /// dit le tableau d'un mot ([`Transaction::effets`]).
    pub(super) fn noeuds_touches(&self) -> Vec<Touche> {
        let mut touches = Vec::with_capacity(self.edits.len());
        for edit in &self.edits {
            match (edit, effet(edit)) {
                (Edit::Board { slot }, _) => touches.extend(dans_le_tableau(slot)),
                (_, Effet::Noeud(t)) => touches.push(t),
                (_, Effet::Autre(_)) => {}
            }
        }
        touches
    }

    /// **Les textes que ce geste récrit** : la carte, ce qu'elle disait, ce qu'elle dit. Un texte posé ou retiré n'en est pas.
    pub fn textes_recrits(&self) -> impl Iterator<Item = (&str, &str, &str)> {
        self.edits.iter().filter_map(|e| {
            let Edit::Annotation { slot, .. } = e else {
                return None;
            };
            match (slot.before.as_deref()?, slot.after.as_deref()?) {
                (Annotation::Text { text: avant, .. }, a @ Annotation::Text { text, .. }) => {
                    (avant != text).then(|| (a.id(), avant.as_str(), text.as_str()))
                }
                _ => None,
            }
        })
    }
}

fn effet(edit: &Edit) -> Effet {
    let touche = match edit {
        Edit::Image { board, slot } => toucher(board, slot, |i| ("photo", i.id.clone()), |_| None),
        Edit::Annotation { board, slot } => toucher(
            board,
            slot,
            |a| (sorte(a), a.id().to_string()),
            super::en_mots::ses_mots,
        ),
        Edit::Folder { board, slot } => toucher(
            board,
            slot,
            |d| ("dossier", d.id.clone()),
            |d| Some(d.name.clone()),
        ),
        _ => None,
    };
    match touche {
        Some(t) => Effet::Noeud(t),
        None => Effet::Autre(super::en_mots::une_edition(edit)),
    }
}

/// Chaque nœud d'un tableau, et ses mots.
pub(super) fn noeuds_du_tableau(
    b: &Board,
) -> impl Iterator<Item = (&'static str, &str, Option<String>)> {
    let photos = b.images.iter().map(|i| ("photo", i.id.as_str(), None));
    let annotations = b.annotations.iter();
    let annotations = annotations.map(|a| (sorte(a), a.id(), super::en_mots::ses_mots(a)));
    let dossiers = b.folders.iter();
    let dossiers = dossiers.map(|d| ("dossier", d.id.as_str(), Some(d.name.clone())));
    photos.chain(annotations).chain(dossiers)
}

/// Ce que devient chaque nœud d'un tableau posé, retiré ou remplacé d'un coup.
fn dans_le_tableau(slot: &Slot<Board>) -> Vec<Touche> {
    let mut avant: HashMap<&str, _> = (slot.before.as_deref().into_iter())
        .flat_map(noeuds_du_tableau)
        .map(|(sorte, id, mots)| (id, (sorte, mots)))
        .collect();
    let toucher = |b: &Board, sorte, id: &str, existait, existe, textes| Touche {
        board: b.id.clone(),
        id: id.to_string(),
        sorte,
        avant: existait,
        apres: existe,
        textes,
    };
    let mut la = Vec::new();
    if let Some(b) = slot.after.as_deref() {
        for (sorte, id, mots) in noeuds_du_tableau(b) {
            let ancien = avant.remove(id);
            let existait = ancien.is_some();
            let textes = [ancien.and_then(|(_, m)| m), mots];
            la.push(toucher(b, sorte, id, existait, true, textes));
        }
    }
    let mut touches = Vec::with_capacity(avant.len() + la.len());
    if let Some(b) = slot.before.as_deref() {
        let partis = avant.into_iter();
        touches.extend(
            partis.map(|(id, (sorte, mots))| toucher(b, sorte, id, true, false, [mots, None])),
        );
    }
    touches.append(&mut la);
    touches
}

fn toucher<T>(
    board: &str,
    slot: &Slot<T>,
    nommer: impl Fn(&T) -> (&'static str, String),
    ecrit: impl Fn(&T) -> Option<String>,
) -> Option<Touche> {
    let (sorte, id) = slot
        .after
        .as_deref()
        .or(slot.before.as_deref())
        .map(nommer)?;
    Some(Touche {
        board: board.to_string(),
        id,
        sorte,
        avant: slot.before.is_some(),
        apres: slot.after.is_some(),
        textes: [&slot.before, &slot.after].map(|n| n.as_deref().and_then(&ecrit)),
    })
}

fn sorte(a: &Annotation) -> &'static str {
    match a {
        Annotation::Text { .. } => "texte",
        Annotation::Sticky { .. } => "post-it",
        Annotation::Arrow { .. } => "flèche",
        Annotation::Membrane { .. } => "membrane",
    }
}

#[cfg(test)]
mod tests {
    use super::super::Whole;
    use super::*;

    fn case(avant: Option<&Annotation>, apres: Option<&Annotation>) -> Edit {
        Edit::Annotation {
            board: "b".to_string(),
            slot: Slot {
                index: 0,
                before: avant.cloned().map(Box::new),
                after: apres.cloned().map(Box::new),
            },
        }
    }

    /// **Un geste dit quels nœuds il touche**, s'ils existaient avant et après ; le reste en mots.
    #[test]
    fn mcp_neuf_un_geste_dit_les_noeuds_qu_il_touche() {
        let texte = Annotation::text("a-12", 0.0, 0.0, "Eau");
        let fleche = Annotation::arrow("f-3", 0.0, 0.0, 1.0, 1.0);
        let t = Transaction {
            edits: vec![
                case(None, Some(&texte)),
                case(Some(&fleche), None),
                case(Some(&texte), Some(&texte)),
                Edit::ActiveBoard {
                    whole: Whole {
                        before: "b".to_string(),
                        after: "c".to_string(),
                    },
                },
            ],
        };
        let eau = || Some("Eau".to_string());
        let touche = |id: &str, sorte, avant, apres, textes| {
            Effet::Noeud(Touche {
                board: "b".to_string(),
                id: id.to_string(),
                sorte,
                avant,
                apres,
                textes,
            })
        };
        assert_eq!(
            t.effets(),
            vec![
                touche("a-12", "texte", false, true, [None, eau()]),
                touche("f-3", "flèche", true, false, [None, None]),
                touche("a-12", "texte", true, true, [eau(), eau()]),
                Effet::Autre("change de tableau".to_string()),
            ]
        );
    }
}

#[cfg(test)]
mod tests_photo_dossier {
    use super::*;
    use crate::types::{BoardImage, CanvasFolder};

    fn noeud(edit: Edit) -> Touche {
        match effet(&edit) {
            Effet::Noeud(t) => t,
            autre => panic!("un nœud attendu, pas {autre:?}"),
        }
    }

    #[test]
    fn une_photo_et_un_dossier_sont_des_noeuds_touches() {
        let photo = noeud(Edit::Image {
            board: "b".into(),
            slot: Slot::inserted(0, BoardImage::new("i", 0.0, 0.0, 1.0, 1.0)),
        });
        assert_eq!((photo.sorte, photo.id.as_str()), ("photo", "i"));
        assert!(!photo.avant && photo.apres);
        let dossier = noeud(Edit::Folder {
            board: "b".into(),
            slot: Slot::removed(0, CanvasFolder::new("f", "F", "c")),
        });
        assert_eq!((dossier.sorte, dossier.id.as_str()), ("dossier", "f"));
        assert!(dossier.avant && !dossier.apres);
        // Ses mots sont son nom : renommé, « quoi de neuf » le dit changé, comme l'histoire.
        assert_eq!(dossier.textes, [Some("F".to_string()), None]);
    }
}
