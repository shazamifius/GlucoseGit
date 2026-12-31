//! **La file des lettres en attente** : ce qui attend son numéro de la salle, et comment elle se rejoue.

use super::{Envoi, Participation};
use crate::store::journal::noms_morts::NomsMorts;
use crate::store::journal::partage::{
    emporter_les_fleches_orphelines, EditionPartagee, GestePartage, Rencontre,
};
use crate::store::journal::{Edit, Main, Transaction};
use crate::store::Store;
use crate::types::Project;
use std::collections::{HashMap, VecDeque};

/// **L'état présent de ce que ce geste touche, en geste** (🐞 83, fiche 337) : ce qui, appliqué là
/// où il n'a jamais été, y pose ce qu'on voit ici. Défait sur une copie, le geste rend ce qu'il
/// avait changé ; l'inverse de ce défait part de là où le geste n'était pas, et arrive ici.
///
/// **Dans un tableau qui n'est plus là**, l'état présent ne dit rien : un autre l'a retiré, et peut le rendre. Ce que le geste y
/// voulait reste tel quel (🐞 421).
pub(super) fn etat_present_de(geste: &GestePartage, projet: &Project) -> GestePartage {
    let sans_tableau = |e: &EditionPartagee| {
        let ou = ou_elle_ecrit(e);
        ou.is_some_and(|t| projet.boards.iter().all(|b| b.id != t))
    };
    let (absentes, ici): (Vec<_>, Vec<_>) = geste.editions.iter().cloned().partition(sans_tableau);
    let mut copie = projet.clone();
    let ici = GestePartage { editions: ici };
    let defait = ici.inverse().appliquer_sans_balai(&mut copie).realisee;
    let mut present = defait.a_partager(&copie).inverse();
    present.editions.extend(absentes);
    present
}

/// Le tableau où cette édition écrit ; absent si elle pose ou retire un tableau, ou touche le document.
pub(super) fn ou_elle_ecrit(e: &EditionPartagee) -> Option<&str> {
    match e {
        EditionPartagee::Telle(e) => e.board_id(),
        EditionPartagee::Deplacement(d) => Some(&d.board),
    }
}

/// **Les tableaux que cette lettre retirait de chez les autres**, et qui ne sont plus ici : l'état présent n'en dit rien, et sans
/// elle ils les garderaient.
pub(super) fn retraits_en_squelette(part: &GestePartage, projet: &Project) -> Vec<EditionPartagee> {
    let absent = |id: &str| !projet.boards.iter().any(|b| b.id == id);
    let retire = |e: &EditionPartagee| match e {
        EditionPartagee::Telle(Edit::Board { slot }) => {
            slot.after.is_none() && slot.before.as_ref().is_some_and(|b| absent(&b.id))
        }
        _ => false,
    };
    part.editions
        .iter()
        .filter(|e| retire(e))
        .cloned()
        .collect()
}

/// Une lettre en attente : son nom, sa main, ce qui s'en défait et s'en refait ici (absent s'il n'a rien
/// fait), et ce que la salle en reçoit.
pub(super) type EnAttente = (String, Main, Option<GestePartage>, GestePartage);

/// **Rejoue l'ordre de la salle** : mes gestes en attente défaits, les siens appliqués, les miens
/// refaits — par le nom. Rend tout ce qui a été appliqué, en une transaction, et les rencontres :
/// celles de chaque geste arrivé (il a pris quelque chose d'ici), puis celles de mes gestes refaits par-dessus
/// (ils lui ont pris quelque chose : numérotés après lui, ils l'emportent partout).
///
/// Mes gestes se défont **là où ils se sont réellement refaits** (`realises`), pas aux rangs de
/// leur naissance : défaits ailleurs que là où ils sont, ils remettaient les piles dans un autre
/// ordre (graine 4 du singe à deux) ; refaits, c'est toujours leur intention qui compte — un geste
/// qui n'a rien trouvé à faire hier peut le faire demain (graine 6).
pub(super) fn rebaser(
    projet: &mut Project,
    (poses, a_refaire): (&VecDeque<EnAttente>, &VecDeque<EnAttente>),
    realises: &mut HashMap<String, GestePartage>,
    (gestes, morts): (&[GestePartage], &NomsMorts),
) -> (Transaction, Vec<Vec<Rencontre>>, Vec<Rencontre>) {
    let mut tx = Transaction::default();
    for (id, _, g, _) in poses.iter().rev() {
        let Some(g) = g else { continue };
        let pose = realises.get(id).unwrap_or(g);
        tx.edits
            .extend(pose.inverse().appliquer_sans_balai(projet).realisee.edits);
    }
    let mut chez_moi = Vec::with_capacity(gestes.len());
    for geste in gestes {
        let a = geste.appliquer(projet);
        tx.edits.extend(a.realisee.edits);
        chez_moi.push(a.rencontres);
    }
    let mut les_miens = Vec::new();
    // Chacune se refait comme les autres la liront : sans les morts d'avant elle, ceux des miennes compris.
    let mut morts = morts.clone();
    for (id, _, g, part) in a_refaire.iter() {
        let Some(g) = g else { continue };
        let a = morts.trier(g).appliquer(projet);
        morts.apprendre(part);
        realises.insert(id.clone(), a.realisee.a_partager(projet));
        tx.edits.extend(a.realisee.edits);
        les_miens.extend(a.rencontres);
    }
    // Au bout, quel qu'ait été le chemin : aucune flèche ne reste sur un bout qui n'est plus là.
    emporter_les_fleches_orphelines(projet, &mut tx);
    (tx, chez_moi, les_miens)
}

impl Participation {
    /// **Une de mes lettres repart sous un autre nom** : tout ce qui l'attendait par le sien la suit. Rend le neuf.
    pub(super) fn renommer(&mut self, vieux: &str) -> String {
        let neuf = self.nouvel_id();
        self.rangements.renommer(vieux, &neuf);
        self.etalements.renommer(vieux, &neuf);
        self.suites.renommer(vieux, &neuf);
        self.emportes.renommer(vieux, &neuf);
        neuf
    }
}

impl Store {
    /// **Une lettre qui ouvre un rideau attend de partir** : elle ne part qu'une fois l'ouverture sur le disque. Partie avant,
    /// et le courant coupé, la salle montrerait ouvert ce que mon fichier dit fermé.
    pub fn une_ouverture_part(&self) -> bool {
        self.partage.as_ref().is_some_and(|p| {
            p.sortants.iter().any(|s| match &s.envoi {
                Envoi::Geste(g) => super::super::rideau_ouvert::ouverts_dits(g, true)
                    .next()
                    .is_some(),
                Envoi::Base(_) | Envoi::Ecrit { .. } => false,
            })
        })
    }
}

#[cfg(test)]
mod cases_tests;

#[cfg(test)]
mod blocs_tests;

#[cfg(test)]
mod mise_a_jour_tests;
