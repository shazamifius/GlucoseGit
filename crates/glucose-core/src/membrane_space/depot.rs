//! **La vue se conserve au dépôt** (fiche 278, « entrer / sortir d'une minimisée ») : un nœud qui
//! change d'échelle en changeant de membrane ne doit pas sauter. Sa **taille vraie ne change pas**
//! (elle se verra réduite, ou rendue, par l'échelle de sa nouvelle membrane) ; sa **place vraie**
//! se choisit pour que son centre, tel qu'on le voit, reste où la main l'a lâché.
//!
//! Sans cela, un nœud lâché sur une minimisée gardait sa place du monde, que l'échelle du contenu
//! (autour du coin de la membrane) envoyait ailleurs : il sautait au lâcher.

use super::{parent_map, ResolvedItem, SpaceItem, SpaceItemKind};
use std::collections::{HashMap, HashSet};

/// Le nœud `id` appartient désormais à cette membrane, ou à aucune.
#[derive(Debug, Clone, PartialEq)]
pub struct MembershipChange {
    pub id: String,
    pub membrane_id: Option<String>,
}

/// **Une membrane n'entre jamais dans une plus petite qu'elle** (🐞 342), telles qu'on les voit : la grande
/// tracée autour d'une petite, son milieu dans la petite, y entrait. `nee` est l'aire de ce qui se pose,
/// si c'est une membrane.
pub(crate) fn trop_petite(accueil: f64, nee: Option<f64>) -> bool {
    nee.is_some_and(|n| accueil < n)
}

/// **La place vraie, dans la membrane `m` (résolue en `rm`), du point qui s'y voit en `vu`** : sa
/// réduction défaite autour du point fixe (`Marche::pas`) ; `None` à une échelle nulle.
pub(crate) fn vrai_dans(m: &SpaceItem, rm: &ResolvedItem, vu: (f64, f64)) -> Option<(f64, f64)> {
    let k = rm.scale * rm.content_scale.unwrap_or(1.0);
    let (pm, s) = (super::MARGE_DE_MEMBRANE, rm.scale);
    (k > 0.0).then_some((
        m.x + pm + (vu.0 - rm.x - pm * s) / k,
        m.y + pm + (vu.1 - rm.y - pm * s) / k,
    ))
}

/// Ce que chaque nœud doit se voir ajouter à sa place vraie, `(id, dx, dy)`, pour que ceux qui
/// changent de membrane gardent leur centre vu — **et leurs descendants avec eux**, d'une même
/// translation (leurs places vraies sont toutes dans le même espace). Rien pour un nœud qui ne
/// change pas d'échelle.
pub fn translations_au_depot(
    items: &[SpaceItem],
    vus: &HashMap<String, ResolvedItem>,
    changements: &[MembershipChange],
) -> Vec<(String, f64, f64)> {
    let par_id: HashMap<&str, &SpaceItem> = items.iter().map(|i| (i.id.as_str(), i)).collect();
    let parents = parent_map(items);
    // **Un groupe qui change d'espace ensemble le fait d'un bloc** : ses nœuds viennent du même
    // espace et vont au même, ils gardent donc leurs écarts vrais, et c'est le centre de leur
    // emprise vue qui reste sous la main (un seul nœud : son propre centre).
    type Emprise = ((f64, f64, f64, f64), (f64, f64, f64, f64));
    let mut classes: HashMap<(Option<String>, Option<String>), Emprise> = HashMap::new();
    let cle = |c: &MembershipChange| (parents.get(&c.id).cloned(), c.membrane_id.clone());
    for c in changements {
        let (Some(it), Some(r)) = (par_id.get(c.id.as_str()), vus.get(&c.id)) else {
            continue;
        };
        let (vu, vrai) = (
            (r.x, r.y, r.x + r.width, r.y + r.height),
            (it.x, it.y, it.x + it.width, it.y + it.height),
        );
        let e = classes.entry(cle(c)).or_insert((vu, vrai));
        for (a, b) in [(&mut e.0, vu), (&mut e.1, vrai)] {
            *a = (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3));
        }
    }
    let centre = |b: (f64, f64, f64, f64)| ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0);
    let mut par_classe: HashMap<(Option<String>, Option<String>), (f64, f64)> = HashMap::new();
    for ((ancienne, nouvelle), &(vu, vrai)) in &classes {
        let vu = centre(vu);
        let neuf = match nouvelle.as_deref() {
            None => vu,
            Some(p) => {
                let (Some(m), Some(rm)) = (par_id.get(p), vus.get(p)) else {
                    continue;
                };
                let Some(neuf) = vrai_dans(m, rm, vu) else {
                    continue;
                };
                neuf
            }
        };
        let vrai = centre(vrai);
        let d = (neuf.0 - vrai.0, neuf.1 - vrai.1);
        if d.0.abs() > 1e-9 || d.1.abs() > 1e-9 {
            par_classe.insert((ancienne.clone(), nouvelle.clone()), d);
        }
    }
    let mut propres: HashMap<&str, (f64, f64)> = HashMap::new();
    for c in changements {
        if let Some(d) = par_classe.get(&cle(c)) {
            propres.insert(c.id.as_str(), *d);
        }
    }
    if propres.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for it in items {
        if let Some((dx, dy)) = propres.get(it.id.as_str()) {
            out.push((it.id.clone(), *dx, *dy));
            continue;
        }
        // Un descendant suit son plus proche ancêtre qui bouge.
        let (mut vus_id, mut ici) = (HashSet::new(), parents.get(&it.id));
        while let Some(a) = ici.filter(|a| vus_id.insert(a.as_str())) {
            if let Some((dx, dy)) = propres.get(a.as_str()) {
                out.push((it.id.clone(), *dx, *dy));
                break;
            }
            ici = parents.get(a);
        }
    }
    out
}

/// **La plus petite membrane dont la boîte, telle qu'on la voit, contient ce point**, parmi celles que `permise` accepte.
pub fn membrane_sous(
    items: &[SpaceItem],
    vus: &HashMap<String, ResolvedItem>,
    point: (f64, f64),
    permise: impl Fn(&str) -> bool,
) -> Option<String> {
    items
        .iter()
        .filter(|m| m.kind == SpaceItemKind::Membrane && permise(&m.id))
        .filter_map(|m| Some((m, vus.get(&m.id)?)))
        .filter(|(_, r)| {
            (r.x..=r.x + r.width).contains(&point.0) && (r.y..=r.y + r.height).contains(&point.1)
        })
        .min_by(|(_, a), (_, b)| (a.width * a.height).total_cmp(&(b.width * b.height)))
        .map(|(m, _)| m.id.clone())
}

/// **La sélection en transit est un seul objet, et le curseur décide** (fiche 278, règle
/// du 09/12) : la membrane qui la reçoit est la plus petite dont la boîte, telle qu'on la voit,
/// contient `point` — sans jamais être l'un des nœuds tenus ni descendre d'eux. Chaque nœud tenu
/// qui n'y est pas encore y entre (ou devient libre, si aucune ne reçoit) ; **celui qu'une membrane
/// tenue contient reste dans la sienne** (🐞 224) : elle l'emporte, il n'a rien à décider. Un
/// rectangle prend une membrane avec tout son contenu, et la glisser la vidait. Une membrane tenue
/// n'entre pas dans une plus petite qu'elle (🐞 342).
pub fn changements_sous_le_point(
    items: &[SpaceItem],
    vus: &HashMap<String, ResolvedItem>,
    tenus: &[String],
    point: (f64, f64),
) -> Vec<MembershipChange> {
    let parents = parent_map(items);
    let en_main: HashSet<&str> = tenus.iter().map(String::as_str).collect();
    // `parent_map` ne garde aucune boucle : la remontée finit.
    let emporte = |id: &str| {
        std::iter::successors(parents.get(id), |p| parents.get(*p))
            .any(|p| en_main.contains(p.as_str()))
    };
    let aire = |id: &str| vus.get(id).map_or(0.0, |r| (r.width * r.height).abs());
    let plus_grande = (items.iter())
        .filter(|i| i.kind == SpaceItemKind::Membrane && en_main.contains(i.id.as_str()))
        .map(|i| aire(&i.id))
        .reduce(f64::max);
    let cible = membrane_sous(items, vus, point, |id| {
        !en_main.contains(id) && !emporte(id) && !trop_petite(aire(id), plus_grande)
    });
    tenus
        .iter()
        .filter(|t| items.iter().any(|i| &i.id == *t))
        .filter(|t| parents.get(*t) != cible.as_ref())
        .filter(|t| !emporte(t))
        .map(|t| MembershipChange {
            id: t.clone(),
            membrane_id: cible.clone(),
        })
        .collect()
}
