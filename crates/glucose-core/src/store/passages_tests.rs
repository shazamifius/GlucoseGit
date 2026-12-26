//! Ce qu'un geste dit des membranes qu'il retire ou rend, lu dans le geste seul.

use super::*;
use crate::store::journal::Transaction;
use crate::types::Project;

const T: &str = "main";

fn note(id: &str, x: f64, dans: Option<&str>) -> Annotation {
    let mut a = Annotation::sticky(id, x, 0.0, id);
    a.set_membrane_id(dans.map(str::to_string));
    a
}

fn slot<V>(index: usize, before: Option<V>, after: Option<V>) -> Slot<V> {
    Slot {
        index,
        before: before.map(Box::new),
        after: after.map(Box::new),
    }
}

fn lire(slots: Vec<Slot<Annotation>>) -> Vec<Passage> {
    let edition = |slot| Edit::Annotation {
        board: T.into(),
        slot,
    };
    let tx = Transaction {
        edits: slots.into_iter().map(edition).collect(),
    };
    passages(&tx.a_partager(&Project::new("p")))
}

/// Un geste d'une IA peut retirer la membrane et glisser un de ses nœuds de plus : le pas est celui des autres. Un nœud qui
/// disparaît dans ce geste n'en a fait aucun. À égalité le premier nom l'emporte : ceux qui ne comptent pas ont les premiers.
#[test]
fn passage_378_le_pas_est_celui_du_plus_grand_nombre() {
    let bouge = |id: &str, de: f64, vers: f64| {
        slot(0, Some(note(id, de, Some("m"))), Some(note(id, vers, None)))
    };
    let m = || Annotation::membrane("m", 0.0, 0.0, 100.0, 100.0);
    let geste = vec![
        bouge("a-glisse", 1_000.0, 90.0),
        slot(0, Some(note("b-parti", 5_000.0, Some("m"))), None),
        slot(0, Some(note("c-parti", 6_000.0, Some("m"))), None),
        bouge("d", 1_000.0, 600.0),
        bouge("e", 2_000.0, 1_600.0),
        slot(0, Some(m()), None),
    ];
    let lu = lire(geste);
    assert_eq!(lu.len(), 1);
    assert_eq!(lu[0].pas, vec![("m".to_string(), (-400.0, 0.0))]);
    assert_eq!(lu[0].pas_de(&["dehors".into()]), None, "pas la mienne");
    // Vide, ou sans membrane qui passe : rien à suivre.
    assert!(lire(vec![slot(0, Some(m()), None)]).is_empty());
    assert!(lire(vec![bouge("a", 0.0, 9.0)]).is_empty());
}
