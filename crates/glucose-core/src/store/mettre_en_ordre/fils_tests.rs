//! L'ordre d'une discussion : le jour de naissance, puis la place à l'écran ; jamais l'ordre du dessin (fiche 596).

use super::super::calculer;
use super::super::tests::{avec, boite, discussion, savoir};
use super::*;
use crate::store::order::StackMove;
use crate::store::Store;

/// Range la discussion avec ces jours de naissance, et rend ses nœuds de haut en bas.
fn de_haut_en_bas(s: &mut Store, jours: &[(&str, i64)]) -> Vec<String> {
    let su = Savoir {
        naissances: jours.iter().map(|(i, j)| (i.to_string(), *j)).collect(),
        ..savoir(s)
    };
    let tableau = s.project.boards[0].clone();
    let ordre = calculer(&tableau, &su, &[]).expect("un rangement");
    assert!(s.appliquer_l_ordre(&tableau.id, &ordre));
    let mut noms: Vec<String> = ["q1", "r1", "q2", "r2"].map(str::to_string).to_vec();
    noms.sort_by(|a, b| boite(s, a).top.total_cmp(&boite(s, b).top));
    noms
}

/// **Le jour de naissance décide**, et mettre la question devant n'y change rien. La discussion se lit, à l'écran, q1 q2 r1 r2.
#[test]
fn naissance_596_le_jour_decide_jamais_le_dessin() {
    let jours = [("q1", 10), ("r1", 20), ("q2", 30), ("r2", 40)];
    for devant in [None, Some("q1"), Some("r1")] {
        let (mut s, b) = avec(discussion(None));
        if let Some(id) = devant {
            s.select_annotation(id.into(), false);
            s.move_selection_in_stack(&b, StackMove::Front);
        }
        assert_eq!(
            de_haut_en_bas(&mut s, &jours),
            ["q1", "r1", "q2", "r2"],
            "{devant:?}"
        );
    }
    let (mut s, _) = avec(discussion(None));
    let retournes = jours.map(|(i, j)| (i, -j));
    assert_eq!(de_haut_en_bas(&mut s, &retournes), ["r2", "q2", "r1", "q1"]);
}

/// **Nés ensemble** (collés d'un coup), ou sans jour connu : de haut en bas à l'écran.
#[test]
fn naissance_596_nes_ensemble_ou_sans_jour_l_ecran_decide() {
    let a_l_ecran = ["q1", "q2", "r1", "r2"];
    let (mut s, _) = avec(discussion(None));
    assert_eq!(
        de_haut_en_bas(&mut s, &["r2", "q2", "r1", "q1"].map(|i| (i, 7))),
        a_l_ecran
    );
    let (mut s, _) = avec(discussion(None));
    assert_eq!(de_haut_en_bas(&mut s, &[]), a_l_ecran);
}

/// **Un vieux nœud sans jour parmi d'autres** se glisse avant le premier plus bas que lui ; les autres gardent leur ordre.
#[test]
fn naissance_596_un_vieux_noeud_se_glisse_a_sa_hauteur() {
    let (mut s, _) = avec(discussion(None));
    let jours = [("q1", 10), ("r1", 20), ("r2", 40)];
    assert_eq!(de_haut_en_bas(&mut s, &jours), ["q1", "q2", "r1", "r2"]);
    let (mut s, _) = avec(discussion(None));
    assert_eq!(
        de_haut_en_bas(&mut s, &jours[..1]),
        ["q1", "q2", "r1", "r2"]
    );
}
