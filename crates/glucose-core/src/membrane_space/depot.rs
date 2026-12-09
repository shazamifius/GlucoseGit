//! **La vue se conserve au dépôt** (fiche 278, « entrer / sortir d'une minimisée ») : un nœud qui
//! change d'échelle en changeant de membrane ne doit pas sauter. Sa **taille vraie ne change pas**
//! (elle se verra réduite, ou rendue, par l'échelle de sa nouvelle membrane) ; sa **place vraie**
//! se choisit pour que son centre, tel qu'on le voit, reste où la main l'a lâché.
//!
//! Sans cela, un nœud lâché sur une minimisée gardait sa place du monde, que l'échelle du contenu
//! (autour du coin de la membrane) envoyait ailleurs : il sautait au lâcher.

use super::{parent_map, MembershipChange, ResolvedItem, SpaceItem};
use std::collections::HashMap;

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
    let mut propres: HashMap<&str, (f64, f64)> = HashMap::new();
    for c in changements {
        let (Some(it), Some(r)) = (par_id.get(c.id.as_str()), vus.get(&c.id)) else {
            continue;
        };
        let vu = (r.x + r.width / 2.0, r.y + r.height / 2.0);
        let vrai = (it.x + it.width / 2.0, it.y + it.height / 2.0);
        let neuf = match c.membrane_id.as_deref() {
            None => vu,
            Some(p) => {
                let (Some(m), Some(rm)) = (par_id.get(p), vus.get(p)) else {
                    continue;
                };
                let k = rm.scale * rm.content_scale.unwrap_or(1.0);
                if k <= 0.0 {
                    continue;
                }
                (m.x + (vu.0 - rm.x) / k, m.y + (vu.1 - rm.y) / k)
            }
        };
        let d = (neuf.0 - vrai.0, neuf.1 - vrai.1);
        if d.0.abs() > 1e-9 || d.1.abs() > 1e-9 {
            propres.insert(c.id.as_str(), d);
        }
    }
    if propres.is_empty() {
        return Vec::new();
    }
    let parents = parent_map(items);
    let mut out = Vec::new();
    for it in items {
        if let Some((dx, dy)) = propres.get(it.id.as_str()) {
            out.push((it.id.clone(), *dx, *dy));
            continue;
        }
        // Un descendant suit son plus proche ancêtre qui bouge.
        let (mut vus_id, mut ici) = (std::collections::HashSet::new(), parents.get(&it.id));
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
