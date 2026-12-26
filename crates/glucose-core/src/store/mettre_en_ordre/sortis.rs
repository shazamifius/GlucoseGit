//! **Ce qu'une main a sorti d'un fil exprès** (fiche 587) : « Ranger » ne le ramène pas.
//!
//! Un nœud neuf posé à côté d'un fil et un nœud qu'on en a écarté se ressemblent. L'histoire du document les sépare : chaque
//! rangement y laisse un écrit de l'IA de Glucose, qui nomme les nœuds qu'il a mis en fil. **Un nœud est sorti** si le dernier
//! de ces écrits qui le nomme vaut encore, si une main l'a déplacé depuis, et s'il n'est plus dans la colonne.
//!
//! Ce qui ne compte pas : une poussée (elle vient d'un geste qui écrit aussi autre chose), la membrane qui l'emporte, un
//! glisser à l'intérieur de la colonne, un rangement défait par `Ctrl+Z`. Sans histoire, ou allégée, personne n'est sorti.

use super::arbre::Arbre;
use super::fils::{colonne, fils};
use super::Savoir;
use crate::persist::histoire::{Auteur, Geste, Ouvert, L_IA_DE_GLUCOSE};
use crate::store::journal::{Edit, Suivi, Transaction};
use crate::types::{Annotation, Board, Project};
use std::collections::{HashMap, HashSet};

/// **La ligne d'un rangement** : ce que lit l'utilisateur, à l'écran et dans la Time Machine.
pub fn dit_le_rangement(fils: usize) -> String {
    match fils {
        1 => "1 fil rangé".to_string(),
        n => format!("{n} fils rangés"),
    }
}

/// **La ligne d'un rangement défait par un geste neuf** ([`Store::revenir_d_un_ordre`](crate::store::Store::revenir_d_un_ordre)) :
/// les nœuds qu'il a ramenés ne sont pas sortis de leur fil par une main, et « Ranger » les reprend.
pub const RANGEMENT_DEFAIT: &str = "Rangement défait";

/// **La ligne d'un « Revenir » qui se retire** (🐞 380) : le rangement est de nouveau là, sans qu'une main ait rien déplacé.
pub const RANGEMENT_REMIS: &str = "Rangement remis";

/// Cet écrit est-il celui d'un rangement, ou de son retour ? Il n'est pas une correction : une IA qui relit ce que l'humain a
/// changé l'écarte.
pub fn est_un_rangement(auteur: Option<&Auteur>, texte: &str) -> bool {
    let nombre = texte.split(' ').next().and_then(|n| n.parse().ok());
    auteur.is_some_and(|a| a.agent && a.nom == L_IA_DE_GLUCOSE)
        && ([RANGEMENT_DEFAIT, RANGEMENT_REMIS].contains(&texte)
            || nombre.is_some_and(|n| dit_le_rangement(n) == texte))
}

/// **Les nœuds hors de la colonne de leur fil** : neufs, ou sortis. L'histoire ne se lit que s'il y en a.
pub fn hors_de_leur_fil(board: &Board, savoir: &Savoir) -> Vec<String> {
    let arbre = Arbre::de(board);
    let sans_dehors = Savoir {
        dehors: HashSet::new(),
        ..savoir.clone()
    };
    let mut dehors = Vec::new();
    for f in fils(board, &arbre, &sans_dehors) {
        let dedans = colonne(&arbre, &f);
        let Some(zone) = (dedans.iter().map(|i| arbre.noeuds[*i].boite)).reduce(|a, b| a.union(b))
        else {
            continue;
        };
        let loin = |i: &&usize| !dedans.contains(*i) && !zone.overlaps(arbre.noeuds[**i].boite);
        dehors.extend(
            f.iter()
                .filter(loin)
                .map(|i| arbre.noeuds[*i].id.to_string()),
        );
    }
    dehors
}

/// Un nœud qu'on suit vers le passé, avec la membrane qui le porte.
struct Suivie {
    noeud: Suivi,
    membrane: Option<Suivi>,
    /// Le geste du dernier rangement qui l'a mis dans un fil.
    range: usize,
}

/// **Parmi ces nœuds, ceux qu'une main a sortis.** `relire` rend le geste de ce rang ; un geste qui ne se relit pas arrête
/// tout, et personne n'est sorti.
pub fn sortis(
    o: &Ouvert,
    candidats: &[String],
    mut relire: impl FnMut(usize) -> Option<Geste>,
) -> HashSet<String> {
    let mut rangements: HashMap<usize, Vec<&str>> = HashMap::new();
    for n in &o.notes {
        let vaut = !o.retires.contains(&n.visee())
            && est_un_rangement(o.auteurs.get(&n.auteur), &n.texte)
            && (n.geste as usize) < o.gestes.len();
        if vaut {
            let nommes = rangements.entry(n.geste as usize).or_default();
            nommes.extend(n.sujets.iter().map(String::as_str));
        }
    }
    let concernes: HashSet<&str> = candidats.iter().map(String::as_str).collect();
    rangements.retain(|_, nommes| nommes.iter().any(|n| concernes.contains(n)));
    let Some(premier) = rangements.keys().copied().min() else {
        return HashSet::new();
    };
    let mut lus = Vec::with_capacity(o.gestes.len() - premier);
    for rang in premier..o.gestes.len() {
        let Some(g) = relire(rang) else {
            return HashSet::new();
        };
        lus.push(g);
    }
    let defait = |rang: usize| est_defait(&lus[rang - premier..]);
    rangements.retain(|rang, _| !defait(*rang));
    let mut suivies: Vec<Suivie> = (candidats.iter())
        .filter_map(|id| suivre(&o.projet, id, &rangements))
        .collect();
    let mut dehors = HashSet::new();
    for (k, geste) in lus.iter().enumerate().rev() {
        let humain = !o.auteurs.get(&geste.auteur).is_some_and(|a| a.agent);
        let a_la_main = humain && que_des_places(&geste.transaction);
        for s in &mut suivies {
            let touche = s.noeud.remonter(&geste.transaction);
            let emporte = (s.membrane.as_mut()).is_some_and(|m| m.remonter(&geste.transaction));
            if touche && !emporte && a_la_main && premier + k > s.range {
                dehors.insert(s.noeud.id().to_string());
            }
        }
    }
    dehors
}

fn suivre(projet: &Project, id: &str, rangements: &HashMap<usize, Vec<&str>>) -> Option<Suivie> {
    let range = (rangements.iter())
        .filter(|(_, nommes)| nommes.contains(&id))
        .map(|(rang, _)| *rang)
        .max()?;
    let porteuse = projet.boards.iter().find_map(|b| {
        let note = b.annotations.iter().find(|a| a.id() == id);
        let photo = b.images.iter().find(|i| i.id == id);
        note.map(|a| a.membrane_id().map(str::to_string))
            .or_else(|| photo.map(|i| i.membrane_id.clone()))
    });
    Some(Suivie {
        noeud: Suivi::de(projet, id),
        membrane: porteuse.flatten().map(|m| Suivi::de(projet, &m)),
        range,
    })
}

/// **Un glisser, et rien d'autre** : des translations, et les membranes que les nœuds déplacés quittent ou rejoignent. Une
/// poussée voyage avec le texte qu'on écrit, ou le nœud qu'on pose.
pub(super) fn que_des_places(t: &Transaction) -> bool {
    !t.edits.is_empty() && t.edits.iter().all(une_place)
}

pub(super) fn une_place(e: &Edit) -> bool {
    match e {
        Edit::Translation { .. } => true,
        Edit::Annotation { slot, .. } => match (slot.before.as_deref(), slot.after.as_deref()) {
            (Some(a), Some(b)) => rattachee(a, b),
            _ => false,
        },
        Edit::Image { slot, .. } => match (slot.before.as_deref(), slot.after.as_deref()) {
            (Some(a), Some(b)) => {
                let mut a = a.clone();
                a.membrane_id.clone_from(&b.membrane_id);
                (a.x, a.y) = (b.x, b.y);
                a == *b
            }
            _ => false,
        },
        _ => false,
    }
}

/// Le même nœud, dans une autre membrane, ou une membrane d'une autre taille : celle qui grandit pour ce qu'on y dépose.
fn rattachee(avant: &Annotation, apres: &Annotation) -> bool {
    let mut a = avant.clone();
    a.set_membrane_id(apres.membrane_id().map(str::to_string));
    if let (
        Annotation::Membrane {
            x,
            y,
            width,
            height,
            ..
        },
        Annotation::Membrane { .. },
    ) = (&mut a, apres)
    {
        let b = apres.bounds();
        (*x, *y, *width, *height) = (b.left, b.top, b.width, b.height);
    }
    a == *apres
}

/// Le premier de ces gestes a-t-il été défait ? Défait puis refait, il vaut encore.
fn est_defait(gestes: &[Geste]) -> bool {
    let Some((lui, suite)) = gestes.split_first() else {
        return false;
    };
    let inverse = lui.transaction.clone().inverse();
    let compte = |t: &Transaction| suite.iter().filter(|g| g.transaction == *t).count();
    compte(&inverse) > compte(&lui.transaction)
}
