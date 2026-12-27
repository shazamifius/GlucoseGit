use super::*;
use crate::types::Annotation;

fn document(textes: &[(&str, &str)]) -> Project {
    let mut p = Project::new("d");
    for (id, mots) in textes {
        let texte = Annotation::text(*id, 0.0, 0.0, *mots);
        p.boards[0].annotations.push(texte);
    }
    p
}

fn touches(noms: &[&str]) -> Touches {
    Touches(noms.iter().map(|n| n.to_string()).collect())
}

/// 🐞 417 — Perdu, changé, de trop : sans geste, le passé commun devient ce qui est ici ; touché, il reste ce qu'il était.
#[test]
fn ecart_417_le_passe_commun_prend_ce_qu_aucun_geste_n_explique() {
    let commun = document(&[("a", "1"), ("b", "2"), ("c", "3")]);
    let mut ici = document(&[("a", "1"), ("d", "4"), ("c", "abîmé")]);
    ici.boards[0].id.clone_from(&commun.boards[0].id);
    let mut a = commun.clone();
    let mut ecarts = oublier_les_ecarts(&mut a, &ici, &touches(&[]));
    ecarts.sort();
    assert_eq!(ecarts, ["b", "c", "d"]);
    assert_eq!(a.boards[0].annotations, ici.boards[0].annotations);

    let mut a = commun.clone();
    let mien = touches(&["b", "c", "d"]);
    assert!(oublier_les_ecarts(&mut a, &ici, &mien).is_empty());
    assert_eq!(a.boards, commun.boards, "mon travail reste un travail");
}

/// Un tableau d'un seul côté : perdu sans geste, il revient ; un geste sur un seul de ses nœuds suffit à ne pas en décider.
#[test]
fn ecart_417_un_tableau_perdu_n_est_un_ecart_que_si_rien_dedans_n_a_ete_touche() {
    let commun = document(&[("a", "1")]);
    let mut ici = commun.clone();
    ici.boards.clear();
    let mut a = commun.clone();
    let id = commun.boards[0].id.clone();
    assert_eq!(oublier_les_ecarts(&mut a, &ici, &touches(&[])), [id]);
    assert!(a.boards.is_empty());
    let mut a = commun.clone();
    assert!(oublier_les_ecarts(&mut a, &ici, &touches(&["a"])).is_empty());
    assert_eq!(a, commun);
}

/// Un rideau personnel n'est jamais allé dans la salle, qui ne saurait pas le rendre : sans geste, il reste ce qu'il est ici.
#[test]
fn ecart_417_un_rideau_personnel_n_est_jamais_un_ecart() {
    let commun = document(&[("a", "1")]);
    let mut ici = commun.clone();
    let mut rideau = document(&[("secret", "le mien")]).boards.remove(0);
    rideau.id = "ici-a7-3".into();
    assert!(est_d_ici(&rideau.id));
    ici.boards.push(rideau);
    let mut a = commun.clone();
    assert!(oublier_les_ecarts(&mut a, &ici, &touches(&[])).is_empty());
    assert_eq!(a, commun, "la fusion le lit comme né ici : il reste");
}
