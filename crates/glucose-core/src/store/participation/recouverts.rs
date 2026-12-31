//! **Deux personnes récrivent le même texte sans se voir : aucune version ne quitte l'écran** (🐞 566).
//!
//! Le texte se remplace entier, et l'ordre de la salle décide. Écrit sans réseau à la minute 2, il partait au retour et recouvrait
//! celui qu'un autre avait écrit à la minute 9. L'autre lisait une phrase, celui qui revenait ne lisait rien, et le texte le plus
//! récent n'était plus que dans la Time Machine. Glucose fermé puis rouvert, la même scène gardait les deux ([`crate::store::revenir`]).
//!
//! **Celui dont le texte l'emporte pose l'autre à côté**, au moment où la salle numérote sa lettre : tout ce qu'elle a mis avant est
//! là, rien de ce qui viendra ne change plus ce que sa lettre a recouvert. Il le lit dans ce qu'elle a réellement fait : les mots
//! qu'elle a trouvés ne sont pas ceux qu'il avait sous les yeux en écrivant. Lui seul le voit ainsi : la version ne se pose qu'une
//! fois, par une lettre ordinaire que toutes les versions de Glucose jouent.

use super::mes_mots::{mots, sont_neufs};
use super::Participation;
use crate::store::images::ECART_D_UNE_COPIE;
use crate::store::journal::partage::{EditionPartagee, GestePartage};
use crate::store::journal::{Edit, Main, Slot};
use crate::store::Store;
use crate::types::Annotation;
use std::collections::HashSet;

/// Ce qui commence le nom d'une version posée à côté : chacun la reconnaît en la recevant, et le lit.
pub(in crate::store) const A_COTE: &str = "cote";

/// Un texte qu'une de mes lettres a recouvert : son tableau, le nœud tel que l'autre l'avait laissé, les mots que ma lettre y a mis,
/// et sa main.
#[derive(Debug, Clone)]
pub(super) struct Recouvert {
    tableau: String,
    note: Annotation,
    ecrits: Option<String>,
    main: Main,
}

/// Ce que cette édition trouve dans une note et ce qu'elle y laisse.
fn note(e: &EditionPartagee) -> Option<(&str, &Annotation, Option<&Annotation>)> {
    let EditionPartagee::Telle(Edit::Annotation { board, slot }) = e else {
        return None;
    };
    Some((board, slot.before.as_deref()?, slot.after.as_deref()))
}

/// Les deux ont-ils écrit la même chose ? **Seul ce cas ne laisse pas de copie** (🐞 575) : celui qui l'emporte n'a pas vu les mots de
/// l'autre. S'ils se trouvent dans les siens, « non » dans « annonce » ou dans « non merci », c'est un hasard.
fn pareils(ecrits: &Option<String>, la: &Option<String>) -> bool {
    ecrits.as_deref().map(str::trim) == la.as_deref().map(str::trim)
}

/// **Ce que ma lettre a recouvert** : voulue, elle changeait les mots que je lisais ; faite, elle en a trouvé d'autres.
fn recouverts(voulue: &GestePartage, faite: &GestePartage, main: &Main) -> Vec<Recouvert> {
    let mut vues = HashSet::new();
    let mut trouves = Vec::new();
    for (tableau, lue, ecrite) in voulue.editions.iter().filter_map(note) {
        let est_un_texte = matches!(lue, Annotation::Text { .. } | Annotation::Sticky { .. });
        let Some(ecrite) = ecrite.filter(|_| est_un_texte && vues.insert(lue.id())) else {
            continue;
        };
        let (lus, ecrits) = (mots(lue), mots(ecrite));
        let trouvee = (faite.editions.iter().filter_map(note)).find(|n| n.1.id() == lue.id());
        let Some((_, trouvee, _)) = trouvee.filter(|_| lus != ecrits) else {
            continue;
        };
        let la = mots(trouvee);
        if sont_neufs(&la, &lus) && !pareils(&ecrits, &la) {
            trouves.push(Recouvert {
                tableau: tableau.to_string(),
                note: trouvee.clone(),
                ecrits,
                main: main.clone(),
            });
        }
    }
    trouves
}

impl Participation {
    /// La plus ancienne de mes lettres revient de la salle : ce qu'elle a recouvert, qu'on ne saura plus ensuite.
    pub(super) fn retenir_ce_qu_elle_recouvre(&mut self, nom: &str) {
        let mienne = self.en_attente.iter().find(|(id, ..)| id == nom);
        if let (Some((_, main, Some(voulue), _)), Some(faite)) = (mienne, self.realises.get(nom)) {
            self.recouverts.extend(recouverts(voulue, faite, main));
        }
    }

    /// **La copie se défait avec le geste qui l'a causée**, juste avant lui : son pas se range au-dessus du sien, jamais au-dessus
    /// de ce que j'ai fait depuis. Au sommet, `Ctrl+Z` retirait la copie au lieu de rendre ce que je venais de supprimer.
    fn ranger_le_pas(&mut self, retire: GestePartage, (id, ecrits): (&str, &Option<String>)) {
        let cause = |e: &EditionPartagee| {
            note(e).is_some_and(|(_, avant, _)| avant.id() == id && mots(avant) == *ecrits)
        };
        let rang = self.rang_du_pas(|g| g.editions.iter().any(cause));
        self.inserer_un_pas(rang.map_or(0, |i| i + 1), retire);
    }

    /// Une version posée à côté arrive de la salle : ce qu'il reste à dire.
    pub(super) fn retenir_les_versions(&mut self, geste: &GestePartage) {
        let posee = |e: &EditionPartagee| match e {
            EditionPartagee::Telle(Edit::Annotation { slot, .. }) if slot.before.is_none() => {
                let id = slot.after.as_deref()?.id();
                let reste = id.strip_prefix(A_COTE)?;
                reste.starts_with('-').then(|| id.to_string())
            }
            _ => None,
        };
        self.versions_a_cote
            .extend(geste.editions.iter().filter_map(posee));
    }
}

impl Store {
    /// **Les pose à côté**, chacune sous un nom neuf, à droite de la place qu'elle avait. `Ctrl+Z` retire la version posée, et ne
    /// touche pas au texte qui garde la place. Son onglet supprimé, la version l'attend : rendu, il la reçoit.
    pub(super) fn poser_les_recouverts(&mut self) {
        let retenus = (self.partage.as_mut()).map(|p| std::mem::take(&mut p.recouverts));
        for recouvert in retenus.unwrap_or_default() {
            let Some(rang) = (self.board(&recouvert.tableau)).map(|b| b.annotations.len()) else {
                if let Some(p) = self.partage.as_mut() {
                    p.recouverts.push(recouvert);
                }
                continue;
            };
            let Recouvert {
                tableau,
                mut note,
                ecrits,
                main,
            } = recouvert;
            let ancien = note.id().to_string();
            let nom = self.generate_id(A_COTE);
            note.set_id(nom.clone());
            note.translate(note.bounds().width + ECART_D_UNE_COPIE, 0.0);
            *note.reserve_mut() = note.reserve().d_une_copie();
            let pose = EditionPartagee::Telle(Edit::Annotation {
                board: tableau,
                slot: Slot::inserted(rang, note),
            });
            let editions = vec![pose];
            let geste = GestePartage { editions };
            self.faire_de_la_salle_de(main, &geste);
            if let Some(p) = self.partage.as_mut() {
                p.ranger_le_pas(geste.inverse(), (&ancien, &ecrits));
                p.versions_a_cote.push(nom);
            }
        }
    }
}

#[cfg(test)]
#[path = "recouverts_tests.rs"]
mod tests;
