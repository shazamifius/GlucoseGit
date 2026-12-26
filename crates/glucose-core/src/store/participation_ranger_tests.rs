//! 🐞 370 : un geste qui déplace des nœuds et en retire un déplace les mêmes chez les autres.

use super::tests::{depart, Salle};
use crate::store::Store;
use crate::types::{BoardImage, CanvasFolder};

const T: &str = "main";

fn places(s: &Store) -> Vec<(String, f64, f64)> {
    let b = &s.project.boards[0];
    let mut v: Vec<_> = (b.images.iter())
        .map(|i| (i.id.clone(), i.x, i.y))
        .collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

/// Ce qu'Alice vient de faire arrive chez Bob : les mêmes nœuds, aux mêmes places.
fn pareils(salle: &mut Salle, alice: &mut Store, bob: &mut Store, quoi: &str) {
    salle.poster(alice);
    salle.livrer(alice);
    salle.livrer(bob);
    assert_eq!(places(alice), places(bob), "{quoi}");
}

/// **Une photo lâchée sur un dossier** : le glisser et le rangement sont un seul geste. Chez l'autre, la voisine qui avait pris
/// son rang partait à sa place.
#[test]
fn ranger_370_lachee_sur_un_dossier_sa_voisine_ne_bouge_pas() {
    let (mut salle, mut alice, mut bob) = depart();
    // Loin : un dossier qui naît prend ce qu'il recouvre.
    let mut d = CanvasFolder::new("d", "archive", "");
    d.x = 3000.0;
    alice.create_folder(T, d);
    pareils(&mut salle, &mut alice, &mut bob, "le dossier");
    let avant = places(&alice);
    alice.begin_live_edit();
    alice.select_image("a".into(), false);
    alice.move_selected(T, 400.0, 30.0);
    let range = alice.ranger_dans_un_dossier(T, "d", &["a"]);
    assert!(range.is_ok());
    alice.end_live_edit();
    assert_eq!(places(&alice)[..], avant[1..], "les autres n'ont pas bougé");
    pareils(&mut salle, &mut alice, &mut bob, "le geste");
    assert!(alice.undo());
    assert_eq!(places(&alice), avant);
    pareils(&mut salle, &mut alice, &mut bob, "son Ctrl+Z");
    assert!(alice.redo());
    pareils(&mut salle, &mut alice, &mut bob, "son Ctrl+Y");
}

/// **« Empiler » change l'ordre, puis les places** : son `Ctrl+Z` rend les places d'abord.
#[test]
fn ranger_370_empiler_se_defait_pareil_chez_l_autre() {
    let (mut salle, mut alice, mut bob) = depart();
    for (k, id) in ["d", "e"].into_iter().enumerate() {
        let x = 500.0 - 400.0 * k as f64;
        alice.add_image(T, BoardImage::new(id, x, 900.0, 100.0, 100.0));
    }
    alice.select_image("a".into(), false);
    alice.select_image("d".into(), true);
    alice.select_image("e".into(), true);
    pareils(&mut salle, &mut alice, &mut bob, "le départ");
    let avant = places(&alice);
    assert!(alice.empiler_la_selection(T) > 0);
    pareils(&mut salle, &mut alice, &mut bob, "empiler");
    assert_ne!(places(&alice), avant, "la scène exerce le cas");
    assert!(alice.undo());
    assert_eq!(places(&alice), avant);
    pareils(&mut salle, &mut alice, &mut bob, "son Ctrl+Z");
    assert!(alice.redo());
    pareils(&mut salle, &mut alice, &mut bob, "son Ctrl+Y");
}
