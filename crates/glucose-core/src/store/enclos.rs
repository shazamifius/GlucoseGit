//! **L'enclos d'une IA** (fiche 554) : une IA branchée sur une seule membrane ne travaille pas dans
//! le document, elle travaille dans un **petit document** qui ne contient que ce qu'elle a le droit de
//! voir. Ce qu'elle y change est jugé, puis refait dans le vrai — en entier, ou pas du tout.
//!
//! # ENCLOS-1 — ce qui est caché n'existe pas
//!
//! Un filtre par outil oublie toujours un champ. Ici l'outil n'a pas le reste : il ne peut ni le dire,
//! ni le compter, ni se tromper dessus. Un nœud caché répond comme un nœud qui n'existe pas. Chaque
//! champ d'un nœud est nommé dans [`masque`] : un champ de plus au modèle ne compile pas tant qu'on n'a
//! pas dit s'il se montre.
//!
//! # ENCLOS-2 — le juge lit ce qui a changé, pas la recette
//!
//! Le petit document d'avant et celui d'après disent tout ce que l'appel a fait, quel que soit l'outil
//! ([`rejouer`]). Le vrai le refait nœud par nœud, dans un geste d'agent (AGENT-1) ; puis le juge en
//! retire un petit document neuf : s'il n'est pas celui que l'IA a laissé, ou si le geste a écrit
//! ailleurs que chez elle, rien ne se fait.
//!
//! # ENCLOS-3 — le vrai a pu bouger
//!
//! Le juge décide sur le vrai, au moment de refaire. Si ce que l'IA voit n'est plus ce qu'elle a vu,
//! l'appel est à recommencer sur un petit document neuf ([`super::agents::Refus::MembraneBouge`]).

mod mains;
mod masque;
mod noms;
mod poses;
mod rejouer;

use super::journal::signer_d_internet;
use super::membranes::Emport;
use super::Store;
use crate::hash::{hex_of, sha256};
use crate::salle::registre::{Empreinte, Permis, Reglage};
use crate::types::{Annotation, Board, Id, Project};
use noms::Noms;
pub use poses::Poses;
use std::collections::{HashMap, HashSet};

/// Le tableau d'un petit document : toujours ce nom, celui du vrai compterait les autres.
pub const ICI: &str = "ici";

/// **Un accès** : où l'IA écrit, et ce qu'elle lit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Acces {
    /// Le tableau de ses membranes.
    pub tableau: Id,
    /// **Ce qui a été réglé pour elle** : une fois, presque toujours. Deux administrateurs d'un canevas qui ont décidé sans se
    /// voir laissent deux réglages : un nœud ne se lit, ou ne s'écrit, que si **chacun** le permet
    /// ([`crate::salle::registre`]). Aucun réglage : elle n'a rien.
    pub reglages: Vec<Ouvre>,
    /// **La marque de l'accès** : quelques lettres et chiffres sans sens, devant le nom de chaque nœud
    /// qu'elle pose. Un nom qu'elle choisit ne se heurte ainsi à aucun nom caché ; elle ne la voit pas.
    pub marque: String,
    /// Le nom dont elle signe : ses nœuds à elle se lisent « toi ».
    pub signature: String,
}

/// **Les membranes qu'un réglage ouvre**, chacune avec ce qu'elle porte.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ouvre {
    /// Celles où elle écrit ; elle les lit aussi.
    pub ecrites: Vec<Id>,
    /// Celles qu'elle ne fait que lire.
    pub lues: Vec<Id>,
}

impl Ouvre {
    /// Ce que ces permis ouvrent sur ce tableau.
    pub fn sur(tableau: &str, permis: &[Permis]) -> Self {
        let ici = permis.iter().filter(|p| p.tableau == tableau);
        let (ecrites, lues): (Vec<_>, Vec<_>) = ici.partition(|p| p.ecrire);
        let noms = |p: Vec<&Permis>| p.into_iter().map(|p| p.membrane.clone()).collect();
        Self {
            ecrites: noms(ecrites),
            lues: noms(lues),
        }
    }
}

/// **Un petit document**, et de quoi juger ce qu'on y aura fait.
#[derive(Debug, Clone)]
pub struct Petit {
    /// Ce sur quoi l'IA travaille.
    pub store: Store,
    /// Ce qu'il était.
    avant: Project,
    noms: Noms,
    /// La membrane où se pose ce dont l'appel ne dit pas où, sous le nom qu'elle lit.
    chez: Id,
}

impl Acces {
    /// **L'accès que donne le registre d'un canevas partagé** : ses réglages qui valent, ensemble. Aucun s'ils ne se rejoignent
    /// sur aucun tableau : une IA ne travaille que sur un.
    ///
    /// Sa marque se tire de la clé : chaque appareil qui lui répond reconnaît ainsi ce qu'elle a posé par un autre.
    pub fn du_registre(cle: &Empreinte, reglages: &[(Empreinte, &Reglage)]) -> Option<Self> {
        let premier = reglages.first()?.1;
        let sur = |r: &Reglage, t: &Id| r.membranes.iter().any(|p| p.tableau == *t);
        let tableau = (premier.membranes.iter().map(|p| &p.tableau))
            .find(|t| reglages.iter().all(|(_, r)| sur(r, t)))?;
        let mut m = b"glucose/registre/marque".to_vec();
        m.extend_from_slice(cle);
        Some(Self {
            tableau: tableau.clone(),
            reglages: reglages
                .iter()
                .map(|(_, r)| Ouvre::sur(tableau, &r.membranes))
                .collect(),
            marque: hex_of(&sha256(&m))[..16].to_string(),
            signature: signer_d_internet(&premier.nom, &premier.hote),
        })
    }
}

impl Petit {
    /// Le nom, dans le vrai document, d'un nœud qu'elle voit ; aucun s'il n'y est pas.
    pub fn vrai_nom(&self, vu: &str) -> Option<&str> {
        self.noms.vrai(vu).map(String::as_str)
    }

    /// **La membrane où se pose ce dont l'appel ne dit pas où** : la première où elle écrit ; la première qu'elle lit, si elle
    /// n'écrit nulle part.
    pub fn chez(&self) -> &str {
        &self.chez
    }
}

impl Store {
    /// **Toutes les membranes du document**, chacune avec son tableau : ce qu'on peut donner à une IA.
    pub fn toutes_les_membranes(&self) -> impl Iterator<Item = (&Id, &Annotation)> {
        let boards = self.project.boards.iter();
        boards.flat_map(|b| {
            let siennes = b
                .annotations
                .iter()
                .filter(|a| super::membranes::est_une_membrane(a));
            siennes.map(move |a| (&b.id, a))
        })
    }

    /// **Ce que ces membranes portent**, elles comprises, sur ce tableau : ce qu'un accès y lit, ou y écrit.
    /// Celles qui n'y sont plus ne portent rien.
    pub fn portes_par(&self, tableau: &str, membranes: &[Id]) -> HashSet<Id> {
        let b = self.project.boards.iter().find(|b| b.id == tableau);
        b.map_or_else(HashSet::new, |b| portes(b, membranes.iter()))
    }

    /// **Ce que ce réglage laisse écrire**, sur ce tableau : le réglage de la membrane **la plus proche** l'emporte (552). « Lire
    /// seulement » se garde dans une membrane où elle écrit, et l'inverse.
    pub fn ecrits_par(&self, tableau: &str, reglage: &Ouvre) -> HashSet<Id> {
        let b = self.project.boards.iter().find(|b| b.id == tableau);
        b.map_or_else(HashSet::new, |b| ecrits(b, reglage))
    }

    /// **Le petit document de cet accès**, tel que le vrai est maintenant ; `None` si aucune de ses membranes n'est
    /// plus là.
    pub fn petit_document(&self, acces: &Acces) -> Option<Petit> {
        let (vrai, visibles) = ce_qu_elle_voit(&self.project, acces)?;
        let noms = Noms::donner(vrai, &visibles, &acces.marque);
        let mut store = Store::new("");
        let chez = la_sienne(vrai, acces, &visibles)?;
        store.revoir(masque::projet(&self.project, vrai, &noms, chez));
        let chez = noms.vu(chez)?.clone();
        let avant = store.project.clone();
        for donne in self.noms_de_la_marque(&acces.marque) {
            store.retenir_l_id(&donne);
        }
        store.selected_image_ids = noms.vus(&self.selected_image_ids).collect();
        store.selected_annotation_ids = noms.vus(&self.selected_annotation_ids).collect();
        store.hauteurs_montrees = (self.hauteurs_montrees.iter())
            .filter_map(|(id, h)| Some((noms.vu(id)?.to_string(), *h)))
            .collect();
        let ecrits = self.journal.provenances.get(&acces.tableau);
        store.journal.provenances = mains::sans_noms(ecrits, &noms, &acces.signature);
        Some(Petit {
            store,
            avant,
            noms,
            chez,
        })
    }
}

/// **Ce que cet accès montre** : ses membranes, ce qu'elles portent — l'appartenance écrite, celle que
/// la main déplace —, et les flèches dont chaque bout est montré. Une flèche qui mène à un autre tableau
/// ne l'est pas.
fn ce_qu_elle_voit<'a>(projet: &'a Project, acces: &Acces) -> Option<(&'a Board, HashSet<Id>)> {
    let vrai = projet.boards.iter().find(|b| b.id == acces.tableau)?;
    let la = |m: &Id| est_une_membrane(vrai, m);
    // Il écrivait quelque part, et plus rien n'en reste : ce qu'il ne faisait que lire ne se lit plus seul.
    let perdu = |o: &Ouvre| !o.ecrites.is_empty() && !o.ecrites.iter().any(la);
    if acces.reglages.iter().any(perdu) {
        return None;
    }
    let visibles = ouverts(vrai, acces, |o| {
        portes(vrai, o.ecrites.iter().chain(&o.lues))
    });
    (!visibles.is_empty()).then_some((vrai, visibles))
}

/// **Ce qu'il lui laisse écrire** : ce que chaque réglage laisse écrire, rien de ce qu'elle ne fait que lire ([`ecrits`]).
fn ce_qu_elle_ecrit(vrai: &Board, acces: &Acces) -> HashSet<Id> {
    ouverts(vrai, acces, |o| ecrits(vrai, o))
}

/// **Les nœuds que chaque réglage ouvre**, et les flèches tendues entre eux.
fn ouverts(vrai: &Board, acces: &Acces, un: impl Fn(&Ouvre) -> HashSet<Id>) -> HashSet<Id> {
    let mut chacun = acces.reglages.iter().map(un);
    // Aucun réglage n'ouvre rien : « ce que chacun permet » serait tout.
    let mut ouverts = chacun.next().unwrap_or_default();
    for un in chacun {
        ouverts.retain(|id| un.contains(id));
    }
    masque::cacher_les_fleches_du_dehors(vrai, &mut ouverts);
    ouverts
}

fn portes<'a>(b: &Board, membranes: impl Iterator<Item = &'a Id>) -> HashSet<Id> {
    let racines: Vec<Id> = membranes
        .filter(|m| est_une_membrane(b, m))
        .cloned()
        .collect();
    Emport::de(b, &[], &racines).ids().cloned().collect()
}

/// Voir [`Store::ecrits_par`]. Une membrane dite des deux façons ne fait que se lire.
fn ecrits(b: &Board, reglage: &Ouvre) -> HashSet<Id> {
    let membranes = (b.annotations.iter()).filter(|a| super::membranes::est_une_membrane(a));
    let autour: HashMap<&str, Option<&str>> =
        membranes.map(|a| (a.id(), a.membrane_id())).collect();
    let dit = |noms: &[Id], m: &str| noms.iter().any(|n| n == m);
    let s_ecrit = |id: &str, chez: Option<&str>| {
        let mut ici = if autour.contains_key(id) {
            Some(id)
        } else {
            chez
        };
        // Autant de pas que de membranes, et un : un document abîmé peut en ranger une dans elle-même.
        for _ in 0..=autour.len() {
            match ici {
                None => return false,
                Some(m) if dit(&reglage.lues, m) => return false,
                Some(m) if dit(&reglage.ecrites, m) => return autour.contains_key(m),
                Some(m) => ici = autour.get(m).copied().flatten(),
            }
        }
        false
    };
    let photos = b
        .images
        .iter()
        .map(|i| (i.id.as_str(), i.membrane_id.as_deref()));
    let notes = b.annotations.iter().map(|a| (a.id(), a.membrane_id()));
    (photos.chain(notes))
        .filter(|(id, chez)| s_ecrit(id, *chez))
        .map(|(id, _)| id.to_string())
        .collect()
}

/// Voir [`Petit::chez`] : son vrai nom.
fn la_sienne<'a>(vrai: &Board, acces: &'a Acces, visibles: &HashSet<Id>) -> Option<&'a Id> {
    let ecrits = ce_qu_elle_ecrit(vrai, acces);
    let mut ecrites = acces.reglages.iter().flat_map(|o| &o.ecrites);
    let mut toutes = (acces.reglages.iter()).flat_map(|o| o.ecrites.iter().chain(&o.lues));
    (ecrites.find(|m| ecrits.contains(*m))).or_else(|| toutes.find(|m| visibles.contains(*m)))
}

fn est_une_membrane(b: &Board, id: &str) -> bool {
    b.annotation(id)
        .is_some_and(super::membranes::est_une_membrane)
}

#[cfg(test)]
mod tests;
