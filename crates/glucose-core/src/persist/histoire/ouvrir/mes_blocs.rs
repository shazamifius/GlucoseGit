//! **Ce qu'un retour en arrière d'un autre a changé de mon travail** (🐞 420, fiche 618) : combien de blocs, pour le lui dire à
//! l'arrivée.
//!
//! Le retour vise un état de *son* histoire : ni ses rangs ni son horloge ne valent ici. Mais ce qu'il a rendu, ce fichier l'a
//! connu : un bloc est revenu d'avant moi si j'y ai touché depuis la dernière fois qu'il était tel que le voilà.

use super::parcourir::nommer_depuis;
use super::{etat_au_geste, Ouvert};
use crate::store::{trouver, Touches};
use std::collections::HashMap;
use std::io::{Read, Seek};

/// **Combien de mes blocs le geste de ce rang a ramenés d'avant moi.** Mes gestes sont ceux que ce fichier ne déclare à personne.
/// Rien si l'histoire ne se relit pas.
pub fn mes_blocs_changes<R: Read + Seek>(r: &mut R, o: &Ouvert, rang: usize) -> Option<usize> {
    let avant = etat_au_geste(r, o, rang).ok()?;
    let apres = etat_au_geste(r, o, rang + 1).ok()?;
    let changes = Touches::entre(&avant, &apres)?;
    // Ce qu'il a changé, et si j'y ai touché depuis que c'était ainsi.
    let mut depuis_moi: HashMap<&String, bool> = (changes.communs(&changes))
        .filter(|id| trouver(&avant, id).is_some() || trouver(&apres, id).is_some())
        .map(|id| (id, false))
        .collect();
    nommer_depuis(
        r,
        o,
        0,
        (
            |_| true,
            |g| {
                let mut touches = Touches::default();
                touches.apprendre(&g.geste);
                for id in touches.communs(&changes).filter(|_| g.rang < rang) {
                    let Some(moi) = depuis_moi.get_mut(id) else {
                        continue;
                    };
                    let bloc = |p| trouver(p, id).map(|(_, bloc)| bloc);
                    let comme_apres = |p| bloc(p) == bloc(&apres);
                    *moi = match g.projet.is_some_and(comme_apres) {
                        true => false,
                        false => *moi || !o.auteurs.contains_key(&g.auteur),
                    };
                }
            },
        ),
    )?;
    Some(depuis_moi.into_values().filter(|moi| *moi).count())
}
