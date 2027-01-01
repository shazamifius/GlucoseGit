//! 🐞 540 — **un document tient dans la place qu'on lui donne, ou ne s'ouvre pas** : ses nœuds comptés comme ils pèsent en
//! mémoire, pas comme le fichier les écrit, et ceux que son histoire pose comme ceux de sa base.

use super::*;
use crate::persist::histoire::ouvrir::ouvrir_dans;

/// Ce que pèse un texte, lu dans le code : rien ici n'est recopié.
const UN: usize = size_of::<Annotation>();

fn texte(i: usize) -> Annotation {
    Annotation::text(format!("{i:x}"), 0.0, 0.0, "")
}

fn sans_rien() -> (Store, Fichier) {
    depuis(Store::new("x"))
}

/// Un fichier dont la base est ce document.
fn depuis(store: Store) -> (Store, Fichier) {
    let octets = crate::persist::encode(&store.project, &AssetStore::new(), 0);
    let chaine = Chaine::de_la_base(&octets).expect("une base neuve a sa table");
    let f = Fichier {
        octets,
        chaine,
        bornes: Vec::new(),
    };
    (store, f)
}

fn avec_des_textes(n: usize) -> (Store, Fichier) {
    let mut store = Store::new("x");
    store.project.boards[0]
        .annotations
        .extend((0..n).map(texte));
    depuis(store)
}

/// S'ouvre-t-il dans cette place ? Un refus le dit avec la mémoire, jamais avec un fichier abîmé.
fn tient(f: &Fichier, place: usize) -> bool {
    match ouvrir_dans(&mut Cursor::new(&f.octets), place) {
        Ok(o) => {
            assert_eq!(o.geste_en_echec, None, "ouvert en entier");
            true
        }
        Err(e) => {
            let dit = e.to_string();
            assert!(dit.contains("plus de mémoire que cet appareil"), "{dit}");
            false
        }
    }
}

#[test]
fn place_540_les_noeuds_de_la_base_prennent_la_leur() {
    let (_, f) = avec_des_textes(1000);
    assert!(f.octets.len() < 100 * 1000, "presque rien dans le fichier");
    assert!(!tient(&f, 1000 * UN));
    assert!(tient(&f, 1100 * UN));
}

#[test]
fn place_540_ceux_que_les_gestes_posent_aussi() {
    let (mut store, mut f) = sans_rien();
    let b = store.project.active_board_id.clone();
    for i in 0..1000 {
        store.add_annotation(&b, texte(i));
    }
    f.gestes(&mut store, 7);
    assert!(!tient(&f, 1000 * UN));
    assert!(tient(&f, 1200 * UN));
}

/// Un geste se lit, s'applique et s'oublie : déplacer cent fois un long texte ne pèse pas cent textes.
#[test]
fn place_540_ce_qui_change_cent_fois_ne_compte_qu_une() {
    let (mut store, mut f) = sans_rien();
    let b = store.project.active_board_id.clone();
    let long = 100_000;
    store.add_annotation(&b, Annotation::text("n", 0.0, 0.0, "a".repeat(long)));
    for i in 1..=100 {
        store.update_annotation(&b, "n", |a| {
            if let Annotation::Text { x, .. } = a {
                *x = f64::from(i);
            }
        });
    }
    f.gestes(&mut store, 7);
    assert!(f.gestes_ecrits() > 100, "chaque déplacement est un geste");
    assert!(
        tient(&f, 4 * long),
        "l'avant, l'après, et le texte lui-même"
    );
    assert!(!tient(&f, long));
}

/// Un après écrit en différence pèse son texte entier : sans lui, changer un texte rendrait sa place, et le document en
/// prendrait une qu'on ne lui a pas donnée.
#[test]
fn place_540_un_apres_en_difference_prend_la_sienne() {
    let (mut store, mut f) = sans_rien();
    let b = store.project.active_board_id.clone();
    let long = 100_000;
    let pose = |store: &mut Store, id: &str| {
        store.add_annotation(&b, Annotation::text(id, 0.0, 0.0, "a".repeat(long)));
    };
    pose(&mut store, "n");
    f.gestes(&mut store, 7);
    let avant = f.octets.len();
    store.update_annotation(&b, "n", |a| {
        if let Annotation::Text { x, .. } = a {
            *x = 1.0;
        }
    });
    f.gestes(&mut store, 7);
    assert!(f.octets.len() - avant < long * 3 / 2, "en différence");
    for id in ["o", "p", "q"] {
        pose(&mut store, id);
    }
    f.gestes(&mut store, 7);
    assert!(
        !tient(&f, 7 * long / 2),
        "quatre textes dans la place de trois et demi"
    );
    assert!(tient(&f, 5 * long));
}

/// Ce qui se retire rend sa place.
#[test]
fn place_540_ce_qui_part_rend_la_sienne() {
    let (mut store, mut f) = sans_rien();
    let b = store.project.active_board_id.clone();
    for i in 0..1000 {
        store.add_annotation(&b, texte(i));
        store.remove_annotations(&b, &[&format!("{i:x}")]);
    }
    f.gestes(&mut store, 7);
    assert!(tient(&f, 100 * UN));
}

/// Un instantané remplace le document d'avant lui : toute la place est à lui.
#[test]
fn place_540_un_instantane_remplace_ce_qui_precede() {
    let (store, mut f) = avec_des_textes(1000);
    f.ajouter(nature::INSTANTANE, &contenu_instantane(&store.project));
    assert!(tient(&f, 1100 * UN));
    let (_, mut vide) = sans_rien();
    vide.ajouter(nature::INSTANTANE, &contenu_instantane(&store.project));
    assert!(!tient(&vide, 1000 * UN));
}

/// Ouvert, il grandit sans borne sous la main de celui qui l'a.
#[test]
fn place_540_un_document_ouvert_n_a_plus_de_borne() {
    let (mut store, mut f) = avec_des_textes(1000);
    let mut o = ouvrir_dans(&mut Cursor::new(&f.octets), 1100 * UN).expect("il tient");
    let b = store.project.active_board_id.clone();
    for i in 1000..3000 {
        store.add_annotation(&b, texte(i));
    }
    f.gestes(&mut store, 7);
    prolonger(&mut Cursor::new(&f.octets), &mut o).expect("il grandit");
    assert_eq!(o.projet.boards[0].annotations.len(), 3000);
}
