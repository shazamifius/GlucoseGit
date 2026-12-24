//! **Rapatrier les rideaux personnels partis avant PARTAGE-3** (🐞 137, fiche 374 ; 🐞 145, fiche
//! 380).
//!
//! Avant la règle, le tableau d'un rideau personnel partait dans la salle comme le reste, et sa
//! fiche avec sa membrane : ceux de la salle en gardent une copie, sous le même nom. Les retirer de
//! chez eux sans rien perdre ici, c'est **leur donner un nom neuf** : le contenu passe dans un
//! tableau neuf (d'ici : il ne part pas), la fiche prend un identifiant neuf et nomme ce tableau ;
//! l'ancien tableau est retiré (plus aucun rideau ne le nomme : le retrait part), l'ancienne fiche
//! aussi (son squelette part, `reste_ici`). Un seul geste, ordinaire : il s'enregistre, se relit,
//! et `Ctrl+Z` le défait ici sans rien renvoyer de ce qu'ils contiennent.

use super::journal::reste_ici::rideaux_personnels;
use super::Store;
use crate::types::{Annotation, Project};


impl Store {
    /// **Donne un nom neuf à chacun de mes rideaux personnels d'avant les noms**, et à ce qu'on ouvre depuis lui ; retire les
    /// anciens. Rend combien de rideaux ont été rapatriés.
    pub(super) fn rapatrier_mes_rideaux(&mut self) -> usize {
        let neufs = self.noms_a_changer(None);
        let notes = self.project.boards.iter().flat_map(|b| &b.annotations);
        let combien = (rideaux_personnels(notes, self.proprietaire.as_deref()))
            .filter(|c| c.board_id.as_ref().is_some_and(|t| neufs.contains_key(t)))
            .count();
        self.changer_les_noms(&neufs);
        combien
    }
}

/// **Mes fiches, telles qu'ici, dans les documents de la salle** (🐞 145) : chaque fiche d'un de
/// mes rideaux personnels, dans sa membrane, là où elle est ici — la salle ne l'a pas (elle ne
/// part plus) ou en garde une copie d'avant la règle, que la fusion ne doit pas prendre pour un
/// retrait ou un changement.
pub(super) fn mes_fiches_telles_qu_ici(
    ici: &Project,
    moi: Option<&str>,
    documents: &mut [&mut Project],
) {
    for note in ici.boards.iter().flat_map(|b| &b.annotations) {
        let Annotation::Membrane {
            curtains: ceux_d_ici,
            ..
        } = note
        else {
            continue;
        };
        let miens: Vec<&str> = (rideaux_personnels(std::iter::once(note), moi))
            .map(|c| c.id.as_str())
            .collect();
        for (j, c) in (ceux_d_ici.iter().enumerate()).filter(|(_, c)| miens.contains(&&*c.id)) {
            for doc in documents.iter_mut() {
                let membrane = (doc.boards.iter_mut())
                    .flat_map(|b| b.annotations.iter_mut())
                    .find(|a| a.id() == note.id());
                let Some(Annotation::Membrane { curtains, .. }) = membrane else {
                    continue;
                };
                match curtains.iter_mut().find(|d| d.id == c.id) {
                    Some(d) => d.clone_from(c),
                    None => curtains.insert(j.min(curtains.len()), c.clone()),
                }
            }
        }
    }
}
