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
        let neufs = self.noms_a_changer();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curtain_model::{create_curtain, CurtainOwner};
    use crate::store::journal::par_propriete::Lecture;
    use crate::store::journal::partage::{EditionPartagee, GestePartage};
    use crate::store::journal::{Edit, Slot};
    use crate::store::CeQueLaSalleGarde;
    use crate::types::{Board, CurtainVisibility, MembraneCurtain};

    /// Le retour d'Alice, dont la salle garde la fiche d'avant la règle, quand la lettre d'un autre l'a changée en `apres`.
    fn revenue(apres: fn(&mut Vec<MembraneCurtain>)) -> Store {
        let elle = CurtainOwner {
            id: "Alice".into(),
            name: "Alice".into(),
            color: "#ff0000".into(),
        };
        let mut rideau = create_curtain("r", elle, 0);
        rideau.board_id = Some("board-7".into());
        let mut porte = Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0);
        let mut changee = porte.clone();
        for (note, change) in [(&mut porte, false), (&mut changee, true)] {
            if let Annotation::Membrane { curtains, .. } = note {
                curtains.push(rideau.clone());
                if change {
                    apres(curtains);
                }
            }
        }
        let mut base = Project::new("partagé");
        base.boards[0].annotations.push(porte.clone());
        let mut chez_elle = base.clone();
        let mut dedans = Board::new("board-7", "Rideau");
        dedans
            .annotations
            .push(Annotation::text("t", 0.0, 0.0, "à moi"));
        chez_elle.boards.push(dedans);
        let mut alice = Store::new("x");
        alice.load_project(chez_elle);
        alice.proprietaire = Some("Alice".into());
        let lettre = GestePartage {
            editions: vec![EditionPartagee::Telle(Edit::Annotation {
                board: base.boards[0].id.clone(),
                slot: Slot {
                    index: 0,
                    before: Some(Box::new(porte)),
                    after: Some(Box::new(changee)),
                },
            })],
        };
        let garde = CeQueLaSalleGarde {
            base: &base,
            gestes: &[(2, lettre)],
            n: 2,
            manquees: &[],
            deja: &[],
            miennes: &[],
        };
        let retenu = Some((1, Lecture::ParChamp));
        assert!(alice
            .revenir_dans_la_salle(garde, retenu, "a7", true)
            .is_some());
        alice
    }

    /// **Un autre a touché ma fiche pendant mon absence**, retirée ou dite à tous : ce n'est pas moi. De retour, mon rideau est
    /// là, personnel, avec ses mots, et rien n'en part.
    #[test]
    fn rideau_145_ma_fiche_changee_par_un_autre_reste_la_mienne_au_retour() {
        type Change = fn(&mut Vec<MembraneCurtain>);
        let retirer: Change = |c| c.clear();
        let montrer: Change = |c| c[0].visibility = CurtainVisibility::Shared;
        for (comment, apres) in [("retirée", retirer), ("dite à tous", montrer)] {
            let mut alice = revenue(apres);
            let rideaux = alice.rideaux_de("m");
            assert_eq!(rideaux.len(), 1, "{comment}");
            assert_eq!(
                rideaux[0].visibility,
                CurtainVisibility::Private,
                "{comment}"
            );
            let tableau = rideaux[0].board_id.clone().expect("son tableau");
            let mots = alice.board(&tableau).map(|b| b.annotations.len());
            assert_eq!(mots, Some(1), "{comment} : ses mots");
            alice.relier_a_la_salle(true);
            let parti = format!("{:?}", alice.prendre_les_sortants());
            assert!(!parti.contains("à moi"), "{comment} : {parti}");
        }
    }
}
