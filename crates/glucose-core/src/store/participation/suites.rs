//! **Mes gestes sur une suite de cases, en route** (🐞 384) : un autre a touché le même storyboard avant qu'ils soient numérotés, alors
//! ils se refont sur ce qu'il a laissé (`storyboard/rejouer.rs`), par une lettre de plus que toutes les versions jouent pareil.
//!
//! **Le dernier répare, lui seul** : le premier numéroté n'a rien croisé, et celui que la salle a déjà fait suivre par un autre lui
//! laisse la suite. Il l'a croisé, et refait la sienne par-dessus ; ou il le connaissait, et l'a rangée en le voyant. Réparer quand même
//! écrivait sur une suite déjà dépassée : à trois, les réparations se croisaient sans fin.
//!
//! Croisée à son tour, la lettre qui répare se refait aussi. Elle part de tout ce qui est arrivé ici : à chaque tour, la première
//! numérotée n'est pas croisée, et n'écrit plus rien.
//!
//! **`Ctrl+Z` rend des places** : si la suite a changé depuis, elles tombent sur celles d'autres cases, et se refont de même.

use super::{Arrivee, EnAttente};
use crate::store::journal::partage::GestePartage;
use crate::store::journal::reste_ici::tableaux_d_ici;
use crate::store::journal::{Main, Transaction};
use crate::store::storyboard::rejouer::{
    en_suite, refaire_les_suites, suites_touchees, Lequel, Pose,
};
use crate::store::Store;
use crate::types::Project;
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Debug, Clone)]
struct EnRoute {
    lettre: String,
    main: Main,
    suites: HashSet<Lequel>,
    croisee: bool,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Suites {
    en_route: Vec<EnRoute>,
    /// Un appareil resté sur une version d'avant, qui ne refait rien.
    #[cfg(test)]
    pub(super) d_avant: bool,
}

/// Des gestes à moi, tels qu'ils se sont posés ici, à refaire ensemble.
pub(super) type ARefaire = (Main, Vec<Pose>);

impl Suites {
    /// Mon geste part sous ce nom.
    pub(super) fn partir(&mut self, lettre: &str, main: Main, suites: HashSet<Lequel>) {
        #[cfg(test)]
        if self.d_avant {
            return;
        }
        if !suites.is_empty() {
            self.en_route.push(EnRoute {
                lettre: lettre.to_string(),
                main,
                suites,
                croisee: false,
            });
        }
    }

    /// La lettre d'un autre s'applique avant les miennes.
    pub(super) fn croiser(&mut self, geste: &GestePartage) {
        if self.en_route.is_empty() {
            return;
        }
        let siennes = suites_touchees(geste);
        for r in &mut self.en_route {
            r.croisee |= !r.suites.is_disjoint(&siennes);
        }
    }

    /// **Le dernier geste d'un autre sur chaque suite**, parmi ce que la salle a déjà numéroté.
    pub(super) fn dernieres_des_autres(
        &self,
        arrivees: &VecDeque<Arrivee>,
        miennes: &VecDeque<EnAttente>,
    ) -> HashMap<Lequel, u64> {
        let mut dernieres = HashMap::new();
        if self.en_route.is_empty() {
            return dernieres;
        }
        let des_autres = |a: &&Arrivee| !miennes.iter().any(|(id, ..)| *id == a.id);
        for a in arrivees.iter().filter(des_autres) {
            for suite in suites_touchees(&a.geste) {
                let n = dernieres.entry(suite).or_insert(a.n);
                *n = a.n.max(*n);
            }
        }
        dernieres
    }

    /// Ma lettre repart sous un autre nom.
    pub(super) fn renommer(&mut self, vieux: &str, neuf: &str) {
        for r in self.en_route.iter_mut().filter(|r| r.lettre == vieux) {
            r.lettre = neuf.to_string();
        }
    }

    /// Cette lettre à moi revient numérotée. Croisée, elle se refait, et avec elle celles d'après qui touchent la même suite — sauf si
    /// un autre a touché cette suite après elle : c'est à lui.
    pub(super) fn revenu(
        &mut self,
        (lettre, n): (&str, u64),
        dernieres: &HashMap<Lequel, u64>,
        (file, poses): (&VecDeque<EnAttente>, &HashMap<String, GestePartage>),
    ) -> Option<ARefaire> {
        let k = self.en_route.iter().position(|r| r.lettre == lettre)?;
        let r = self.en_route.remove(k);
        let depassee = |s: &Lequel| dernieres.get(s).is_some_and(|d| *d > n);
        if !r.croisee || r.suites.iter().any(depassee) {
            return None;
        }
        let mut suites = r.suites;
        let mut noms = vec![r.lettre];
        for apres in &mut self.en_route[k..] {
            if !apres.suites.is_disjoint(&suites) {
                suites.extend(apres.suites.iter().cloned());
                noms.push(apres.lettre.clone());
                apres.croisee = false;
            }
        }
        let pose = |nom: &String| {
            let voulu = file.iter().find(|l| l.0 == *nom).map(|l| &l.3)?;
            Some((voulu.clone(), poses.get(nom).unwrap_or(voulu).clone()))
        };
        Some((r.main, noms.iter().filter_map(pose).collect()))
    }
}

/// Ce pas de ma pile vient de se poser ; `droites` : les suites qu'il touche, et qui tenaient avant lui. Une qui ne tient plus se refait.
pub(super) fn tenir_les_suites(
    projet: &mut Project,
    droites: &[Lequel],
    (voulu, pose): (&GestePartage, &mut Transaction),
) {
    if droites.iter().all(|l| en_suite(projet, l)) {
        return;
    }
    let geste = pose.a_partager(projet);
    (pose.edits).extend(refaire_les_suites(projet, &[(voulu.clone(), geste)]));
}

/// Les suites que ce pas touche, et qui tiennent aujourd'hui.
pub(super) fn droites(projet: &Project, geste: &GestePartage) -> Vec<Lequel> {
    let touchees = suites_touchees(geste).into_iter();
    touchees.filter(|l| en_suite(projet, l)).collect()
}

impl Store {
    pub(super) fn refaire_mes_suites(&mut self, a_refaire: Vec<ARefaire>) {
        for (main, gestes) in a_refaire {
            let edits = refaire_les_suites(&mut self.project, &gestes);
            self.publier_une_suite(main, Transaction { edits });
        }
    }

    /// **Une suite déjà rangée ici** s'écrit et part, sous cette main. Croisée en route, elle se refera.
    pub(super) fn publier_une_suite(&mut self, main: Main, mut refait: Transaction) {
        let Store {
            partage: Some(p),
            journal,
            project,
            proprietaire,
            appareil,
            ..
        } = self
        else {
            return;
        };
        refait.edits.retain(|e| !e.is_noop());
        refait.fondre();
        if refait.is_empty() {
            return; // La suite était déjà comme il faut : rien ne part, rien ne s'écrit.
        }
        // Ce qui a changé s'écrit et part, même si aucune case n'a changé de place au bout : sans cela, l'histoire l'ignorerait.
        let lettre = refait.a_partager(project);
        let suites = suites_touchees(&lettre);
        let ici = tableaux_d_ici(project, None);
        let nom = p.envoyer(
            main.clone(),
            lettre,
            (&ici, (appareil, proprietaire.as_deref())),
        );
        if let Some(nom) = &nom {
            p.suites.partir(nom, main.clone(), suites);
        }
        journal.publier_de_la_salle(refait, main, nom);
        self.bump_version();
    }
}

#[cfg(test)]
#[path = "suites_tests.rs"]
mod tests;
