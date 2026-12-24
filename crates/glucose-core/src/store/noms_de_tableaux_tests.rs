//! **Le nom d'un tableau dit où il est**, quel que soit le chemin qui l'y a mis ; et ce qui est d'ici ne part pas.

use super::*;
use crate::curtain_model::{create_curtain, CurtainOwner};
use crate::store::journal::partage::{EditionPartagee, GestePartage};
use crate::store::journal::{Main, Slot};
use crate::store::{Arrivee, Envoi, Reponses};
use crate::types::CanvasFolder;

fn alice() -> CurtainOwner {
    CurtainOwner {
        id: "Alice".into(),
        name: "Alice".into(),
        color: "#ff0000".into(),
    }
}

/// Un document d'avant les noms : le rideau personnel d'Alice s'appelle « board-9 », il ouvre « board-12 ».
fn d_avant() -> Project {
    let mut p = Project::new("p");
    let mut m = Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0);
    if let Annotation::Membrane { curtains, .. } = &mut m {
        let mut c = create_curtain("curtain-8", alice(), 0);
        c.board_id = Some("board-9".into());
        curtains.push(c);
    }
    p.boards[0].annotations.push(m);
    let mut rideau = Board::new("board-9", "Rideau");
    let secret = |id: &str| Annotation::text(id, 0.0, 0.0, "à moi seule");
    rideau.annotations.push(secret("secret-1"));
    rideau
        .folders
        .push(CanvasFolder::new("folder-11", "à moi seule", "board-12"));
    let mut dedans = Board::new("board-12", "à moi seule");
    dedans.annotations.push(secret("secret-2"));
    p.boards.extend([rideau, dedans]);
    p
}

fn chez_alice(p: Project) -> Store {
    let mut s = Store::new("x");
    s.load_project(p);
    s.proprietaire = Some("Alice".into());
    s
}

/// Alice partage un canevas où il n'y a rien d'elle ; la base est partie.
fn dans_une_salle() -> Store {
    let mut s = chez_alice(Project::new("p"));
    assert!(s.partager_ce_canevas("a7"));
    s.prendre_les_sortants();
    s
}

/// Tout ce qui part de ce que `s` vient de faire.
fn parti(s: &mut Store) -> String {
    s.partager_les_gestes();
    format!("{:?}", s.prendre_les_sortants())
}

fn noms(s: &Store) -> Vec<String> {
    s.project.boards.iter().map(|b| b.id.clone()).collect()
}

fn mots(s: &Store, tableau: &str) -> usize {
    let b = s.project.boards.iter().find(|b| b.id == tableau);
    b.map_or(0, |b| b.annotations.len())
}

/// **Partager un document d'avant** : le rideau et ce qu'il ouvre prennent un nom d'ici, où l'ancien se lit ; rien n'en part.
#[test]
fn nom_536_a_l_entree_un_rideau_d_avant_prend_un_nom_d_ici() {
    let mut s = chez_alice(d_avant());
    s.project.active_board_id = "board-9".into();
    assert!(s.partager_ce_canevas("a7"));
    let la = noms(&s);
    assert_eq!(la.len(), 3);
    assert!(la[1].starts_with("ici-board-9~"), "{la:?}");
    assert_eq!(la[2], format!("{}/board-12", la[1]));
    assert_eq!((mots(&s, &la[1]), mots(&s, &la[2])), (1, 1));
    assert_eq!(s.rideaux_de("m")[0].board_id.as_deref(), Some(&*la[1]));
    assert_eq!(s.project.active_board_id, la[1], "on le regarde encore");
    let dit = parti(&mut s);
    assert!(
        !dit.contains("à moi seule") && !dit.contains("ici-"),
        "{dit}"
    );
    assert!(!dit.contains("board-9"), "{dit}");
}

/// **Ce qui naît dans un rideau personnel porte son nom**, à tous les étages.
#[test]
fn nom_536_un_dossier_du_rideau_dit_son_rideau() {
    let mut s = dans_une_salle();
    s.add_annotation("main", Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    parti(&mut s);
    let t = s.creer_un_rideau("m", alice(), 1).unwrap();
    assert!(est_d_ici(&t));
    s.create_folder(&t, CanvasFolder::new("d", "à moi seule", ""));
    let un = noms(&s).pop().unwrap();
    s.create_folder_with_content(&un, CanvasFolder::new("e", "à moi seule", ""), Vec::new());
    let deux = noms(&s).pop().unwrap();
    for nom in [&un, &deux] {
        assert!(nom.starts_with(&format!("{t}/")), "{nom}");
    }
    let dit = parti(&mut s);
    assert!(
        !dit.contains("à moi seule") && !dit.contains("ici-"),
        "{dit}"
    );
}

/// **La Time Machine rend un vieux nom** (fiche 536 § 12, C) : l'état d'avant la règle, restauré dans la salle, ne part pas.
#[test]
fn nom_536_un_etat_restaure_d_avant_ne_part_pas() {
    let mut s = dans_une_salle();
    let passe = d_avant();
    let t = difference(&s.project, &passe).expect("une différence");
    assert!(s.appliquer_comme_un_geste(t));
    let la = noms(&s);
    assert!(!la.contains(&"board-9".to_string()), "{la:?}");
    assert_eq!(la.iter().filter(|n| est_d_ici(n)).count(), 2, "{la:?}");
    let dit = parti(&mut s);
    assert!(
        !dit.contains("à moi seule") && !dit.contains("ici-"),
        "{dit}"
    );
    assert!(
        !dit.contains("board-9"),
        "il n'a jamais porté ce nom ici : {dit}"
    );
    assert!(s.undo(), "et Ctrl+Z défait tout ensemble");
    assert_eq!(noms(&s), ["main"]);
    let dit = parti(&mut s);
    assert!(
        !dit.contains("à moi seule") && !dit.contains("ici-"),
        "{dit}"
    );
}

/// **Ajouter un document apporte ses rideaux personnels** (fiche 536 § 12, D), de quiconque : ils restent ici.
#[test]
fn nom_536_un_document_ajoute_ne_montre_pas_ses_rideaux() {
    for moi in ["Alice", "Bob"] {
        let mut s = dans_une_salle();
        s.proprietaire = Some(moi.into());
        s.importer_un_document(d_avant(), "ajouté", &Reponses::default(), |_| {})
            .unwrap();
        assert_eq!(noms(&s).iter().filter(|n| est_d_ici(n)).count(), 2);
        let dit = parti(&mut s);
        assert!(dit.contains("ajouté"), "le reste part : {dit}");
        assert!(
            !dit.contains("à moi seule") && !dit.contains("ici-"),
            "{moi} : {dit}"
        );
        assert!(!dit.contains("Alice"), "ni sa fiche : {dit}");
    }
}

/// **Un dossier sorti du rideau est à tous** : il change de nom, et part en entier.
#[test]
fn nom_536_ce_qui_sort_d_un_rideau_part() {
    let mut s = chez_alice(d_avant());
    assert!(s.partager_ce_canevas("a7"));
    parti(&mut s);
    let rideau = noms(&s)[1].clone();
    let b = s
        .project
        .boards
        .iter()
        .position(|b| b.id == rideau)
        .unwrap();
    let dossier = s.project.boards[b].folders.remove(0);
    s.project.boards[0].folders.push(dossier.clone());
    s.record_as_one_gesture(vec![
        Edit::Folder {
            board: rideau.clone(),
            slot: Slot::removed(0, dossier.clone()),
        },
        Edit::Folder {
            board: "main".into(),
            slot: Slot::inserted(0, dossier),
        },
    ]);
    let ouvre = s.project.boards[0].folders[0].child_board_id.clone();
    assert!(!est_d_ici(&ouvre), "{ouvre}");
    assert_eq!(mots(&s, &ouvre), 1, "avec ce qu'il contient");
    let dit = parti(&mut s);
    assert!(
        dit.contains("secret-2") && !dit.contains("secret-1"),
        "{dit}"
    );
    assert!(!dit.contains("ici-"), "{dit}");
}

/// **Un tableau d'ici que plus rien n'ouvre reste d'ici** : ni l'écrire, ni le retirer, ni ranger les onglets n'en dit rien.
#[test]
fn nom_536_un_rideau_sans_porte_ne_part_pas() {
    let mut s = dans_une_salle();
    let seul = Board::new("ici-a7-90", "à moi seule");
    s.project.boards.push(seul.clone());
    s.record_edit(Edit::Board {
        slot: Slot::inserted(1, seul),
    });
    s.add_annotation("ici-a7-90", Annotation::text("t", 0.0, 0.0, "à moi seule"));
    s.add_board("à tous");
    let dit = parti(&mut s);
    assert!(dit.contains("à tous"));
    assert!(
        !dit.contains("à moi seule") && !dit.contains("ici-"),
        "{dit}"
    );
    s.try_remove_board("ici-a7-90").unwrap();
    let dit = parti(&mut s);
    assert!(
        !dit.contains("à moi seule") && !dit.contains("ici-"),
        "{dit}"
    );
}

/// **Un tableau à tous peut nommer un tableau d'ici** : le portail d'une flèche part sans dire où il mène ; un dossier, pas.
#[test]
fn nom_536_ce_qui_nomme_un_tableau_d_ici_n_en_dit_rien() {
    let mut s = dans_une_salle();
    let mut fleche = Annotation::arrow("portail", 0.0, 0.0, 9.0, 9.0);
    if let Annotation::Arrow {
        target_board_id, ..
    } = &mut fleche
    {
        *target_board_id = Some("ici-a7-90".into());
    }
    s.add_annotation("main", fleche.clone());
    let dit = parti(&mut s);
    assert!(dit.contains("portail") && !dit.contains("ici-"), "{dit}");
    let dossier = CanvasFolder::new("d", "à moi seule", "ici-a7-90");
    s.project.boards[0].folders.push(dossier.clone());
    s.record_edit(Edit::Folder {
        board: "main".into(),
        slot: Slot::inserted(0, dossier.clone()),
    });
    let mut entier = Board::new("board-a7-91", "à tous");
    entier.annotations.push(fleche);
    entier.folders.push(dossier);
    s.project.boards.push(entier.clone());
    s.record_edit(Edit::Board {
        slot: Slot::inserted(1, entier),
    });
    let dit = parti(&mut s);
    assert!(dit.contains("à tous"), "{dit}");
    assert!(
        !dit.contains("à moi seule") && !dit.contains("ici-"),
        "{dit}"
    );
    // La base d'un autre partage, de même.
    s.quitter_le_partage();
    assert!(s.partager_ce_canevas("b8"));
    let base = parti(&mut s);
    assert!(base.contains("portail"));
    assert!(
        !base.contains("à moi seule") && !base.contains("ici-"),
        "{base}"
    );
}

/// **Une lettre qui nomme un tableau d'ici ne touche aucun des miens, et n'en fait naître aucun.**
#[test]
fn nom_536_une_lettre_recue_ne_touche_pas_un_nom_d_ici() {
    let mut s = chez_alice(d_avant());
    assert!(s.partager_ce_canevas("a7"));
    parti(&mut s);
    s.appliquer_les_arrivees();
    // Sans sa porte : le nom, seul, doit suffire.
    s.project.boards[0].annotations.clear();
    let avant = s.project.boards.clone();
    let mien = avant[1].id.clone();
    let mot = Annotation::text("intrus", 0.0, 0.0, "x");
    let mut portail = Annotation::membrane("m2", 0.0, 0.0, 9.0, 9.0);
    if let Annotation::Membrane { curtains, .. } = &mut portail {
        let mut c = create_curtain("c", alice(), 0);
        c.board_id = Some(mien.clone());
        curtains.push(c);
    }
    let editions = vec![
        Edit::Annotation {
            board: mien.clone(),
            slot: Slot::inserted(0, mot),
        },
        Edit::Board {
            slot: Slot::removed(1, avant[1].clone()),
        },
        Edit::Board {
            slot: Slot::inserted(1, Board::new("ici-intrus", "x")),
        },
        Edit::Folder {
            board: "main".into(),
            slot: Slot::inserted(0, CanvasFolder::new("d", "x", mien)),
        },
        Edit::Annotation {
            board: "main".into(),
            slot: Slot::inserted(0, portail),
        },
    ];
    s.recevoir(Arrivee {
        n: 9,
        id: "k3-1".into(),
        main: Main::Humain,
        geste: GestePartage {
            editions: editions.into_iter().map(EditionPartagee::Telle).collect(),
        },
    });
    s.appliquer_les_arrivees();
    assert_eq!(s.project.boards[1..], avant[1..], "les miens");
    assert!(s.project.boards[0].folders.is_empty());
    assert!(
        s.rideaux_de("m2").is_empty(),
        "la membrane vient sans la fiche"
    );
    assert!(s.project.boards[0].annotation("m2").is_some());
}

/// **Un retrait part sans ce qu'il retire**, et l'attente sait encore le rendre : refusé par la salle, le tableau revient entier.
#[test]
fn nom_536_un_tableau_retire_part_sans_son_contenu() {
    let mut s = dans_une_salle();
    let t = s.add_board("à tous");
    s.add_annotation(&t, Annotation::text("mot", 0.0, 0.0, "un mot de tous"));
    parti(&mut s);
    s.try_remove_board(&t).unwrap();
    let dit = parti(&mut s);
    assert!(dit.contains(&t) && !dit.contains("un mot de tous"), "{dit}");
    assert!(s.undo(), "Ctrl+Z le rend, à tous aussi");
    assert_eq!(mots(&s, &t), 1);
    assert!(parti(&mut s).contains("un mot de tous"));
}

/// **Le compteur relit chaque nom** : rouvert, un document ne redonne pas un numéro déjà pris.
#[test]
fn nom_536_le_compteur_relit_un_nom_d_ici() {
    for nom in ["ici-40", "ici-board-9~40", "ici-9/40", "ici-a7-9/a7-40"] {
        let mut p = Project::new("p");
        p.boards.push(Board::new(nom, "x"));
        let mut s = chez_alice(p);
        assert_eq!(s.generate_id("board"), "board-41", "{nom}");
    }
}

/// Une base d'avant ne part que si la fiche et le nom sont d'accord : l'un des deux suffit à retenir.
#[test]
fn nom_536_la_fiche_reste_un_second_verrou() {
    let mut s = dans_une_salle();
    // Mis là sans un geste : aucun nom n'a pu changer.
    let avant = d_avant();
    s.project.boards[0].annotations = avant.boards[0].annotations.clone();
    s.project.boards.extend(avant.boards[1..].iter().cloned());
    s.add_annotation("board-12", Annotation::text("t", 0.0, 0.0, "à moi seule"));
    let sortants = {
        s.partager_les_gestes();
        s.prendre_les_sortants()
    };
    let gestes = (sortants.iter()).filter(|s| matches!(s.envoi, Envoi::Geste(_)));
    assert_eq!(gestes.count(), 0, "{sortants:?}");
}
