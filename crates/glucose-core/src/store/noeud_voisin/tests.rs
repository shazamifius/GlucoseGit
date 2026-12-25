//! Le nœud suivant et le précédent (fiche 538) : l'ordre, les deux bouts, d'où l'on part.

use super::*;
use crate::types::{Annotation, BoardImage};
use std::collections::HashSet;

fn texte(id: &str, x: f64, y: f64, dans: Option<&str>) -> Annotation {
    let mut t = Annotation::text(id, x, y, "un texte");
    t.set_membrane_id(dans.map(Into::into));
    t
}

/// Dans l'ordre de lecture : « haut », la membrane « m », ses deux textes « g » et « d », l'image
/// « i », « bas » ; et une flèche « f ». Le document les porte dans un autre ordre.
fn tableau() -> Store {
    let mut s = Store::new("voisin");
    let b = s.project.active_board_id.clone();
    for a in [
        texte("bas", 0.0, 900.0, None),
        texte("d", 300.0, 220.0, Some("m")),
        Annotation::arrow("f", 0.0, 0.0, 0.0, 900.0),
        texte("g", 20.0, 220.0, Some("m")),
        Annotation::membrane("m", 0.0, 200.0, 600.0, 300.0),
        texte("haut", 0.0, 0.0, None),
    ] {
        s.add_annotation(&b, a);
    }
    s.add_image(&b, BoardImage::new("i", 50.0, 650.0, 100.0, 100.0));
    s.clear_selection();
    s
}

const SUITE: [&str; 6] = ["haut", "m", "g", "d", "i", "bas"];

/// Le voisin, quand l'écran ne montre que `vus`.
fn voisin(s: &Store, vers: Voisine, vus: &[&str]) -> Option<String> {
    s.noeud_voisin(vers, |n| vus.contains(&n.id))
        .map(|n| n.id.to_string())
}

fn choisir(s: &mut Store, id: &str) {
    match id {
        "i" => s.select_image(id.into(), false),
        _ => s.select_annotation(id.into(), false),
    }
}

/// **Un tour entier, dans les deux sens** : chaque nœud une fois, ce qu'une membrane contient juste
/// après elle, la flèche jamais ; au bout, l'autre bout.
#[test]
fn noeud_voisin_fait_le_tour_dans_l_ordre_de_l_arbre() {
    let mut s = tableau();
    let b = s.project.active_board_id.clone();
    let arbre: Vec<String> = s
        .arbre(&b, &Default::default())
        .into_iter()
        .map(|l| l.id)
        .collect();
    assert_eq!(arbre, SUITE, "la suite est celle que le tiroir montre");
    for (k, id) in SUITE.iter().enumerate() {
        choisir(&mut s, id);
        let suivant = SUITE[(k + 1) % SUITE.len()];
        let precedent = SUITE[(k + SUITE.len() - 1) % SUITE.len()];
        assert_eq!(voisin(&s, Voisine::Suivante, &[]).as_deref(), Some(suivant));
        assert_eq!(
            voisin(&s, Voisine::Precedente, &[]).as_deref(),
            Some(precedent)
        );
    }
}

/// **Rien de choisi, on part de ce qu'on regarde** : le premier que l'écran montre, ou le dernier ;
/// rien à l'écran, un bout du tableau. Une flèche choisie ne donne pas de place dans la suite.
#[test]
fn noeud_voisin_part_de_ce_que_l_ecran_montre() {
    let mut s = tableau();
    let vus = ["i", "g", "d"];
    for fleche in [false, true] {
        if fleche {
            s.select_annotation("f".into(), false);
        }
        let de = |vers, vus: &[&str]| voisin(&s, vers, vus);
        assert_eq!(de(Voisine::Suivante, &vus).as_deref(), Some("g"));
        assert_eq!(de(Voisine::Precedente, &vus).as_deref(), Some("i"));
        assert_eq!(de(Voisine::Suivante, &[]).as_deref(), Some("haut"));
        assert_eq!(de(Voisine::Precedente, &[]).as_deref(), Some("bas"));
    }
    // Un nœud choisi l'emporte sur ce que l'écran montre.
    choisir(&mut s, "i");
    assert_eq!(voisin(&s, Voisine::Suivante, &vus).as_deref(), Some("bas"));
}

/// **De plusieurs choisis, on sort par le bon côté** : après le dernier, avant le premier.
#[test]
fn noeud_voisin_sort_d_un_choix_par_le_bon_cote() {
    let mut s = tableau();
    s.set_selected_annotation_ids(vec!["d".into(), "m".into()]);
    assert_eq!(voisin(&s, Voisine::Suivante, &[]).as_deref(), Some("i"));
    assert_eq!(
        voisin(&s, Voisine::Precedente, &[]).as_deref(),
        Some("haut")
    );
}

/// **Entré dans une membrane, on n'en sort pas** : la suite est son contenu seul, et un nœud choisi
/// dehors n'y a pas de place.
#[test]
fn noeud_voisin_reste_dans_la_membrane_ou_l_on_est_entre() {
    let mut s = tableau();
    s.focus = Some("m".into());
    choisir(&mut s, "d");
    assert_eq!(voisin(&s, Voisine::Suivante, &[]).as_deref(), Some("g"));
    choisir(&mut s, "g");
    assert_eq!(voisin(&s, Voisine::Precedente, &[]).as_deref(), Some("d"));
    choisir(&mut s, "bas");
    assert_eq!(voisin(&s, Voisine::Suivante, &[]).as_deref(), Some("g"));
}

/// **Un tableau vide, ou qui n'a que des flèches, n'a pas de voisin** ; un seul nœud est le sien.
#[test]
fn noeud_voisin_d_un_tableau_vide_et_d_un_seul_noeud() {
    let mut s = Store::new("vide");
    let b = s.project.active_board_id.clone();
    s.add_annotation(&b, Annotation::arrow("f", 0.0, 0.0, 5.0, 5.0));
    for vers in [Voisine::Suivante, Voisine::Precedente] {
        assert_eq!(voisin(&s, vers, &["f"]), None);
    }
    s.add_annotation(&b, texte("seul", 0.0, 0.0, None));
    choisir(&mut s, "seul");
    for vers in [Voisine::Suivante, Voisine::Precedente] {
        assert_eq!(voisin(&s, vers, &[]).as_deref(), Some("seul"));
    }
}

/// **Dix mille nœuds dans deux mille membranes** : la suite les porte tous, une fois chacun, chacun
/// après la membrane qui le contient.
#[test]
fn noeud_voisin_dix_mille_noeuds_chacun_une_fois() {
    let mut s = Store::new("grand");
    let id = s.project.active_board_id.clone();
    let mut annotations = Vec::new();
    for m in 0..2000 {
        let (nom, y) = (format!("m{m}"), f64::from(m) * 100.0);
        for k in 0..4 {
            let x = f64::from(k) * 10.0;
            annotations.push(texte(&format!("{nom}-{k}"), x, y + 10.0, Some(&nom)));
        }
        annotations.push(Annotation::membrane(nom, 0.0, y, 400.0, 90.0));
    }
    s.active_board_mut().expect("un tableau").annotations = annotations;
    let suite = s.suite_de_lecture(&id, None);
    let noms: HashSet<&str> = suite.iter().map(|n| n.id).collect();
    assert_eq!((suite.len(), noms.len()), (10_000, 10_000));
    for (k, n) in suite.iter().enumerate() {
        let (m, reste) = (k / 5, k % 5);
        let attendu = match reste {
            0 => format!("m{m}"),
            r => format!("m{m}-{}", r - 1),
        };
        assert_eq!(n.id, attendu);
    }
}
