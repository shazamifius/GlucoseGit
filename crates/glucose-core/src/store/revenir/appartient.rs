//! **Ce document vient-il de cette salle ?** (🐞 270, fiche 530) — demandé quand rien d'autre ne le dit : un souvenir écrit
//! par une version d'avant ne porte que le nom du fichier, et un nom se reprend.

use super::super::journal::fusion_projet::rebatir;
use super::super::journal::par_propriete::Lecture;
use super::super::Store;
use super::CeQueLaSalleGarde;
use crate::types::{Annotation, BoardImage, Project};

/// Le nœud que Glucose pose lui-même dans tout document neuf : il ne distingue personne.
pub const BIENVENUE: &str = "welcome-card";

impl Store {
    /// **Un texte ou une photo de la salle, tels qu'elle les avait à `retenu`, sont ici** : même nom, même contenu. Le nom seul
    /// ne suffit pas, chaque document compte les siens depuis un. **Dans le doute, non** : une salle vide, ou dont tout a
    /// changé ici, ne se reconnaît pas — redonner un code coûte moins que montrer un document privé.
    pub fn vient_de_cette_salle(
        &self,
        salle: &CeQueLaSalleGarde,
        (retenu, lecture): (u64, Lecture),
    ) -> bool {
        partagent_un_noeud(
            &self.project,
            &rebatir(salle.base, salle.gestes, retenu, lecture),
        )
    }
}

/// Le contenu, pas la place ni la taille : chaque Glucose remesure les textes qu'il ouvre.
fn partagent_un_noeud(ici: &Project, la_bas: &Project) -> bool {
    let dit = |x: &Annotation| x.own_text().filter(|t| !t.trim().is_empty());
    ici.boards.iter().any(|a| {
        la_bas.boards.iter().filter(|b| b.id == a.id).any(|b| {
            let texte = |x: &Annotation| {
                dit(x).is_some_and(|t| {
                    (a.annotations.iter()).any(|y| y.id() == x.id() && dit(y).as_ref() == Some(&t))
                })
            };
            let image = |x: &BoardImage| {
                x.src.is_some() && a.images.iter().any(|y| y.id == x.id && y.src == x.src)
            };
            (b.annotations.iter()).any(|x| x.id() != BIENVENUE && texte(x))
                || b.images.iter().any(image)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(textes: &[(&str, &str)]) -> Store {
        let mut store = Store::new("un document");
        let t = store.project.active_board_id.clone();
        for (id, texte) in textes {
            store.add_annotation(&t, Annotation::text(*id, 0.0, 0.0, *texte));
        }
        store
    }

    #[test]
    fn appartient_270_un_noeud_identique_et_rien_de_moins() {
        let la_salle = document(&[
            (BIENVENUE, "bonjour"),
            ("text-2", "à deux"),
            ("text-3", "b"),
        ]);
        let base = &la_salle.project;
        let vient = |ici: &Store| {
            let salle = CeQueLaSalleGarde {
                base,
                gestes: &[],
                n: 1,
            };
            ici.vient_de_cette_salle(&salle, (1, Lecture::ParChamp))
        };
        let le_meme = document(&[
            ("text-2", "changé ici"),
            ("text-3", "b"),
            ("text-4", "neuf"),
        ]);
        assert!(vient(&le_meme), "un nœud resté tel quel suffit");
        let un_autre = document(&[(BIENVENUE, "bonjour"), ("text-2", "privé")]);
        assert!(!vient(&un_autre), "les mêmes noms, un autre contenu");
        assert!(!vient(&document(&[])), "vide : dans le doute, non");
    }
}
