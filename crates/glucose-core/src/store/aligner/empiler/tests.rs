//! Les épreuves d'EMPILER : chaque image montre au moins un quart d'elle-même, l'ordre
//! où elles se tiennent, leur angle gardé, un seul geste, et le même chez un autre participant.

use crate::store::{Envoi, Rangee, Store};
use crate::types::{Annotation, BoardImage, Project};

/// Une image de cette taille, son coin en haut à gauche là.
fn image(id: &str, (x, y): (f64, f64), (l, h): (f64, f64)) -> BoardImage {
    BoardImage::new(id, x + l / 2.0, y + h / 2.0, l, h)
}

/// Un tableau, ces images dans cet ordre de couche, toutes choisies.
fn choisies(images: Vec<BoardImage>) -> (Store, String) {
    let mut store = Store::new("empiler");
    let board = store.project.active_board_id.clone();
    let ids: Vec<String> = images.iter().map(|i| i.id.clone()).collect();
    for i in images {
        store.add_image(&board, i);
    }
    store.journal.clear();
    store.set_selected_image_ids(ids);
    (store, board)
}

/// Une ligne de trois images : « a », « b », « c » de gauche à droite, « b » au-dessus de tout.
fn trois() -> (Store, String) {
    choisies(vec![
        image("c", (900.0, 40.0), (100.0, 300.0)),
        image("a", (0.0, 10.0), (400.0, 200.0)),
        image("b", (500.0, 0.0), (800.0, 600.0)),
    ])
}

/// La couche du premier tableau, de l'arrière vers l'avant : l'image, et le coin de sa boîte.
fn couche(p: &Project) -> Vec<(String, f64, f64)> {
    (p.boards[0].images.iter())
        .map(|i| (i.id.clone(), i.bounds().left, i.bounds().top))
        .collect()
}

fn ids(p: &Project) -> Vec<String> {
    couche(p).into_iter().map(|(id, _, _)| id).collect()
}

fn proche(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// **La part d'une image que rien ne recouvre**, comptée sur une grille de cent sur cent.
fn part_visible(p: &Project, id: &str) -> f64 {
    let images = &p.boards[0].images;
    let rang = images.iter().position(|i| i.id == id).expect("là");
    let r = images[rang].bounds();
    let mut vus = 0;
    for k in 0..10_000 {
        let x = r.left + r.width * (f64::from(k % 100) + 0.5) / 100.0;
        let y = r.top + r.height * (f64::from(k / 100) + 0.5) / 100.0;
        let couvert = images[rang + 1..].iter().any(|dessus| {
            let d = dessus.bounds();
            x > d.left && x < d.left + d.width && y > d.top && y < d.top + d.height
        });
        vus += i32::from(!couvert);
    }
    f64::from(vus) / 10_000.0
}

/// **Chaque image dépasse assez pour être attrapée** : un quart d'elle au moins, une petite sous une
/// grande comme une grande sous une petite ; l'éventail part du coin de la sélection.
#[test]
fn empiler_chaque_image_montre_au_moins_un_quart_d_elle() {
    let (mut store, board) = trois();
    assert_eq!(store.empiler_la_selection(&board), 3);
    let p = &store.project;
    for id in ["a", "b", "c"] {
        let part = part_visible(p, id);
        assert!(part > 0.24, "{id} ne montre que {part}");
    }
    let (_, x, y) = couche(p)[0].clone();
    assert!(proche(x, 0.0) && proche(y, 0.0), "le coin : {x}, {y}");
    let a = part_visible(p, "a");
    assert!(
        a < 0.27,
        "« a », sous une plus grande, est bien dessous : {a}"
    );
}

/// **L'ordre où elles se tiennent** : la première à gauche dessous, la dernière devant ; une image
/// restée entre elles dans la couche passe derrière. « Distribuer » les remet dans le même ordre.
#[test]
fn empiler_garde_l_ordre_ou_elles_se_tiennent() {
    let (mut store, board) = trois();
    store.add_image(&board, image("autre", (5000.0, 0.0), (50.0, 50.0)));
    store.set_selected_image_ids(vec!["c".into(), "a".into(), "b".into()]);
    store.empiler_la_selection(&board);
    assert_eq!(ids(&store.project), ["autre", "a", "b", "c"]);
    store.distribuer_la_selection(&board, Rangee::Ligne, 16.0);
    let mut ligne = couche(&store.project);
    ligne.retain(|(id, _, _)| id != "autre");
    ligne.sort_by(|a, b| a.1.total_cmp(&b.1));
    let suite: Vec<&str> = ligne.iter().map(|(id, _, _)| id.as_str()).collect();
    assert_eq!(suite, ["a", "b", "c"], "côte à côte, la même suite");
    assert!(proche(ligne[1].1, 416.0), "sans se recouvrir : {ligne:?}");
}

/// **Un seul `Ctrl+Z`** rend les places et la couche ; `Ctrl+Y` refait l'éventail.
#[test]
fn empiler_se_defait_d_un_geste() {
    let (mut store, board) = trois();
    let avant = couche(&store.project);
    store.empiler_la_selection(&board);
    let apres = couche(&store.project);
    assert_eq!(store.undo_depth(), 1, "un geste");
    assert!(store.undo());
    let rendue = couche(&store.project);
    assert_eq!(ids(&store.project), ["c", "a", "b"], "la couche d'avant");
    for (r, a) in rendue.iter().zip(&avant) {
        assert!(proche(r.1, a.1) && proche(r.2, a.2), "{r:?} et {a:?}");
    }
    assert!(store.redo());
    let refaite: Vec<String> = ids(&store.project);
    let voulue: Vec<String> = apres.into_iter().map(|(id, _, _)| id).collect();
    assert_eq!(refaite, voulue);
}

/// **Rien d'offert quand rien ne changerait** : déjà empilées, une seule image, ou une seule avec un
/// texte et une image verrouillée. Les mêmes places dans un autre ordre de couche, si.
#[test]
fn empiler_ne_s_offre_que_s_il_change_quelque_chose() {
    let (mut store, board) = trois();
    assert!(store.peut_empiler_la_selection(&board));
    store.empiler_la_selection(&board);
    assert!(!store.peut_empiler_la_selection(&board), "déjà empilées");
    assert_eq!(store.empiler_la_selection(&board), 0);
    assert_eq!(store.undo_depth(), 1, "aucun geste vide");

    store.set_selected_image_ids(vec!["a".into()]);
    store.move_selection_in_stack(&board, crate::store::StackMove::Front);
    store.set_selected_image_ids(vec!["a".into(), "b".into(), "c".into()]);
    assert!(
        store.peut_empiler_la_selection(&board),
        "« a » est passée devant : la pile n'est plus dans l'ordre"
    );

    store.set_selected_image_ids(vec!["a".into(), "b".into()]);
    store.update_image(&board, "b", |i| i.locked = true);
    store.add_annotation(&board, Annotation::text("t", 0.0, 900.0, "un texte"));
    store.set_selected_image_ids(vec!["a".into(), "b".into()]);
    store.set_selected_annotation_ids(vec!["t".into()]);
    assert!(
        !store.peut_empiler_la_selection(&board),
        "une seule image libre : un texte ne s'empile pas"
    );
}

/// **Une image tournée garde son angle** : elle se pose par la boîte que l'œil voit.
#[test]
fn empiler_garde_l_angle_de_chaque_image() {
    let mut penchee = image("p", (600.0, 0.0), (300.0, 100.0));
    penchee.rotation = 0.5;
    let (mut store, board) = choisies(vec![image("a", (0.0, 0.0), (200.0, 200.0)), penchee]);
    let haut = (store.image(&board, "p").expect("là").bounds().top).min(0.0);
    store.empiler_la_selection(&board);
    let p = store.image(&board, "p").expect("là");
    assert_eq!(p.rotation, 0.5);
    let pas = 1.0 - 0.75_f64.sqrt();
    assert!(proche(p.bounds().left, 200.0 * pas));
    assert!(proche(p.bounds().top, haut + 200.0 * pas));
}

/// **Une image empilée dans une membrane y entre**, dans le même geste (MEMB-1).
#[test]
fn empiler_depose_dans_la_membrane_ou_l_on_tombe() {
    let (mut store, board) = choisies(Vec::new());
    store.add_annotation(&board, Annotation::membrane("m", 0.0, 0.0, 900.0, 900.0));
    let mut dedans = image("a", (200.0, 200.0), (200.0, 200.0));
    dedans.membrane_id = Some("m".into());
    store.add_image(&board, dedans);
    store.add_image(&board, image("b", (2000.0, 300.0), (200.0, 200.0)));
    store.clear_selection();
    store.set_selected_image_ids(vec!["a".into(), "b".into()]);
    store.empiler_la_selection(&board);
    let dans = |s: &Store| s.image(&board, "b").and_then(|i| i.membrane_id.clone());
    assert_eq!(dans(&store).as_deref(), Some("m"));
    assert!(store.undo());
    assert_eq!(dans(&store), None, "le même geste");
}

/// **Chez un autre participant, le même éventail** : un déplacement part nommé par les rangs d'après
/// le geste ; l'ordre de la couche doit donc être fait avant lui.
#[test]
fn empiler_donne_le_meme_eventail_dans_un_canevas_partage() {
    let (mut store, board) = trois();
    assert!(store.partager_ce_canevas("a7"));
    store.partager_les_gestes();
    store.prendre_les_sortants();
    let mut ailleurs = store.project.clone();
    store.empiler_la_selection(&board);
    store.partager_les_gestes();
    let mut recus = 0;
    for lettre in store.prendre_les_sortants() {
        if let Envoi::Geste(geste) = &lettre.envoi {
            let fait = geste.appliquer(&mut ailleurs);
            assert!(fait.rencontres.is_empty(), "{:?}", fait.rencontres);
            recus += 1;
        }
    }
    assert_eq!(recus, 1, "un geste part");
    assert_eq!(ids(&ailleurs), ids(&store.project));
    for (la, ici) in couche(&ailleurs).iter().zip(&couche(&store.project)) {
        assert!(proche(la.1, ici.1) && proche(la.2, ici.2), "{la:?} {ici:?}");
    }
}
