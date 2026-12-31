//! ALLUME-1 : ce qu'un mot allume reste entier, le reste pâlit, et le document n'en sait rien.

use super::*;
use crate::lentille::PALI;
use crate::timeline::{TemporalFilter, ESTOMPE};
use crate::types::Annotation;

fn store() -> Store {
    let mut store = Store::new("mots");
    let board = store.project.active_board_id.clone();
    for (n, id) in ["a", "b", "c"].into_iter().enumerate() {
        let x = 1000.0 * n as f64;
        store.add_annotation(&board, Annotation::text(id, x, 0.0, "ranger"));
    }
    store
}

fn les(ids: &[&str]) -> Option<HashSet<Id>> {
    Some(ids.iter().map(|i| i.to_string()).collect())
}

fn presence(store: &Store, id: &str) -> f32 {
    let board = store.active_board().expect("un tableau");
    let a = board.annotations.iter().find(|a| a.id() == id);
    store.presence(a.expect("un nœud").regard())
}

/// **Les siens entiers, les autres pâles, jamais cachés** ; éteint, tout revient. Et le journal, la
/// version, l'export n'en savent rien.
#[test]
fn allume_714_les_siens_restent_les_autres_palissent() {
    let mut store = store();
    let (version, pas) = (store.version, store.undo_depth());
    store.allumer(les(&["a", "c"]));
    let vus = ["a", "b", "c"].map(|id| presence(&store, id));
    assert_eq!(vus, [1.0, PALI, 1.0]);
    assert!(store.est_allume("a") && !store.est_allume("b"));
    assert_eq!((store.version, store.undo_depth()), (version, pas));
    assert_eq!(store.copie_a_exporter(false).allumes(), None, "un export");
    store.allumer(None);
    let vus = ["a", "b", "c"].map(|id| presence(&store, id));
    assert_eq!(vus, [1.0; 3]);
}

/// **Un autre mot, un autre numéro**, même pour les mêmes nœuds et dans un autre document : une image
/// gardée ne se reprend jamais à tort.
#[test]
fn allume_714_deux_allumages_n_ont_pas_le_meme_numero() {
    let (mut un, mut deux) = (store(), store());
    let mut numeros = HashSet::new();
    for s in [&mut un, &mut deux] {
        for _ in 0..2 {
            s.allumer(les(&["a"]));
            numeros.insert(s.allumes().expect("allumé").numero());
        }
    }
    assert_eq!(numeros.len(), 4);
}

/// **Une flèche reste si tout ce qu'elle relie est allumé**, ou si le mot est écrit sur elle.
#[test]
fn allume_714_une_fleche_suit_ce_qu_elle_relie() {
    let mut store = store();
    let presence = |store: &Store, fleche: &str, bouts: [&str; 2]| {
        let regard = |id| crate::lentille::Regard {
            id,
            date: None,
            domaines: &[],
            membrane: None,
        };
        store.presence_d_une_relation(regard(fleche), bouts.map(|b| Some(regard(b))))
    };
    store.allumer(les(&["a", "c", "dite"]));
    assert_eq!(presence(&store, "f", ["a", "c"]), 1.0);
    assert_eq!(presence(&store, "f", ["a", "b"]), PALI);
    assert_eq!(presence(&store, "dite", ["a", "b"]), 1.0, "écrit sur elle");
}

/// **Avec la frise, le plus pâle des deux l'emporte** : allumé mais hors de la période, il s'estompe.
#[test]
fn allume_714_la_frise_garde_son_mot_a_dire() {
    let mut store = store();
    let board = store.project.active_board_id.clone();
    let revolution = crate::types::TemporalAnchor {
        start: 1789,
        end: 1799,
        label: None,
    };
    store.ancrer_dans_le_temps(&board, &["a".to_string()], Some(&revolution));
    store.set_temporal_filter(Some(TemporalFilter {
        start: 1914,
        end: 1918,
    }));
    store.allumer(les(&["a"]));
    assert_eq!(presence(&store, "a"), ESTOMPE);
    assert_eq!(presence(&store, "b"), PALI);
}
