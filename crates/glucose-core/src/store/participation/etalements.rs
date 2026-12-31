//! **Deux appareils ouvrent la même minimisée** (🐞 383) : supprimée ou étirée, elle étale ce qu'elle portait, et écarte ses voisins.
//! La supprimer est ma main ; l'étaler, une machine. Deux fois au même moment, les deux étalements s'ajoutaient : le contenu et les
//! voisins partaient deux fois trop loin.
//!
//! **La règle** : une lettre d'avant la mienne a déjà ouvert cette membrane, alors mon étalement se retire, et lui seul. Le reste de
//! mon geste demeure, et rien ne se dit : le résultat est celui que chacun voulait.
//!
//! Croisé par un simple glisser, rien ne se retire : le pas de la main s'ajoute à la place étalée.
//!
//! **Seuls les pas se retirent** : une taille, un mode voyagent en valeurs, et deux fois la même n'ajoutent rien.

use super::rangements::les_pas;
use super::{portes, Participation};
use crate::store::journal::partage::{EditionPartagee, GestePartage};
use crate::store::journal::reste_ici::tableaux_d_ici;
use crate::store::journal::{Edit, Etiquette, Main, Placeur};
use crate::store::storyboard::rejouer::{suites_touchees, Lequel};
use crate::store::Store;
use crate::types::{Annotation, MembraneMode};
use std::collections::{HashMap, HashSet};

/// Un de mes gestes qui ouvrent des minimisées, parti et pas encore numéroté.
#[derive(Debug, Clone)]
struct EnRoute {
    lettre: String,
    main: Main,
    geste: GestePartage,
    /// Celles qu'il ouvre, et ce que chacune portait.
    ouvre: HashMap<String, HashSet<String>>,
    /// Celles qu'une lettre d'avant la mienne a ouvertes, et ce que cette lettre a déplacé.
    deja: HashMap<String, HashSet<String>>,
}

/// Mes étalements en route.
#[derive(Debug, Clone, Default)]
pub(super) struct Etalements(Vec<EnRoute>);

/// Un étalement de trop.
pub(super) struct DeTrop {
    main: Main,
    /// Les pas qui le défont.
    pas: GestePartage,
    /// Ce qui défait mon geste, tel que ma pile le garde ; et ce qu'il doit en rester : rien, si tout était déjà fait.
    dans_ma_pile: (GestePartage, GestePartage),
}

fn minimisee(a: Option<&Annotation>) -> bool {
    matches!(a, Some(Annotation::Membrane { mode, .. }) if *mode == MembraneMode::Minimized)
}

/// Ce que ce geste ouvre (`true`), ou referme : le nom de chaque minimisée.
fn change(geste: &GestePartage, ouvre: bool) -> impl Iterator<Item = &str> {
    geste.editions.iter().filter_map(move |e| {
        let EditionPartagee::Telle(Edit::Annotation { slot, .. }) = e else {
            return None;
        };
        let (avant, apres) = match ouvre {
            true => (slot.before.as_deref(), slot.after.as_deref()),
            false => (slot.after.as_deref(), slot.before.as_deref()),
        };
        (minimisee(avant) && !minimisee(apres))
            .then(|| avant.map(Annotation::id))
            .flatten()
    })
}

/// Ce que chacune portait : ce que son départ a mis dehors.
fn dedans(geste: &GestePartage, membrane: &str) -> HashSet<String> {
    let sorti = |e: &EditionPartagee| match e {
        EditionPartagee::Telle(Edit::Annotation { slot, .. }) => (slot.before.as_ref())
            .filter(|a| a.membrane_id() == Some(membrane))
            .map(|a| a.id().to_string()),
        EditionPartagee::Telle(Edit::Image { slot, .. }) => (slot.before.as_ref())
            .filter(|i| i.membrane_id.as_deref() == Some(membrane))
            .map(|i| i.id.clone()),
        _ => None,
    };
    geste.editions.iter().filter_map(sorti).collect()
}

/// Un geste qui part, et qu'une lettre d'avant la mienne peut faire mentir : une machine y a posé des places.
pub(super) enum Suivi {
    Rien,
    Place(Placeur, Main, GestePartage),
    Ouvre(Main, GestePartage),
    /// Une suite de cases ([`super::suites`]).
    Suite(Main, HashSet<Lequel>),
}

impl Suivi {
    pub(super) fn de(etiquette: Option<Etiquette>, main: &Main, geste: &GestePartage) -> Suivi {
        match etiquette {
            Some(Etiquette::Place(qui)) => Suivi::Place(qui, main.clone(), geste.clone()),
            _ if change(geste, true).next().is_some() => Suivi::Ouvre(main.clone(), geste.clone()),
            _ => match suites_touchees(geste) {
                suites if suites.is_empty() => Suivi::Rien,
                suites => Suivi::Suite(main.clone(), suites),
            },
        }
    }
}

impl Participation {
    /// Ce geste à moi est parti sous ce nom.
    pub(super) fn suivre(&mut self, nom: &str, suivi: Suivi) {
        match suivi {
            Suivi::Rien => {}
            Suivi::Place(qui, main, geste) => self.rangements.partir(nom, (qui, main), &geste),
            Suivi::Ouvre(main, geste) => self.etalements.partir(nom, main, geste),
            Suivi::Suite(main, suites) => self.suites.partir(nom, main, suites),
        }
    }
}

/// Les noms que ce geste déplace d'un pas, flèches comprises.
fn deplaces(geste: &GestePartage) -> HashSet<String> {
    let noms = |e: &EditionPartagee| match e {
        EditionPartagee::Deplacement(d) => (d.images.iter())
            .chain(&d.annotations)
            .chain(&d.folders)
            .chain(d.bouts.iter().map(|(id, _)| id))
            .cloned()
            .collect(),
        EditionPartagee::Telle(_) => Vec::new(),
    };
    geste.editions.iter().flat_map(noms).collect()
}

/// Ce geste en deux : les pas de ceux que `lesquels` désigne, puis tout le reste.
fn partager(
    geste: &GestePartage,
    lesquels: impl Fn(&String) -> bool,
) -> (GestePartage, GestePartage) {
    let (mut eux, mut reste) = (GestePartage::default(), GestePartage::default());
    for e in &geste.editions {
        let EditionPartagee::Deplacement(d) = e else {
            reste.editions.push(e.clone());
            continue;
        };
        for (cote, vers) in [(true, &mut eux), (false, &mut reste)] {
            let mut d = d.clone();
            for noms in [&mut d.images, &mut d.annotations, &mut d.folders] {
                noms.retain(|id| lesquels(id) == cote);
            }
            d.bouts.retain(|(id, _)| lesquels(id) == cote);
            if d.images.len() + d.annotations.len() + d.folders.len() + d.bouts.len() > 0 {
                vers.editions.push(EditionPartagee::Deplacement(d));
            }
        }
    }
    (eux, reste)
}

impl Etalements {
    /// Mon geste part sous ce nom : ouvre-t-il une minimisée ?
    pub(super) fn partir(&mut self, lettre: &str, main: Main, geste: GestePartage) {
        let ouvre: HashMap<_, _> = change(&geste, true)
            .map(|m| (m.to_string(), dedans(&geste, m)))
            .collect();
        if !ouvre.is_empty() && !les_pas(&geste).is_empty() {
            self.0.push(EnRoute {
                lettre: lettre.to_string(),
                main,
                geste,
                ouvre,
                deja: HashMap::new(),
            });
        }
    }

    /// Mon `Ctrl+Z` vient de le défaire : son étalement avec lui.
    pub(super) fn suivre_la_pile(&mut self, joue: &GestePartage) {
        self.0.retain(|r| r.geste.inverse() != *joue);
    }

    /// La lettre d'un autre s'applique avant les miennes.
    pub(super) fn croiser(&mut self, geste: &GestePartage) {
        for r in &mut self.0 {
            for m in change(geste, false) {
                r.deja.remove(m);
            }
            let deja = change(geste, true).filter(|m| r.ouvre.contains_key(*m));
            r.deja
                .extend(deja.map(|m| (m.to_string(), deplaces(geste))));
        }
    }

    /// Ma lettre repart sous un autre nom.
    pub(super) fn renommer(&mut self, vieux: &str, neuf: &str) {
        for r in self.0.iter_mut().filter(|r| r.lettre == vieux) {
            r.lettre = neuf.to_string();
        }
    }

    /// Cette lettre à moi revient numérotée ; `pose` : ce qu'elle a vraiment fait ici. Rend ce qu'elle a étalé de trop.
    pub(super) fn revenu(&mut self, lettre: &str, pose: Option<&GestePartage>) -> Option<DeTrop> {
        let k = self.0.iter().position(|r| r.lettre == lettre)?;
        let r = self.0.remove(k);
        if r.deja.is_empty() {
            return None;
        }
        let tout = r.deja.len() == r.ouvre.len();
        // Une autre minimisée, que j'ai ouverte seul, garde le sien : ne se retire que ce que l'autre a déplacé aussi.
        let de_trop = |id: &String| {
            tout || (r.deja.iter())
                .any(|(m, partis)| partis.contains(id) || r.ouvre[m].contains(id))
        };
        let pose = pose.unwrap_or(&r.geste);
        let (pas, mut reste) = partager(&portes::avec_ses_portes(pose, &r.geste), de_trop);
        // Tout était déjà fait : ce pas de ma pile ne déferait rien.
        let dit = |e: &EditionPartagee| matches!(e, EditionPartagee::Telle(_));
        if tout && !pose.editions.iter().any(dit) {
            reste.editions.clear();
        }
        Some(DeTrop {
            main: r.main,
            pas: pas.inverse(),
            dans_ma_pile: (r.geste.inverse(), reste.inverse()),
        })
    }
}

impl Store {
    /// **Mes étalements de trop se retirent**, chacun par une lettre que toutes les versions jouent pareil. Ma pile les suit :
    /// `Ctrl+Z` rend la membrane que moi seul ai retirée, sans défaire deux fois son étalement.
    pub(super) fn retirer_mes_etalements(&mut self, de_trop: Vec<DeTrop>) {
        for d in de_trop {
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
            let (defaire, reste) = d.dans_ma_pile;
            p.corriger_ce_pas(&defaire, reste);
            let realisee = d.pas.appliquer(project).realisee;
            if realisee.is_empty() {
                continue;
            }
            let ici = tableaux_d_ici(project, None);
            let nom = p.envoyer(
                d.main.clone(),
                realisee.a_partager(project),
                (&ici, (appareil, proprietaire.as_deref())),
            );
            journal.publier_tel(realisee, d.main, nom);
            self.settle_navigation();
            self.bump_version();
        }
    }
}

#[cfg(test)]
#[path = "etalements_tests.rs"]
mod tests;
