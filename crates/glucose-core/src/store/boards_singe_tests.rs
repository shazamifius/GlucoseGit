//! Les épreuves du singe : onglets, rangement, suppression et portails des tableaux.

use super::*;
use crate::types::CanvasFolder;

/// Trois onglets (`main`, `deux`, `trois`) ; un dossier dans `main`, un autre dans ce dossier.
fn magasin() -> (Store, String, String, String, String) {
    let mut s = Store::new("p");
    let deux = s.add_board("deux");
    let trois = s.add_board("trois");
    s.create_folder("main", CanvasFolder::new("d1", "d1", ""));
    let c1 = s.project.boards[0].folders[0].child_board_id.clone();
    s.create_folder(&c1, CanvasFolder::new("d2", "d2", ""));
    let c2 = s
        .project
        .boards
        .iter()
        .find(|b| b.id == c1)
        .unwrap()
        .folders[0]
        .child_board_id
        .clone();
    (s, deux, trois, c1, c2)
}

fn ids(s: &Store) -> Vec<String> {
    s.project.boards.iter().map(|b| b.id.clone()).collect()
}

fn portail(s: &mut Store, sur: &str, id: &str, vers: &str) {
    let mut a = Annotation::arrow(id, 0.0, 0.0, 1.0, 1.0);
    if let Annotation::Arrow {
        target_board_id, ..
    } = &mut a
    {
        *target_board_id = Some(vers.to_string());
    }
    let b = s.project.boards.iter_mut().find(|b| b.id == sur).unwrap();
    b.annotations.push(a);
}

fn cible(s: &Store, sur: &str, id: &str) -> Option<String> {
    let b = s.project.boards.iter().find(|b| b.id == sur).unwrap();
    b.annotations.iter().find_map(|a| match a {
        Annotation::Arrow {
            id: i,
            target_board_id,
            ..
        } if i == id => Some(target_board_id.clone()),
        _ => None,
    })?
}

#[test]
fn test_les_onglets_sont_les_racines_et_l_actif_porte_ses_dossiers() {
    let (mut s, deux, trois, c1, c2) = magasin();
    assert_eq!(racines(&s.project.boards), ["main", &deux, &trois]);
    let actif = |s: &Store| -> Vec<(String, bool)> {
        s.onglets().map(|(i, _, a)| (i.to_string(), a)).collect()
    };
    for (courant, voulu) in [
        ("main", "main"),
        (&c1, "main"),
        (&c2, "main"),
        (&deux, deux.as_str()),
    ] {
        s.project.active_board_id = courant.to_string();
        let v = actif(&s);
        assert_eq!(v.len(), 3);
        for (id, a) in v {
            assert_eq!(a, id == voulu, "actif {courant} : {id}");
        }
    }
}

#[test]
fn test_on_atteint_ce_que_les_dossiers_contiennent_sans_tourner_en_rond() {
    let (s, deux, _, c1, c2) = magasin();
    let v = atteints(&s.project.boards, &["main".to_string()]);
    let mut v: Vec<String> = v.into_iter().collect();
    v.sort();
    let mut voulu = vec!["main".to_string(), c1.clone(), c2];
    voulu.sort();
    assert_eq!(v, voulu);
    assert!(!v.contains(&deux));
    // Un dossier qui se contient lui-même : le parcours s'arrête.
    let mut boucle = s.project.boards.clone();
    let b = boucle.iter_mut().find(|b| b.id == c1).unwrap();
    let mut f = CanvasFolder::new("tour", "tour", "");
    f.child_board_id = c1.clone();
    b.folders.push(f);
    let v = atteints(&boucle, &["main".to_string()]);
    assert_eq!(v.len(), 3);
}

#[test]
fn test_ranger_un_onglet_avant_un_autre_ou_au_bout_et_l_annuler() {
    let (mut s, deux, trois, c1, _) = magasin();
    let depart = ids(&s);
    let racine = |s: &Store| -> Vec<String> { racines(&s.project.boards) };
    s.try_move_board(&trois, Some("main")).unwrap();
    assert_eq!(racine(&s), [trois.as_str(), "main", deux.as_str()]);
    s.try_move_board("main", None).unwrap();
    assert_eq!(racine(&s), [trois.as_str(), deux.as_str(), "main"]);
    s.try_move_board("main", Some(&deux)).unwrap();
    assert_eq!(racine(&s), [trois.as_str(), "main", deux.as_str()]);
    // Le contenu des dossiers garde sa place relative : tout est toujours là.
    assert_eq!(ids(&s).len(), depart.len());
    // Ranger à sa place ne change rien et ne laisse aucun geste.
    let profondeur = s.undo_depth();
    s.try_move_board("main", Some(&deux)).unwrap();
    assert_eq!(s.undo_depth(), profondeur);
    assert!(s.undo());
    assert_eq!(racine(&s), [trois.as_str(), deux.as_str(), "main"]);
    // Un tableau qui n'est pas un onglet, ou inconnu, se refuse.
    assert!(matches!(
        s.try_move_board(&c1, None),
        Err(CoreError::BoardNotFound(_))
    ));
    assert!(matches!(
        s.try_move_board("main", Some(&c1)),
        Err(CoreError::BoardNotFound(_))
    ));
    assert!(matches!(
        s.try_move_board("zzz", None),
        Err(CoreError::BoardNotFound(_))
    ));
}

#[test]
fn test_chaque_refus_de_suppression_dit_son_nom() {
    let (mut s, _, _, c1, _) = magasin();
    let e = s.try_remove_board(&c1).unwrap_err();
    assert!(format!("{e:?}").contains("contenu d'un dossier"), "{e:?}");
    assert!(matches!(
        s.try_remove_board("zzz"),
        Err(CoreError::BoardNotFound(_))
    ));
    let mut seul = Store::new("seul");
    let e = seul.try_remove_board("main").unwrap_err();
    assert!(format!("{e:?}").contains("dernier tableau"), "{e:?}");
    assert_eq!(seul.project.boards.len(), 1);
}

#[test]
fn test_l_onglet_actif_parti_passe_a_celui_de_gauche() {
    for (a_retirer, actif, apres) in [
        ("deux", "deux", "main"),
        ("trois", "trois", "deux"),
        ("main", "main", "deux"),
        ("deux", "main", "main"),
        ("deux", "trois", "trois"),
    ] {
        let (mut s, deux, trois, _, _) = magasin();
        let nom = |n: &str| match n {
            "deux" => deux.clone(),
            "trois" => trois.clone(),
            n => n.to_string(),
        };
        s.project.active_board_id = nom(actif);
        s.try_remove_board(&nom(a_retirer)).unwrap();
        assert_eq!(s.project.active_board_id, nom(apres), "{a_retirer}/{actif}");
        assert!(s.undo());
        assert_eq!(s.project.active_board_id, nom(actif));
    }
}

#[test]
fn test_supprimer_un_onglet_emporte_ses_dossiers_et_neutralise_les_portails() {
    let (mut s, deux, trois, c1, c2) = magasin();
    portail(&mut s, &deux, "vers-c1", &c1);
    portail(&mut s, &deux, "vers-c2", &c2);
    portail(&mut s, &deux, "vers-trois", &trois);
    portail(&mut s, &c1, "dans-c1", &c2);
    let avant = ids(&s);
    s.try_remove_board("main").unwrap();
    assert_eq!(ids(&s), [deux.clone(), trois.clone()]);
    assert_eq!(cible(&s, &deux, "vers-c1"), None);
    assert_eq!(cible(&s, &deux, "vers-c2"), None);
    assert_eq!(cible(&s, &deux, "vers-trois"), Some(trois.clone()));
    // Un seul geste : tout revient, flèches comprises.
    assert!(s.undo());
    assert_eq!(ids(&s), avant);
    assert_eq!(cible(&s, &deux, "vers-c1"), Some(c1.clone()));
    assert_eq!(cible(&s, &deux, "vers-c2"), Some(c2.clone()));
    assert_eq!(cible(&s, &c1, "dans-c1"), Some(c2));
}
