//! La descente des membranes : où chaque nœud se voit, et à quelle échelle, de la membrane à ce qu'elle contient.

use super::{
    children_by_membrane, content_extent, content_scale, parent_map, ResolveOptions, ResolvedItem,
    SpaceItem, SpaceItemKind, MARGE_DE_MEMBRANE,
};
use crate::types::MembraneMode;
use std::collections::HashMap;

pub fn resolve_items(items: &[SpaceItem], opts: ResolveOptions) -> HashMap<String, ResolvedItem> {
    resolve_items_figes(items, opts, None)
}

/// Comme [`resolve_items`], mais les échelles propres que `k_fige` nomme (par membrane) ne se
/// recalculent pas : le contenu d'une minimisée reste ce qu'il était pendant qu'on glisse un nœud
/// (fiche 278 : un nœud tenu est en transit, il n'appartient à aucune étendue).
pub fn resolve_items_figes(
    items: &[SpaceItem],
    opts: ResolveOptions,
    k_fige: Option<&HashMap<String, f64>>,
) -> HashMap<String, ResolvedItem> {
    let members = parent_map(items);
    let children = children_by_membrane(items, &members);
    let marche = Marche {
        members: &members,
        children: &children,
        focus_id: opts.focused_membrane_id,
        k_fige,
    };
    let mut out = HashMap::new();
    for it in items {
        if !members.contains_key(&it.id) {
            marche.descendre(it, &mut out);
        }
    }
    // Orphelins éventuels
    for it in items {
        if !out.contains_key(&it.id) {
            marche.descendre(it, &mut out);
        }
    }
    out
}

/// Ce que la descente des membranes lit : qui contient qui, le focus, les échelles figées.
struct Marche<'a> {
    members: &'a HashMap<String, String>,
    children: &'a HashMap<String, Vec<&'a SpaceItem>>,
    focus_id: Option<&'a str>,
    k_fige: Option<&'a HashMap<String, f64>>,
}

/// Un nœud à résoudre : où il se pose, son échelle, et s'il est dans la membrane où l'on travaille.
type AResoudre<'a> = (&'a SpaceItem, (f64, f64), f64, bool);

impl<'a> Marche<'a> {
    /// Résout `racine` et tout ce qu'elle contient. **Une liste, pas une fonction qui s'appelle** : la pile d'un fil
    /// déborde à quelques milliers de membranes l'une dans l'autre, et rien ne rattrape ce débordement (fiche 624).
    fn descendre(&self, racine: &'a SpaceItem, out: &mut HashMap<String, ResolvedItem>) {
        let mut reste = vec![(racine, (racine.x, racine.y), 1.0, false)];
        while let Some(suivant) = reste.pop() {
            self.pas(suivant, &mut reste, out);
        }
    }

    /// Résout `item`, posé en `(ox, oy)` à l'échelle `s`, et met ce qu'il contient dans `reste`.
    fn pas(
        &self,
        (item, (ox, oy), s, in_focus): AResoudre<'a>,
        reste: &mut Vec<AResoudre<'a>>,
        out: &mut HashMap<String, ResolvedItem>,
    ) {
        let mut resolved = ResolvedItem {
            id: item.id.clone(),
            x: ox,
            y: oy,
            width: item.width * s,
            height: item.height * s,
            scale: s,
            membrane_id: self.members.get(&item.id).cloned(),
            content_scale: None,
        };
        if item.kind != SpaceItemKind::Membrane {
            out.insert(item.id.clone(), resolved);
            return;
        }
        let kids = self
            .children
            .get(&item.id)
            .map_or(&[][..], |v| v.as_slice());
        let focus_here = in_focus || self.focus_id == Some(&item.id);
        let k = if focus_here {
            1.0
        } else if let Some(k) = self.k_fige.and_then(|f| f.get(&item.id)) {
            *k
        } else {
            let (ext_w, ext_h) = content_extent(item.rect(), kids);
            let mode = item.mode.unwrap_or(MembraneMode::Classic);
            content_scale(mode, item.rect(), ext_w, ext_h)
        };
        resolved.content_scale = Some(k);
        out.insert(item.id.clone(), resolved);
        let child_scale = s * k;
        // Autour du point fixe (le coin intérieur) : vrai en `item.x + marge`, vu en `ox + marge·s`.
        let m = MARGE_DE_MEMBRANE;
        for kid in kids {
            let place = (
                ox + m * s + (kid.x - item.x - m) * child_scale,
                oy + m * s + (kid.y - item.y - m) * child_scale,
            );
            reste.push((kid, place, child_scale, focus_here));
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::membrane_space::{resolve_items, ResolveOptions, SpaceItem, SpaceItemKind};

    /// Deux mille membranes l'une dans l'autre, sur la pile d'un petit fil : chacune a sa place (fiche 624).
    #[test]
    fn test_des_membranes_sans_fin_se_resolvent() {
        const N: usize = 2_000;
        let items: Vec<SpaceItem> = (0..N)
            .map(|i| SpaceItem {
                id: format!("m{i}"),
                kind: SpaceItemKind::Membrane,
                x: i as f64,
                y: i as f64,
                width: (2 * (N - i)) as f64,
                height: (2 * (N - i)) as f64,
                mode: None,
                membrane_id: i.checked_sub(1).map(|p| format!("m{p}")),
            })
            .collect();
        let petit = std::thread::Builder::new()
            .name("une_petite_pile".into())
            .stack_size(256 << 10);
        let vus = petit
            .spawn(move || resolve_items(&items, ResolveOptions::default()))
            .expect("un fil")
            .join()
            .expect("aucune panique");
        assert_eq!(vus.len(), N);
        let fond = &vus[&format!("m{}", N - 1)];
        assert_eq!((fond.x, fond.scale), ((N - 1) as f64, 1.0));
    }
}
