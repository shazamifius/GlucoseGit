use crate::store::Store;
use crate::types::{Annotation, BoardImage, CanvasFolder};

/// Un tableau de trois textes a, b, c, de deux photos et de deux dossiers ; rien de choisi, la main levée.
fn trois() -> Store {
    let mut s = Store::new("choix");
    let b = s.project.active_board_id.clone();
    for id in ["a", "b", "c"] {
        s.add_annotation(&b, Annotation::text(id, 0.0, 0.0, "x"));
    }
    for id in ["dossier", "autre"] {
        s.create_folder_with_content(&b, CanvasFolder::new(id, "d", ""), Vec::new());
    }
    for id in ["p", "q"] {
        s.add_image(&b, BoardImage::new(id, 0.0, 0.0, 9.0, 9.0));
    }
    s.clear_selection();
    s.noter_les_choix(false);
    s
}

/// Ces textes deviennent la sélection, et la main se lève.
fn choisir(s: &mut Store, ids: &[&str]) {
    s.clear_selection();
    s.set_selected_annotation_ids(ids.iter().map(|i| (*i).to_string()).collect());
    s.noter_les_choix(false);
}

fn choisis(s: &Store) -> Vec<String> {
    s.selected_annotation_ids.to_vec()
}

fn deplacer(s: &mut Store) {
    let b = s.project.active_board_id.clone();
    s.begin_live_edit();
    s.move_selected(&b, 5.0, 0.0);
    s.end_live_edit();
}

/// **🐞 250 : des choix à la suite ne font qu'un pas** : un `Ctrl+Z` rend le dernier qui portait quelque
/// chose, le suivant est au document ; `Ctrl+Y` le refait.
#[test]
fn choix_250_une_suite_de_choix_ne_fait_qu_un_pas() {
    let mut s = trois();
    for ids in [&["a", "b"][..], &["c"], &[], &["a"], &[], &["b"], &[]] {
        choisir(&mut s, ids);
    }
    assert!(s.annuler_un_choix());
    assert_eq!(choisis(&s), ["b"], "le dernier perdu");
    assert!(!s.annuler_un_choix(), "le suivant est au document");
    assert!(s.refaire_un_choix());
    assert!(choisis(&s).is_empty());
    assert!(!s.refaire_un_choix());
    assert!(s.annuler_un_choix(), "et il se rend encore");
    assert_eq!(choisis(&s), ["b"]);
}

/// **Ce qui ne rend rien ne prend pas un `Ctrl+Z`** : un premier choix, des clics dans le vide, le même
/// lot dans un autre ordre, un choix perdu puis repris à la main (🐞 218).
#[test]
fn choix_250_ce_qui_ne_rend_rien_ne_prend_pas_un_ctrl_z() {
    let suites: [&[&[&str]]; 5] = [
        &[&["a"]],
        &[&[], &[], &[]],
        &[&["a", "b"], &["b", "a"]],
        &[&["a"], &[], &["a"]],
        &[&["a"], &["a"]],
    ];
    for suite in suites {
        let mut s = trois();
        for ids in suite {
            choisir(&mut s, ids);
        }
        assert!(!s.annuler_un_choix(), "{suite:?}");
    }
}

/// Chaque sorte de nœud est un choix qui se rend : une photo, un texte, un dossier.
#[test]
fn choix_250_chaque_sorte_de_noeud_se_rend() {
    let choisir_un: [fn(&mut Store, usize); 3] = [
        |s, k| s.set_selected_image_ids(vec![["p", "q"][k].into()]),
        |s, k| s.set_selected_annotation_ids(vec![["a", "b"][k].into()]),
        |s, k| s.selected_folder_ids = vec![["dossier", "autre"][k].to_string()].into(),
    ];
    for (n, choisir_un) in choisir_un.into_iter().enumerate() {
        let mut s = trois();
        let tout = |s: &Store| {
            let ids = s
                .selected_image_ids
                .iter()
                .chain(s.selected_annotation_ids.iter());
            let ids = ids.chain(s.selected_folder_ids.iter());
            ids.cloned().collect::<Vec<_>>()
        };
        choisir_un(&mut s, 0);
        s.noter_les_choix(false);
        let premier = tout(&s);
        choisir_un(&mut s, 1);
        s.noter_les_choix(false);
        assert!(s.annuler_un_choix(), "sorte {n}");
        assert_eq!(tout(&s), premier);
    }
}

/// **Un choix ne se rend que sur son tableau** : dans le dossier où l'on entre, `Ctrl+Z` est au
/// document, et rien ne s'y dit choisi ; revenu, le choix perdu se rend.
#[test]
fn choix_250_un_choix_ne_se_rend_que_sur_son_tableau() {
    let mut s = trois();
    choisir(&mut s, &["a", "b"]);
    s.try_enter_folder("dossier").expect("on entre");
    s.noter_les_choix(false);
    assert!(!s.annuler_un_choix());
    assert_eq!(s.compte_de_la_selection(), 0);
    s.exit_folder();
    s.noter_les_choix(false);
    assert!(s.annuler_un_choix());
    assert_eq!(choisis(&s), ["a", "b"]);
}

#[test]
fn choix_250_un_rectangle_qui_grandit_n_est_qu_un_choix() {
    let mut s = trois();
    choisir(&mut s, &["c"]);
    s.set_selected_annotation_ids(vec!["a".into()]);
    s.noter_les_choix(true); // la main tient encore
    s.select_annotation("b".into(), true);
    s.noter_les_choix(true);
    s.noter_les_choix(false); // levée
    assert!(s.annuler_un_choix());
    assert_eq!(choisis(&s), ["c"]);
}

/// Le déplacement est le plus récent : `Ctrl+Z` le défait, pas le choix — qu'on l'ait noté ou non.
#[test]
fn choix_250_un_geste_du_document_passe_avant() {
    for note in [true, false] {
        let mut s = trois();
        choisir(&mut s, &["a"]);
        choisir(&mut s, &["b"]);
        deplacer(&mut s);
        if note {
            s.noter_les_choix(false);
        }
        assert!(!s.annuler_un_choix(), "{note}");
    }
}

#[test]
fn choix_250_un_nouveau_choix_efface_ce_qu_on_pouvait_refaire() {
    let mut s = trois();
    choisir(&mut s, &["a"]);
    choisir(&mut s, &["b"]);
    assert!(s.annuler_un_choix());
    choisir(&mut s, &["c"]);
    assert!(!s.refaire_un_choix());
}

/// **🐞 509 : une réponse se fait sous le choix de sa question**, sans ce qui n'est plus là ; ensuite, le choix d'à présent revient,
/// sauf si la réponse en a fait un autre.
#[test]
fn bug_509_une_reponse_se_fait_sous_le_choix_de_sa_question() {
    use crate::types::Annotation;
    let mut s = Store::new("choix");
    let b = s.project.active_board_id.clone();
    for id in ["a", "b", "colle"] {
        s.add_annotation(&b, Annotation::text(id, 0.0, 0.0, "x"));
    }
    let choisir = |s: &mut Store, ids: &[&str]| {
        s.clear_selection();
        s.set_selected_annotation_ids(ids.iter().map(ToString::to_string).collect());
    };
    choisir(&mut s, &["b", "a"]);
    let alors = s.choisis();
    choisir(&mut s, &["a", "b"]);
    assert!(s.remettre_le_choix(&alors).is_none(), "le même");

    s.remove_annotations(&b, &["b"]);
    choisir(&mut s, &["colle"]);
    let ecarte = s.remettre_le_choix(&alors).expect("un autre");
    assert_eq!(s.selected_annotation_ids.to_vec(), ["a"]);
    s.delete_selected(&b);
    s.redonner_le_choix(&ecarte);
    assert_eq!(s.selected_annotation_ids.to_vec(), ["colle"]);
    assert!(s.board(&b).is_some_and(|t| t.annotation("colle").is_some()));

    let ecarte = s.remettre_le_choix(&alors).expect("un autre");
    s.add_annotation(&b, Annotation::text("neuf", 0.0, 0.0, "x"));
    s.redonner_le_choix(&ecarte);
    assert_eq!(s.selected_annotation_ids.to_vec(), ["neuf"]);
}
