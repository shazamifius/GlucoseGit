//! **Les mêmes gestes retiennent toujours la même chose** (fiche 740) : rien n'y dépend de l'ordre où une table de noms se lit.

use super::hasard::{deranger, ecrire_au_hasard, serre, Tirage};
use super::*;

/// Ce que raccourcir à la poignée ferait de chaque nœud.
fn origines(s: &Store) -> Vec<Vec<(String, Rect)>> {
    let b = &s.project.active_board_id;
    let triees = |id: &str| {
        let mut o = s.origines_de_la_poussee(b, id);
        o.sort_by(|a, b| a.0.cmp(&b.0));
        o
    };
    boites(s).iter().map(|(id, _)| triees(id)).collect()
}

/// Un geste au hasard : écrire, déranger, monter le texte, le retirer vers la fin, ou annuler.
fn un_geste(s: &mut Store, mut d: Tirage, (quoi, qui, n): (u32, &str, u32)) {
    match quoi {
        0 | 1 => ecrire_au_hasard(s, &mut d, qui),
        2 => deranger(s, &mut d, n),
        3 => glisser(s, &[qui], (0.0, -40.0)),
        _ if n > 7 => retirer(s, qui),
        _ => {
            s.undo();
        }
    }
    s.suivre_les_poussees();
}

/// La même partie, jouée sur deux copies du même tableau.
fn deux_copies(graine: u64) {
    let mut d = Tirage::new(graine);
    let mut a = serre(&mut d, 2);
    (0..3).for_each(|n| deranger(&mut a, &mut d, n));
    a.suivre_les_poussees();
    let mut b = a.clone();
    for n in 3..12 {
        let quoi = d.n(5) as u32;
        let qui = format!("t{}", d.n(2));
        if !boites(&a).iter().any(|(id, _)| *id == qui) {
            continue;
        }
        for s in [&mut a, &mut b] {
            un_geste(s, d.clone(), (quoi, &qui, n));
        }
        d.n(7);
        assert_eq!(boites(&a), boites(&b), "graine {graine}, geste {n}");
        assert_eq!(origines(&a), origines(&b), "graine {graine}, geste {n}");
    }
}

/// Les parties où deux copies se contredisaient, une fois sur deux : huit fois chacune.
#[test]
fn poussees_740_deux_copies_retiennent_la_meme_chose() {
    for graine in [363, 955, 1249, 1279, 1909, 2333, 2491, 2518, 2957, 2973] {
        (0..8).for_each(|_| deux_copies(graine));
    }
}

/// Les mêmes, sur trois mille tableaux.
#[test]
#[ignore = "trois mille parties, à la demande"]
fn poussees_740_sur_trois_mille_tableaux() {
    (0..4).for_each(|_| (1..=3000).for_each(deux_copies));
}
