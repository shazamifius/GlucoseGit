//! **Répondre à un nœud, en un geste — pour sa main comme pour une IA** (demande du 24/11 : *« le
//! truc réponse existe pas »*, *« IA et humain doivent avoir les mêmes droits »* ; fiche 201).
//!
//! Une seule loi pose une réponse : le texte à la place libre la plus proche du nœud
//! ([`Store::place_pour_une_reponse`]), dans sa membrane, qui grandit pour lui, et la flèche
//! « réponse » qui va de lui au nœud — un seul `Ctrl+Z` défait les deux. `glucose_repondre` la sert
//! aux IA (`agents/executer/repondre.rs`) ; « Répondre », dans le menu d'un nœud et la palette, à sa
//! main : le texte naît en écriture, « Nouveau texte » choisi, comme sous l'outil texte.

use crate::app::GlucoseApp;
use crate::interactions::tools::{text_card, NEW_TEXT};
use glucose_core::geometry::Rect;
use glucose_core::plus::Cote;
use glucose_core::store::agents::{Lien, Refus};
use glucose_core::store::Store;
use glucose_core::types::Annotation;

/// **Où naît un texte relié**, et le sens de sa flèche.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Ou {
    /// Une réponse, à la place libre la plus proche : « réponse » va d'elle au nœud.
    Libre,
    /// La même, qui existe déjà : elle se récrit dans sa boîte.
    Ici(Rect),
    /// La suite d'une idée, du côté dont on a touché le « + » : la flèche va du nœud à elle.
    DeCeCote(Cote),
}

/// **Pose le texte `id` à côté du nœud `cible`**, et la flèche `fleche` qui les relie : `carte` fait le texte, de la
/// boîte où il se pose. « Répondre », `glucose_repondre` et un clic sur un « + » : une seule loi (fiche 676).
/// À appeler dans un geste ([`Store::geste_d_agent`]) : tout, ou rien.
pub(crate) fn poser_un_texte_relie(
    s: &mut Store,
    (board, cible): (&str, &str),
    (id, fleche): (&str, &str),
    (taille, ou): ((f64, f64), Ou),
    carte: impl FnOnce(&Store, Rect) -> Annotation,
) -> Result<Rect, Refus> {
    let (x, y, dans) = match ou {
        Ou::Ici(b) => (b.left, b.top, None),
        Ou::Libre => {
            let p = s.place_pour_une_reponse(board, cible, taille)?;
            (p.x, p.y, p.membrane)
        }
        Ou::DeCeCote(cote) => {
            let p = s.place_de_ce_cote(board, cible, taille, cote)?;
            (p.x, p.y, p.membrane)
        }
    };
    let boite = Rect::new(x, y, taille.0, taille.1);
    if let Some(m) = dans.as_deref() {
        s.agrandir_la_membrane_pour(board, m, boite)?;
    }
    let ann = carte(s, boite);
    s.poser_pour_un_agent(board, ann, dans.as_deref())?;
    let (source, vers, mot) = match ou {
        Ou::DeCeCote(_) => (cible, id, None),
        _ => (id, cible, Some("réponse")),
    };
    s.relier_pour_un_agent(
        board,
        Lien {
            id: fleche,
            source,
            cible: vers,
            passage_source: None,
            passage_cible: None,
            relation: None,
            texte: mot,
        },
    )?;
    Ok(boite)
}

/// **Le nœud seul choisi**, auquel répondre : un texte, un post-it, une membrane ou une photo —
/// pas une flèche, qui n'a pas de place à côté d'elle.
pub(crate) fn le_noeud_a_qui_repondre(store: &Store) -> Option<String> {
    let (images, annotations) = (&store.selected_image_ids, &store.selected_annotation_ids);
    if !store.selected_folder_ids.is_empty() || images.len() + annotations.len() != 1 {
        return None;
    }
    if let Some(image) = images.iter().next() {
        return Some(image.clone());
    }
    let id = annotations.iter().next()?;
    let ann = store
        .project
        .annotation(&store.project.active_board_id, id)?;
    (!matches!(ann, Annotation::Arrow { .. })).then(|| id.clone())
}

impl GlucoseApp {
    /// **« Répondre »** : la réponse posée à côté du nœud choisi, et ouverte en écriture.
    pub(crate) fn repondre_au_noeud_choisi(&mut self) {
        // Ce qu'on tapait se valide avant la pose : `Ctrl+Z` les défait dans l'ordre (🐞 364).
        self.commit_editing();
        if let Some(cible) = le_noeud_a_qui_repondre(&self.store) {
            self.naitre_a_cote(&cible, Ou::Libre);
        }
    }

    /// **Un texte neuf à côté de ce nœud, relié, et ouvert en écriture.**
    pub(crate) fn naitre_a_cote(&mut self, cible: &str, ou: Ou) {
        let board = self.store.project.active_board_id.clone();
        let (id, fleche) = (
            self.store.generate_id("text"),
            self.store.generate_id("arrow"),
        );
        let neuve = text_card(
            &self.renderer.typography,
            &self.renderer.math,
            &id,
            0.0,
            0.0,
            NEW_TEXT,
        );
        let Some(r) = neuve.rect() else {
            return;
        };
        let pose = self.store.geste_d_agent(|s| {
            poser_un_texte_relie(
                s,
                (&board, cible),
                (&id, &fleche),
                ((r.width, r.height), ou),
                |_, b| {
                    let mut carte = neuve;
                    carte.translate(b.left, b.top);
                    carte
                },
            )
        });
        match pose {
            Ok(_) => self.ecrire_dans_le_noeud_neuf(id, NEW_TEXT),
            // Offerte seulement à un nœud seul (APPLIQUE-1) : un refus ici ne se voit pas à l'écran,
            // il se dit au journal.
            Err(refus) => crate::dire!("[repondre] refusé : {refus}"),
        }
    }
}

#[cfg(test)]
#[path = "repondre_tests.rs"]
mod tests;
