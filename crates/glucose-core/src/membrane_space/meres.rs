//! **Qui contient qui, en une seule lecture** : chaque nœud se lit après sa membrane, donc ce qu'on sait d'elle
//! suffit pour lui. Remonter tous ses étages depuis chaque nœud coûtait le carré de la profondeur (🐞 439).

use super::{SpaceItem, SpaceItemKind};
use std::collections::{HashMap, HashSet};

/// **Un ordre où chacun vient après sa mère**, chacun une fois : `meres[i]` est le rang de la mère de `i`. Dans une
/// boucle, que rien ne devrait écrire (MEMB-1), un seul vient avant la sienne, et la boucle s'arrête là.
pub(crate) fn meres_d_abord(meres: &[Option<usize>]) -> Vec<usize> {
    let mut ordre = Vec::with_capacity(meres.len());
    let mut vus = vec![false; meres.len()];
    for depart in 0..meres.len() {
        let debut = ordre.len();
        let mut ici = Some(depart);
        while let Some(i) = ici.filter(|&i| !std::mem::replace(&mut vus[i], true)) {
            ordre.push(i);
            ici = meres[i];
        }
        ordre[debut..].reverse();
    }
    ordre
}

/// Table `élément -> membrane propriétaire` validée et sans cycle : qui est dans une boucle, ou sous elle, n'y est pas.
pub fn parent_map(items: &[SpaceItem]) -> HashMap<String, String> {
    let membranes: HashSet<&str> = items
        .iter()
        .filter(|i| i.kind == SpaceItemKind::Membrane)
        .map(|i| i.id.as_str())
        .collect();
    let dites: HashMap<&str, &str> = items
        .iter()
        .filter_map(|i| Some((i.id.as_str(), i.membrane_id.as_deref()?)))
        .filter(|(id, mere)| mere != id && membranes.contains(mere))
        .collect();
    let liens: Vec<(&str, &str)> = dites.into_iter().collect();
    let rang: HashMap<&str, usize> = liens.iter().enumerate().map(|(i, l)| (l.0, i)).collect();
    let meres: Vec<Option<usize>> = liens.iter().map(|l| rang.get(l.1).copied()).collect();
    // Une boucle ne remonte à aucun bord : le premier lu y attend sa mère, et tous les autres l'attendent, lui.
    let mut au_bord = vec![false; liens.len()];
    for i in meres_d_abord(&meres) {
        au_bord[i] = meres[i].is_none_or(|m| au_bord[m]);
    }
    let gardes = liens.iter().zip(&au_bord).filter(|(_, garde)| **garde);
    gardes
        .map(|((id, mere), _)| (id.to_string(), mere.to_string()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Des liens au hasard, toujours les mêmes : des boucles, des orphelins, des chaînes.
    fn au_hasard(graine: &mut u64, n: usize) -> Vec<Option<usize>> {
        let mut tirer = |borne: usize| {
            *graine = graine
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (*graine >> 33) as usize % borne
        };
        (0..n)
            .map(|_| Some(tirer(n + 2)).filter(|&m| m < n))
            .collect()
    }

    fn membrane(id: String, dans: Option<String>) -> SpaceItem {
        SpaceItem {
            id,
            kind: SpaceItemKind::Membrane,
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 10.0,
            mode: None,
            membrane_id: dans,
        }
    }

    /// Ce que [`parent_map`] rendait avant le 🐞 439 : chaque nœud remonte ses étages, et sort s'il en revoit un. Une
    /// membrane qui se dit dans elle-même est au bord.
    fn en_remontant(meres: &[Option<usize>]) -> HashMap<String, String> {
        let mere = |i: usize| meres[i].filter(|&m| m != i);
        let mut table = HashMap::new();
        for i in 0..meres.len() {
            let (mut vus, mut ici) = (HashSet::from([i]), mere(i));
            while let Some(m) = ici.filter(|m| vus.insert(*m)) {
                ici = mere(m);
            }
            if let (Some(m), None) = (mere(i), ici) {
                table.insert(format!("m{i}"), format!("m{m}"));
            }
        }
        table
    }

    #[test]
    fn test_439_chacun_vient_une_fois_apres_sa_mere() {
        let mut graine = 439;
        for tour in 0..2_000 {
            let meres = au_hasard(&mut graine, 1 + tour % 12);
            let ordre = meres_d_abord(&meres);
            let mut tries = ordre.clone();
            tries.sort_unstable();
            assert!(
                tries.into_iter().eq(0..meres.len()),
                "{meres:?} : {ordre:?}"
            );
            let place = |n: usize| ordre.iter().position(|&i| i == n).expect("il y est");
            let gardes = en_remontant(&meres);
            for (i, m) in meres.iter().enumerate() {
                let (Some(m), true) = (m, gardes.contains_key(&format!("m{i}"))) else {
                    continue;
                };
                assert!(place(*m) < place(i), "{meres:?} : {ordre:?}");
            }
        }
    }

    #[test]
    fn test_439_la_table_des_meres_est_celle_d_avant() {
        let mut graine = 1;
        for tour in 0..2_000 {
            let meres = au_hasard(&mut graine, 1 + tour % 12);
            let items: Vec<SpaceItem> = (meres.iter().enumerate())
                .map(|(i, m)| membrane(format!("m{i}"), m.map(|m| format!("m{m}"))))
                .collect();
            assert_eq!(parent_map(&items), en_remontant(&meres), "{meres:?}");
        }
    }
}
