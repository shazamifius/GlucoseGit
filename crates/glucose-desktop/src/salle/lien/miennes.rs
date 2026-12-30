//! **Reconnaître ses propres lettres** (PARTAGE-5) : la mienne est celle que j'ai scellée, morceau par morceau.
//!
//! Le nom d'une lettre ne le dit pas : la marque qui le commence se tire au sort, et deux présents peuvent tirer la même. Prise pour
//! la mienne, la lettre d'un autre ne s'appliquerait pas ici, et la mienne s'appliquerait deux fois. Le scellé, lui, porte un
//! nonce que ce fil vient de tirer : la salle le rend tel quel, et personne d'autre n'a le même.
//!
//! **Rien à garder d'une ouverture à l'autre** : qui ferme et revient prend une marque neuve, et compare son document à celui de la
//! salle sans chercher ses lettres ([`glucose_core::store::Store::revenir_dans_la_salle`]).

use super::Fil;
use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

/// Ce qu'il faut pour reconnaître les siennes.
pub(super) struct Miennes {
    /// La marque de mes lettres, que la boucle dit une fois ([`super::Lien::signer`]).
    marque: Arc<OnceLock<String>>,
    /// Les morceaux de mes lettres en attente dont le dernier exemplaire revenu porte mon scellé.
    revenus: HashSet<String>,
}

impl Miennes {
    pub(super) fn de(marque: Arc<OnceLock<String>>) -> Self {
        let revenus = HashSet::new();
        Self { marque, revenus }
    }
}

impl Fil {
    /// **Un morceau numéroté arrive** : porte-t-il le scellé d'un des miens ? Un autre du même nom, venu après, prend sa place dans
    /// la lettre qui se réassemble : elle n'est plus la mienne.
    pub(super) fn noter_le_morceau(&mut self, l: &str, o: &str) {
        let mut les_miens = self.envoyes.iter().flat_map(|(_, parts)| parts);
        if les_miens.any(|(mien, scelle)| mien == l && scelle == o) {
            self.miennes.revenus.insert(l.to_string());
        } else {
            self.miennes.revenus.remove(l);
        }
    }

    /// **Le nom d'une lettre entière, tel que la boucle doit le lire** : le sien si elle est la mienne — elle ne se garde plus, ni
    /// celles d'avant : la salle ne les a pas reçues, et le magasin les renvoie lui-même. Celle d'un autre qui porterait mon nom
    /// en reçoit un que je ne donne jamais.
    pub(super) fn nommer(&mut self, id: String, n: u64) -> String {
        let revenus = &self.miennes.revenus;
        let entiere = |parts: &[(String, String)]| parts.iter().all(|(l, _)| revenus.contains(l));
        let mienne = (self.envoyes.iter()).position(|(e, parts)| *e == id && entiere(parts));
        if let Some(i) = mienne {
            for (l, _) in self.envoyes.drain(..=i).flat_map(|(_, parts)| parts) {
                self.miennes.revenus.remove(&l);
            }
            self.en_route.revenue(&id);
            return id;
        }
        let ma_marque = self.miennes.marque.get();
        let a_mon_nom =
            ma_marque.is_some_and(|m| id.rsplit_once('-').is_some_and(|(de, _)| de == m));
        if a_mon_nom || self.envoyes.iter().any(|(e, _)| *e == id) {
            return format!("{id}~{n}");
        }
        id
    }
}
