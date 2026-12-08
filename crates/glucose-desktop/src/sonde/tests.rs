//! La liste d'une image à l'autre (fiche 281) : ce qui apparaît, change, bouge ou disparaît
//! salit sa place ; ce qui reste pareil ne salit rien.

use super::Liste;

type L = Liste<String, u32, i32>;

/// Une image : chaque élément `(nom, contenu, place)` se note ; les places salies, dans l'ordre.
fn image(liste: &mut L, elements: &[(&str, u32, i32)]) -> Vec<i32> {
    let mut sales = Vec::new();
    liste.commencer();
    for &(nom, contenu, place) in elements {
        let meme = |c: &u32| *c == contenu;
        let neuf = || (nom.to_owned(), contenu);
        liste.noter(nom, place, (meme, neuf), &mut |p| sales.push(p));
    }
    liste.finir(&mut |p| sales.push(p));
    sales
}

#[test]
fn ce_qui_apparait_salit_sa_place() {
    let mut l = L::default();
    assert!(l.est_vide());
    assert_eq!(image(&mut l, &[("a", 1, 10), ("b", 2, 20)]), vec![10, 20]);
    assert!(!l.est_vide());
}

#[test]
fn ce_qui_reste_pareil_ne_salit_rien() {
    let mut l = L::default();
    image(&mut l, &[("a", 1, 10), ("b", 2, 20)]);
    assert_eq!(
        image(&mut l, &[("a", 1, 10), ("b", 2, 20)]),
        Vec::<i32>::new()
    );
}

#[test]
fn un_contenu_change_salit_sa_place() {
    let mut l = L::default();
    image(&mut l, &[("a", 1, 10)]);
    assert_eq!(image(&mut l, &[("a", 5, 10)]), vec![10, 10]);
    // Le contenu neuf est retenu : l'image suivante, pareille, ne salit plus rien.
    assert_eq!(image(&mut l, &[("a", 5, 10)]), Vec::<i32>::new());
}

#[test]
fn ce_qui_bouge_salit_l_ancienne_place_et_la_nouvelle() {
    let mut l = L::default();
    image(&mut l, &[("a", 1, 10)]);
    assert_eq!(image(&mut l, &[("a", 1, 30)]), vec![10, 30]);
    assert_eq!(image(&mut l, &[("a", 1, 30)]), Vec::<i32>::new());
}

#[test]
fn ce_qui_disparait_salit_sa_place_d_avant() {
    let mut l = L::default();
    image(&mut l, &[("a", 1, 10), ("b", 2, 20)]);
    assert_eq!(image(&mut l, &[("a", 1, 10)]), vec![20]);
    // Disparu, il est oublié : il ne salit qu'une fois.
    assert_eq!(image(&mut l, &[("a", 1, 10)]), Vec::<i32>::new());
}

#[test]
fn note_deux_fois_dans_la_meme_image_il_ne_compte_qu_une() {
    // Un nœud montré par la vue et par une minimisée : la première place est la sienne.
    let mut l = L::default();
    image(&mut l, &[("a", 1, 10)]);
    assert_eq!(
        image(&mut l, &[("a", 1, 10), ("a", 9, 99)]),
        Vec::<i32>::new()
    );
}

#[test]
fn oublier_rend_la_liste_vide() {
    let mut l = L::default();
    image(&mut l, &[("a", 1, 10)]);
    l.oublier();
    assert!(l.est_vide());
    assert_eq!(image(&mut l, &[("a", 1, 10)]), vec![10]);
}
