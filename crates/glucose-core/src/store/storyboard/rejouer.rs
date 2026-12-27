//! **Deux gestes sur la même suite de cases** (🐞 384). Glisser une case est ma main : « cette case, à ce rang ». Ranger les autres est
//! une machine, et leurs places voyagent en valeurs : croisées par un autre glisser, deux cases finissaient à la même place, l'une
//! cachée sous l'autre.
//!
//! **La règle** : mes places se retirent, et ce que ma main voulait se refait sur la suite telle que l'autre l'a laissée. La même case
//! glissée par les deux va où le second l'a mise.

use super::ranger::{ranger_les_cases, remplacer_la_suite};
use super::Disposition;
use crate::store::journal::partage::{EditionPartagee, GestePartage};
use crate::store::journal::{Edit, Slot};
use crate::types::{Board, Project, Storyboard, StoryboardPanel};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Un geste : ce qu'il voulait, et ce qu'il a vraiment changé ici.
pub(in crate::store) type Pose = (GestePartage, GestePartage);

/// Un storyboard : son tableau, son nom.
pub(in crate::store) type Lequel = (String, String);

/// Ce qu'un geste veut d'une suite de cases.
#[derive(Debug, Default)]
struct Voeu {
    /// Ces cases à ces rangs, dans l'ordre des rangs.
    places: Vec<(i32, String)>,
    /// Le coin de la première place, s'il le change.
    origine: Option<(f64, f64)>,
}

/// Ce qu'une case tient de sa suite : son rang et son cadre.
fn sa_place(c: &StoryboardPanel) -> (i32, [f64; 4]) {
    (c.order, [c.x, c.y, c.width, c.height])
}

/// Chaque case dont ce geste change la place : avant, après.
fn deplacees(
    geste: &GestePartage,
) -> BTreeMap<Lequel, HashMap<&str, [Option<&StoryboardPanel>; 2]>> {
    let mut toutes: BTreeMap<Lequel, HashMap<&str, [Option<&StoryboardPanel>; 2]>> =
        BTreeMap::new();
    for e in &geste.editions {
        let EditionPartagee::Telle(Edit::Panel { board, slot }) = e else {
            continue;
        };
        for (cote, c) in [slot.before.as_deref(), slot.after.as_deref()]
            .into_iter()
            .enumerate()
        {
            let Some(c) = c else { continue };
            let suite = toutes
                .entry((board.clone(), c.storyboard.clone()))
                .or_default();
            let [avant, apres] = suite.entry(c.id.as_str()).or_insert([None, None]);
            // Écrite plusieurs fois : d'où elle partait d'abord, où elle est à la fin. Une version d'avant écrit une case à la
            // place d'une autre : chacune est l'« après » d'une place et l'« avant » d'une autre.
            match cote {
                0 => *avant = avant.or(Some(c)),
                _ => *apres = Some(c),
            }
        }
    }
    for suite in toutes.values_mut() {
        suite.retain(|_, [a, b]| a.map(sa_place) != b.map(sa_place));
    }
    toutes.retain(|_, suite| !suite.is_empty());
    toutes
}

/// Les storyboards dont ce geste change la suite.
pub(in crate::store) fn suites_touchees(geste: &GestePartage) -> HashSet<Lequel> {
    deplacees(geste).into_keys().collect()
}

impl Voeu {
    fn lire(suite: &HashMap<&str, [Option<&StoryboardPanel>; 2]>) -> Self {
        let mut restees: Vec<(i32, i32, &str)> = Vec::new();
        let mut places = Vec::new();
        for (id, cotes) in suite {
            match cotes {
                [Some(a), Some(b)] => restees.push((a.order, b.order, id)),
                [None, Some(b)] => places.push((b.order, id.to_string())),
                _ => {}
            }
        }
        // **Celles que la main a prises** : hors de la plus longue suite qui a gardé son ordre. Les autres n'ont fait que glisser.
        restees.sort_unstable();
        let gardees = la_plus_longue(&restees.iter().map(|r| r.1).collect::<Vec<_>>());
        let prises = (restees.iter().enumerate()).filter(|(k, _)| !gardees.contains(k));
        places.extend(prises.map(|(_, (_, rang, id))| (*rang, id.to_string())));
        places.sort_unstable();
        let premiere = |cote: usize| {
            let mut ici = suite.values().filter_map(move |c| c[cote]);
            ici.find(|c| c.order == 0).map(|c| (c.x, c.y))
        };
        Voeu {
            places,
            origine: premiere(1).filter(|o| premiere(0).is_some_and(|avant| avant != *o)),
        }
    }

    /// Ces cases, comme il les veut.
    fn exaucer(&self, suite: &mut Vec<StoryboardPanel>) {
        let prises: Vec<_> = (self.places.iter())
            .filter_map(|(rang, id)| {
                let ici = suite.iter().position(|c| c.id == *id)?;
                Some((*rang, suite.remove(ici)))
            })
            .collect();
        for (rang, c) in prises {
            suite.insert(usize::try_from(rang).unwrap_or(0).min(suite.len()), c);
        }
    }
}

/// Les rangs d'une plus longue suite croissante de `valeurs`.
fn la_plus_longue(valeurs: &[i32]) -> HashSet<usize> {
    // Pour chacune : la longueur de la meilleure qui finit là, et celle d'avant.
    let mut fins: Vec<(usize, Option<usize>)> = Vec::with_capacity(valeurs.len());
    for (k, v) in valeurs.iter().enumerate() {
        let avant = (0..k)
            .filter(|&j| valeurs[j] < *v)
            .max_by_key(|&j| fins[j].0);
        fins.push((avant.map_or(1, |j| fins[j].0 + 1), avant));
    }
    let mut ici = (0..fins.len()).max_by_key(|&k| fins[k].0);
    let mut suite = HashSet::new();
    while let Some(k) = ici {
        suite.insert(k);
        ici = fins[k].1;
    }
    suite
}

/// Les places de ce geste, et elles seules, qui se retirent : ni un mot écrit dans une case, ni une case neuve ou retirée.
fn retirer_les_places(geste: &GestePartage, projet: &mut Project) -> Vec<Edit> {
    let mut retour = geste.inverse();
    retour.editions.retain_mut(|e| match e {
        EditionPartagee::Telle(Edit::Panel { slot, .. }) => {
            let (Some(ici), Some(la)) = (&slot.before, &mut slot.after) else {
                return false;
            };
            if ici.id != la.id {
                return false;
            }
            let (order, [x, y, width, height]) = sa_place(la);
            **la = StoryboardPanel {
                order,
                x,
                y,
                width,
                height,
                ..(**ici).clone()
            };
            true
        }
        EditionPartagee::Telle(Edit::Image { slot, .. }) => {
            slot.before.is_some() && slot.after.is_some()
        }
        EditionPartagee::Deplacement(d) => d.annotations.is_empty() && d.folders.is_empty(),
        EditionPartagee::Telle(_) => false,
    });
    retour.appliquer(projet).realisee.edits
}

fn les_cases(b: &Board, sb: &str) -> Vec<StoryboardPanel> {
    let mut cases: Vec<_> = (b.panels.iter())
        .filter(|c| c.storyboard == sb)
        .cloned()
        .collect();
    cases.sort_by_key(|c| c.order);
    cases
}

/// **Chaque case a son rang et sa place à elle**, de un en un.
pub(in crate::store) fn en_suite(projet: &Project, (board, sb): &Lequel) -> bool {
    let Some(b) = projet.boards.iter().find(|b| b.id == *board) else {
        return true;
    };
    let cases = les_cases(b, sb);
    let places: HashSet<_> = cases
        .iter()
        .map(|c| (c.x.to_bits(), c.y.to_bits()))
        .collect();
    places.len() == cases.len()
        && cases
            .iter()
            .enumerate()
            .all(|(k, c)| usize::try_from(c.order) == Ok(k))
}

/// **Refait ces gestes, déjà posés, sur la suite que les autres ont laissée** ; du plus ancien au plus récent. Rend ce qu'il a changé.
pub(in crate::store) fn refaire_les_suites(projet: &mut Project, gestes: &[Pose]) -> Vec<Edit> {
    let mut edits: Vec<Edit> = Vec::new();
    for (_, g) in gestes.iter().rev() {
        edits.extend(retirer_les_places(g, projet));
    }
    let voeux: Vec<_> = gestes.iter().map(|(voulu, _)| deplacees(voulu)).collect();
    let touches: HashSet<&Lequel> = voeux.iter().flat_map(|v| v.keys()).collect();
    let mut touches: Vec<&Lequel> = touches.into_iter().collect();
    touches.sort_unstable();
    for lequel in touches {
        let (board, sb) = lequel;
        let Some(b) = projet.boards.iter_mut().find(|b| b.id == *board) else {
            continue;
        };
        let Some(storyboard) = b.storyboards.iter().find(|s| s.id == *sb) else {
            continue;
        };
        let (grille, bande) = (storyboard.grille, storyboard.bande());
        let miennes: Vec<_> = voeux.iter().filter_map(|v| v.get(lequel)).collect();
        // Une case neuve est encore posée là où ma suite la voulait, sur celle d'un autre : aucune image n'est à elle.
        let neuve = |c: &StoryboardPanel| {
            (miennes.iter()).any(|v| matches!(v.get(c.id.as_str()), Some([None, Some(_)])))
        };
        for (k, c) in b.panels.iter_mut().enumerate().filter(|(_, c)| neuve(c)) {
            let avant = c.clone();
            (c.width, c.height) = (0.0, 0.0);
            edits.push(Edit::Panel {
                board: board.clone(),
                slot: Slot::changed(k, avant, c.clone()),
            });
        }
        let mut suite = les_cases(b, sb);
        let premiere = suite.iter().find(|c| !neuve(c)).or(suite.first());
        let Some(mut origine) = premiere.map(|c| (c.x, c.y)) else {
            continue;
        };
        for voeu in miennes.into_iter().map(Voeu::lire) {
            voeu.exaucer(&mut suite);
            origine = voeu.origine.unwrap_or(origine);
        }
        let d = Disposition {
            grille,
            origine,
            nombre: suite.len(),
            bande,
        };
        edits.extend(ranger_les_cases(b, sb, d, suite, None));
    }
    edits
}

/// **Repose cette case, sous son nom, à son rang** dans la suite telle qu'elle est (🐞 410) : les suivantes reculent d'une place, leurs
/// images avec elles. Rien si elle y est encore, ou si son storyboard n'est plus là.
pub(in crate::store) fn reposer_la_case(
    projet: &mut Project,
    tableau: &str,
    case: &StoryboardPanel,
) -> Vec<Edit> {
    let Some(b) = projet.boards.iter_mut().find(|b| b.id == tableau) else {
        return Vec::new();
    };
    let mut suite = les_cases(b, &case.storyboard);
    let sien = b.storyboards.iter().find(|s| s.id == case.storyboard);
    let (Some(sien), Some(premiere)) = (sien, suite.first()) else {
        return Vec::new();
    };
    if b.panels.iter().any(|c| c.id == case.id) {
        return Vec::new();
    }
    let d = Disposition {
        grille: sien.grille,
        origine: (premiere.x, premiere.y),
        nombre: suite.len() + 1,
        bande: sien.bande(),
    };
    let rang = usize::try_from(case.order).unwrap_or(0).min(suite.len());
    // Sans cadre jusqu'à ce qu'elle ait sa place : là où elle était, les images sont à une autre.
    let (width, height) = (0.0, 0.0);
    let sienne = StoryboardPanel {
        width,
        height,
        ..case.clone()
    };
    suite.insert(rang, sienne);
    ranger_les_cases(b, &case.storyboard, d, suite, None)
}

/// **Repose ce storyboard, ses cases où elles étaient** (🐞 410). Rien s'il y est encore, ou si son tableau n'est plus là.
pub(in crate::store) fn reposer_le_storyboard(
    projet: &mut Project,
    tableau: &str,
    (rang, storyboard): (usize, &Storyboard),
    cases: &[StoryboardPanel],
) -> Vec<Edit> {
    let ici = projet.boards.iter_mut().find(|b| b.id == tableau);
    let Some(b) = ici.filter(|b| b.storyboards.iter().all(|s| s.id != storyboard.id)) else {
        return Vec::new();
    };
    let rang = rang.min(b.storyboards.len());
    b.storyboards.insert(rang, storyboard.clone());
    let mut edits = vec![Edit::Storyboard {
        board: tableau.to_string(),
        slot: Slot::inserted(rang, storyboard.clone()),
    }];
    let cases = cases.to_vec();
    edits.extend(remplacer_la_suite(
        tableau,
        &mut b.panels,
        &storyboard.id,
        cases,
    ));
    edits
}
