//! **Deux membranes qui se contiennent l'une l'autre** : le magasin ne les fait jamais naître, mais
//! un document ou un geste venu d'un autre appareil peut les porter. Rien de ce qui parcourt les
//! parentes ne doit tourner sans fin ni paniquer : chaque épreuve tourne dans un fil surveillé, et
//! tombe au bout de dix secondes.

use glucose_core::store::Store;
use glucose_core::types::Annotation;
use std::sync::mpsc;
use std::time::Duration;

/// Un tableau où « a » est dans « b » et « b » dans « a », plus un texte posé dans « a ».
fn en_boucle() -> (Store, String) {
    let mut store = Store::new("P");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, Annotation::membrane("a", 0.0, 0.0, 300.0, 300.0));
    store.add_annotation(&board, Annotation::membrane("b", 10.0, 10.0, 200.0, 200.0));
    store.add_annotation(&board, Annotation::text("t", 20.0, 20.0, "dedans"));
    let b = store.project.boards.iter_mut().find(|b| b.id == board);
    for ann in b.expect("le tableau").annotations.iter_mut() {
        match ann.id() {
            "a" => ann.set_membrane_id(Some("b".into())),
            "b" => ann.set_membrane_id(Some("a".into())),
            "t" => ann.set_membrane_id(Some("a".into())),
            _ => {}
        }
    }
    (store, board)
}

/// Joue `travail` dans un fil : s'il ne finit pas en dix secondes, l'épreuve tombe.
fn termine(nom: &str, travail: impl FnOnce() + Send + 'static) {
    let (envoi, recu) = mpsc::channel();
    std::thread::spawn(move || {
        travail();
        let _ = envoi.send(());
    });
    assert!(
        recu.recv_timeout(Duration::from_secs(10)).is_ok(),
        "{nom} tourne sans fin (ou panique) sur des membranes en boucle"
    );
}

#[test]
fn l_arbre_la_boite_et_l_export_finissent_sur_des_membranes_en_boucle() {
    termine("arbre, boîtes, export", || {
        let (store, board) = en_boucle();
        let _ = store.arbre(&board, &Default::default());
        for id in ["a", "b", "t"] {
            let _ = store.boite_d_un_noeud(&board, id);
        }
        let _ = glucose_core::export::build_scene(&store.project);
        let _ = glucose_core::export::project_to_markdown(&store.project);
    });
}

#[test]
fn grouper_et_ranger_finissent_sur_des_membranes_en_boucle() {
    termine("grouper", || {
        let (mut store, board) = en_boucle();
        let _ = store.grouper(&board, &["a".to_string(), "t".to_string()]);
    });
    termine("écrire en poussant", || {
        let (mut store, board) = en_boucle();
        if let Some(b) = store.project.boards.iter_mut().find(|b| b.id == board) {
            glucose_core::store::pousser::pousser_dans_le_tableau(b, "t", 100.0);
        }
    });
}

#[test]
fn l_enregistrement_finit_et_se_relit_sur_des_membranes_en_boucle() {
    termine("enregistrer puis relire", || {
        let (store, _) = en_boucle();
        let octets = glucose_core::persist::encode(
            &store.project,
            &glucose_core::types::AssetStore::new(),
            0,
        );
        let _ = glucose_core::persist::decode(&octets);
    });
}
