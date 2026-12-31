//! **Les noms d'un petit document** : ceux du vrai, sans la marque de l'accès.
//!
//! Un nœud que l'IA pose sous un nom déjà pris hors de sa membrane ne peut pas être refusé : « déjà
//! pris » dirait qu'il existe. Il prend donc dans le vrai document le nom qu'elle a choisi derrière la
//! marque de son accès (`k7:rapport`), et elle lit `rapport`.

use crate::store::Store;
use crate::types::{Annotation, Board, Id};
use std::collections::{HashMap, HashSet};

/// Qui s'appelle comment, dans les deux sens.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Noms {
    vus: HashMap<Id, Id>,
    vrais: HashMap<Id, Id>,
}

/// Le nom qu'elle a choisi, si ce nœud porte sa marque : `k7:rapport`, ou `k7.2:rapport` quand le
/// premier était pris.
fn sans_marque<'a>(id: &'a str, marque: &str) -> Option<&'a str> {
    let (tete, reste) = id.split_once(':')?;
    let rang = tete.strip_prefix(marque)?;
    let marquee = rang.is_empty()
        || rang
            .strip_prefix('.')
            .is_some_and(|n| n.parse::<u32>().is_ok());
    marquee.then_some(reste)
}

impl Store {
    /// **Les noms que cet accès a déjà donnés**, ceux de ses nœuds retirés compris : aucun ne se redonne (🐞 549). Les siens
    /// seulement : le compte des autres lui dirait qu'ils existent.
    pub(super) fn noms_de_la_marque(&self, marque: &str) -> HashSet<Id> {
        let mut noms = HashSet::new();
        self.journal.chaque_nom_donne(|id| {
            if sans_marque(id, marque).is_some() {
                noms.insert(id.to_string());
            }
        });
        noms
    }
}

/// Les nœuds de ce tableau, photos d'abord, dans l'ordre du dessin.
fn noeuds(b: &Board) -> impl Iterator<Item = &str> {
    let images = b.images.iter().map(|i| i.id.as_str());
    images.chain(b.annotations.iter().map(Annotation::id))
}

impl Noms {
    /// **Donne un nom à chaque nœud visible**, jamais deux fois le même : les siens gardent celui
    /// qu'elle a choisi, même quand l'utilisateur fait entrer un nœud qui le portait déjà.
    pub(super) fn donner(vrai: &Board, visibles: &HashSet<Id>, marque: &str) -> Self {
        let mut noms = Self::default();
        let la = || noeuds(vrai).filter(|id| visibles.contains(*id));
        let siens = la().filter_map(|id| Some((id, sans_marque(id, marque)?)));
        let autres = la()
            .filter(|id| sans_marque(id, marque).is_none())
            .map(|id| (id, id));
        for (vrai, voulu) in siens.chain(autres) {
            let mut vu = voulu.to_string();
            let mut rang = 2;
            while noms.vrais.contains_key(&vu) {
                vu = format!("{voulu} ({rang})");
                rang += 1;
            }
            noms.vus.insert(vrai.to_string(), vu.clone());
            noms.vrais.insert(vu, vrai.to_string());
        }
        noms
    }

    /// Le nom qu'elle lit ; aucun si ce nœud lui est caché.
    pub(super) fn vu(&self, vrai: &str) -> Option<&Id> {
        self.vus.get(vrai)
    }

    pub(super) fn vus<'a>(&'a self, vrais: &'a [Id]) -> impl Iterator<Item = Id> + 'a {
        vrais.iter().filter_map(|id| self.vu(id).cloned())
    }

    /// Le nom dans le vrai document ; aucun si ce nœud n'y est pas encore.
    pub(super) fn vrai(&self, vu: &str) -> Option<&Id> {
        self.vrais.get(vu)
    }

    /// **Un nœud neuf reçoit son vrai nom** : le sien, derrière la marque, le premier que personne ne
    /// porte.
    pub(super) fn nommer(&mut self, vu: &str, marque: &str, pris: impl Fn(&str) -> bool) -> Id {
        let mut vrai = format!("{marque}:{vu}");
        let mut rang = 2;
        while pris(&vrai) {
            vrai = format!("{marque}.{rang}:{vu}");
            rang += 1;
        }
        self.vus.insert(vrai.clone(), vu.to_string());
        self.vrais.insert(vu.to_string(), vrai.clone());
        vrai
    }
}
