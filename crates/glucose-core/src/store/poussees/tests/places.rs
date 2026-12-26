//! Les règles du retour au hasard, sur des boîtes nues : des départs que l'écriture seule ne produit pas.

use super::super::regles::{rendre, Place};
use super::super::vue::Noeud;
use super::hasard::Tirage;
use super::r;
use crate::geometry::Rect;

/// Douze nœuds qui ne se touchent pas, chacun plus bas que son origine ; les origines ne se touchent pas non plus.
fn etage(d: &mut Tirage) -> Vec<(Rect, Option<Rect>, Option<u64>)> {
    let mut mis: Vec<(Rect, Option<Rect>, Option<u64>)> = Vec::new();
    for _ in 0..80 {
        let ici = r(d.n(500), d.n(1200), 60.0 + d.n(200), 30.0 + d.n(100));
        let pousse = d.n(3) > 0.0;
        let la = Rect {
            top: ici.top - 1.0 - d.n(500),
            ..ici
        };
        let origine = pousse.then_some(la);
        let seul = mis
            .iter()
            .all(|m| !m.0.overlaps(ici) && !(m.1.zip(origine)).is_some_and(|(a, b)| a.overlaps(b)));
        if mis.len() < 12 && seul {
            let moment = (pousse || d.n(3) > 0.0).then(|| 1.0 + d.n(5));
            mis.push((ici, origine, moment.map(|m| m as u64)));
        }
    }
    mis
}

/// **Ceux qui reviennent ne se recouvrent jamais entre eux**, ni ce qui est arrivé depuis, et aucun ne finit plus bas.
#[test]
fn poussees_28_ceux_qui_reviennent_ne_se_recouvrent_pas() {
    let (mut revenus, mut tenus) = (0, 0);
    for graine in 1..=4000 {
        let mis = etage(&mut Tirage::new(graine));
        let noms: Vec<String> = (0..mis.len()).map(|i| format!("n{i}")).collect();
        let places: Vec<Place<'_>> = (mis.iter().zip(&noms))
            .map(|(&(boite, origine, depuis), id)| Place {
                noeud: Noeud {
                    id,
                    boite,
                    membrane: None,
                    titre: None,
                    marge: None,
                    mur: false,
                },
                origine: origine.zip(depuis),
                depuis,
                pose: origine.is_none() && depuis.is_some(),
            })
            .collect();
        let rendus = rendre(&places);
        let fin: Vec<Rect> = (0..places.len())
            .map(|i| (rendus.iter().find(|x| x.rang == i)).map_or(mis[i].0, |x| x.vers))
            .collect();
        revenus += rendus.len();
        tenus += usize::from(rendus.is_empty() && mis.iter().any(|m| m.1.is_some()));
        for a in &rendus {
            assert!(
                fin[a.rang].top <= mis[a.rang].0.top,
                "graine {graine} : {} finit plus bas",
                noms[a.rang]
            );
            for j in (0..places.len()).filter(|&j| j != a.rang) {
                let bouge = rendus.iter().any(|x| x.rang == j);
                let depuis = mis[j].2 > mis[a.rang].2;
                assert!(
                    !(bouge || depuis) || !fin[a.rang].overlaps(fin[j]),
                    "graine {graine} : {} {:?} recouvre {} {:?}",
                    noms[a.rang],
                    fin[a.rang],
                    noms[j],
                    fin[j]
                );
            }
        }
    }
    println!("{revenus} retours, {tenus} étages où rien ne bouge");
    assert!(revenus > 10_000, "{revenus} retours seulement");
}
