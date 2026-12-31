//! Les gardes du partage que le singe disait aveugles (cargo-mutants) : ce que chaque sorte
//! d'édition fait chez celui qui la reçoit, et ce que le partage compte.

use super::retour_tests::ecart::refuser;
use super::tests::{depart, Salle};
use super::*;
use crate::store::journal::partage::{
    emporter_les_fleches_orphelines, EditionPartagee, GestePartage, Rencontre,
};
use crate::store::journal::{Edit, Slot, Transaction, Whole};
use crate::types::{
    Annotation, BoardImage, BoardZone, CanvasFolder, Domain, Grille, Preset, Project, Storyboard,
    StoryboardPanel,
};

fn photo(id: &str) -> BoardImage {
    BoardImage::new(id, 0.0, 0.0, 10.0, 10.0)
}

fn mk_arrow(id: &str, source_id: Option<&str>, target_id: Option<&str>) -> Annotation {
    Annotation::Arrow {
        id: id.to_string(),
        x: 0.0,
        y: 0.0,
        x2: 100.0,
        y2: 0.0,
        text: None,
        font_size: None,
        color: None,
        arrow_type: None,
        arrow_bidirectional: false,
        predicate: None,
        stroke_width: None,
        waypoints: Vec::new(),
        source_id: source_id.map(|s| s.to_string()),
        target_id: target_id.map(|t| t.to_string()),
        source_block_id: None,
        target_block_id: None,
        source_text_sel: None,
        target_text_sel: None,
        long_text: None,
        target_board_id: None,
        membrane_id: None,
        domains: Vec::new(),
        mirror_of: None,
        temporal_anchor: None,
        reserve: Default::default(),
    }
}

fn appliquer(edits: Vec<Edit>, projet: &mut Project) -> Vec<Rencontre> {
    let editions = edits.into_iter().map(EditionPartagee::Telle).collect();
    GestePartage { editions }.appliquer(projet).rencontres
}

/// **Chaque sorte d'édition arrive chez l'autre** : domaine, préréglage, nom du document, case et
/// storyboard, zones d'un tableau. L'onglet regardé, lui, reste à soi et ne dit rien.
#[test]
fn client_1_chaque_sorte_d_edition_s_applique_chez_l_autre() {
    let mut p = Project::new("avant");
    let tableau = p.boards[0].id.clone();
    let domaine = Domain {
        id: "d1".into(),
        name: "Eau".into(),
        color: "#60a5fa".into(),
        icon: String::new(),
        defini_a: 0,
    };
    let preset = Preset {
        id: "pr".into(),
        name: "P".into(),
        description: String::new(),
        slots: Vec::new(),
        is_builtin: false,
        created_at: 0,
    };
    let case = StoryboardPanel::new("c1", "s1", 0, (0.0, 0.0), (10.0, 10.0));
    let planches = Storyboard::neuf("s1", Grille::default());
    let zones = vec![BoardZone::new("z", 0.0, 0.0, 1.0, 1.0)];
    let rencontres = appliquer(
        vec![
            Edit::Domain {
                slot: Slot::inserted(0, domaine),
            },
            Edit::Preset {
                slot: Slot::inserted(p.presets.len(), preset),
            },
            Edit::ProjectName {
                whole: Whole::new("avant".to_string(), "après".to_string()),
            },
            Edit::Panel {
                board: tableau.clone(),
                slot: Slot::inserted(0, case),
            },
            Edit::Storyboard {
                board: tableau.clone(),
                slot: Slot::inserted(0, planches),
            },
            Edit::Zones {
                board: tableau.clone(),
                whole: Whole::new(Vec::new(), zones.clone()),
            },
            Edit::ActiveBoard {
                whole: Whole::new(tableau.clone(), "ailleurs".to_string()),
            },
        ],
        &mut p,
    );
    assert_eq!(rencontres, Vec::new());
    assert_eq!(p.domains.len(), 1);
    assert!(p.presets.iter().any(|x| x.id == "pr"));
    assert_eq!(p.name, "après");
    assert_eq!(p.boards[0].panels.len(), 1);
    assert_eq!(p.boards[0].storyboards.len(), 1);
    assert_eq!(p.boards[0].zones, zones);
    assert_eq!(p.active_board_id, tableau);
}

/// **Posé deux fois sous le même nom** : identique, rien à dire ; différent, le conflit se dit.
#[test]
fn client_1_le_meme_nom_pose_deux_fois_ne_dit_un_conflit_que_s_il_differe() {
    let mut p = Project::new("x");
    let board = p.boards[0].id.clone();
    let pose = |i: BoardImage| {
        vec![Edit::Image {
            board: board.clone(),
            slot: Slot::inserted(0, i),
        }]
    };
    assert!(appliquer(pose(photo("a")), &mut p).is_empty());
    assert!(appliquer(pose(photo("a")), &mut p).is_empty());
    let mut autre = photo("a");
    autre.x = 50.0;
    assert_eq!(
        appliquer(pose(autre), &mut p),
        [Rencontre::Conflit("a".into(), vec!["le tout"])]
    );
}

/// **Un tableau qu'un geste pose apporte ses photos**, dont les octets doivent partir avec lui.
#[test]
fn b1_un_tableau_pose_nomme_ses_photos() {
    let mut t = Project::new("x").boards[0].clone();
    t.id = "neuf".into();
    t.images = vec![photo("a"), photo("b")];
    let geste = GestePartage {
        editions: vec![EditionPartagee::Telle(Edit::Board {
            slot: Slot::inserted(1, t),
        })],
    };
    let noms: Vec<&str> = geste
        .images_posees()
        .iter()
        .map(|i| i.id.as_str())
        .collect();
    assert_eq!(noms, ["a", "b"]);
}

/// **Retirer un dossier ou un tableau emporte la flèche qui le visait** ; un changement qui ne
/// retire rien et ne pose pas de flèche ne balaie rien, une flèche posée si.
#[test]
fn bulle_32_les_fleches_orphelines_partent_quand_il_le_faut() {
    let orpheline = || {
        let mut p = Project::new("x");
        p.boards[0].annotations = vec![mk_arrow("f", None, Some("parti"))];
        p
    };
    let board = orpheline().boards[0].id.clone();
    let balaie = |edit: Edit| {
        let mut p = orpheline();
        let mut t = Transaction { edits: vec![edit] };
        emporter_les_fleches_orphelines(&mut p, &mut t);
        p.boards[0].annotations.is_empty()
    };
    let mut retire = Project::new("x").boards[0].clone();
    retire.id = "autre".into();
    assert!(balaie(Edit::Folder {
        board: board.clone(),
        slot: Slot::removed(0, CanvasFolder::new("d", "d", "")),
    }));
    assert!(balaie(Edit::Board {
        slot: Slot::removed(1, retire),
    }));
    assert!(balaie(Edit::Annotation {
        board: board.clone(),
        slot: Slot::inserted(0, mk_arrow("g", None, Some("parti"))),
    }));
    let note = mk_arrow("g", None, Some("parti"));
    assert!(!balaie(Edit::Annotation {
        board: board.clone(),
        slot: Slot::changed(0, note.clone(), note),
    }));
    let texte = Annotation::Sticky {
        id: "s".into(),
        x: 0.0,
        y: 0.0,
        width: None,
        height: None,
        text: String::new(),
        font_size: None,
        color: None,
        bg_color: None,
        cursor_pos: None,
        operator: None,
        source_file: None,
        membrane_id: None,
        domains: Vec::new(),
        mirror_of: None,
        temporal_anchor: None,
        reserve: Default::default(),
    };
    assert!(!balaie(Edit::Annotation {
        board,
        slot: Slot::inserted(0, texte),
    }));
}

/// **Ce qui attend son numéro se compte**, jusqu'à ce que la salle le rende.
#[test]
fn client_1_mes_gestes_en_attente_se_comptent() {
    let (mut salle, mut alice, _) = depart();
    let attente = |s: &Store| s.partage.as_ref().map(Participation::en_attente);
    assert_eq!(attente(&alice), Some(0));
    alice.add_image("main", photo("n"));
    salle.poster(&mut alice);
    assert_eq!(attente(&alice), Some(1));
    salle.livrer(&mut alice);
    assert_eq!(attente(&alice), Some(0));
}

/// **Une participation mise de côté se reprend** (le retour de la Time Machine) : ce qu'on fait
/// ensuite repart vers la salle.
#[test]
fn revenir_une_participation_mise_de_cote_se_reprend() {
    let (mut salle, mut alice, mut bob) = depart();
    let mise_de_cote = alice.partage.take().unwrap();
    alice.participant = None;
    let projet = alice.project.clone();
    alice.load_project(projet);
    alice.reprendre_le_partage(mise_de_cote);
    assert_eq!(alice.participant.as_deref(), Some("a7"));
    alice.add_image("main", photo("n"));
    salle.poster(&mut alice);
    salle.livrer(&mut bob);
    assert!(bob.project.boards[0].images.iter().any(|i| i.id == "n"));
}

/// **Le filet du lecteur** : un geste qui aurait échappé au refus du journal se défait, ne part
/// pas, et chacun se compte.
#[test]
fn lecteur_1_ce_qui_echappe_au_refus_se_defait_et_se_compte() {
    let (_, mut alice, _) = depart();
    let avant = alice.project.boards[0].images.len();
    for k in 1..=2 {
        alice.add_image("main", photo(&format!("n{k}")));
        alice.partage.as_mut().unwrap().ecrivain = false;
        let version = alice.version;
        alice.partager_les_gestes();
        assert!(alice.version > version, "l'écran doit le voir");
        assert!(alice.prendre_les_sortants().is_empty());
        assert_eq!(alice.project.boards[0].images.len(), avant);
        assert_eq!(alice.partage.as_ref().unwrap().defaits_au_lecteur, k);
        super::tests::de_la_salle(&mut alice);
        alice.partage.as_mut().unwrap().ecrivain = true;
    }
}

/// **Le filet du lecteur** (CLIENT-1) : un geste posé pendant qu'on écrivait, que la salle refuse
/// avant qu'il parte (« ce code ne fait que lire »), ne part pas — il se défait ici, et se compte.
#[test]
fn client_1_un_geste_d_avant_le_refus_ne_part_pas() {
    let (salle, mut alice, _bob) = depart();
    alice.add_image("main", photo("z"));
    let revenu = refuser(&salle, &mut alice);
    alice.partager_les_gestes();
    assert!(alice.prendre_les_sortants().is_empty());
    assert_eq!(super::tests::x_de(&alice, "z"), None);
    assert_eq!(revenu.ecarts, ["z"]);
}

/// **Un mot qu'un autre fait disparaître reste dans la Time Machine d'ici** (🐞 282) : le tableau où il vit part par une
/// lettre de Bob ; l'histoire d'Alice garde de quoi le rendre.
#[test]
fn retire_282_le_mot_reste_dans_l_histoire_d_ici() {
    let (mut salle, mut alice, mut bob) = depart();
    let main = alice.project.boards[0].id.clone();
    let t = alice.add_board("onglet");
    alice.add_annotation(&t, Annotation::text("mot", 0.0, 0.0, "un mot d'Alice"));
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    alice.journal.prendre_les_ecrits();
    let avant = alice.project.clone();
    bob.try_remove_board(&t).expect("un onglet");
    salle.poster(&mut bob);
    salle.livrer(&mut alice);
    assert!(!alice.project.boards.iter().any(|b| b.id == t), "aveugle");
    let mut p = alice.project.clone();
    for geste in alice.journal.prendre_les_ecrits().into_iter().rev() {
        assert!(geste.inverse().apply(&mut p));
    }
    let b = p.boards.iter().find(|b| b.id == t).expect("le tableau");
    assert!(b.annotation("mot").is_some(), "son mot");
    assert_eq!(
        (p.boards.len(), &p.boards[0].id),
        (avant.boards.len(), &main)
    );
}

/// **Restaurer un état ne dit que l'avant et l'après** (🐞 283) : ce qu'on a écrit puis effacé avant de partager n'est
/// dans aucune lettre, ni la photo posée puis retirée ; et `Ctrl+Z` rend ce qui était là.
#[test]
fn restaurer_283_la_lettre_ne_dit_pas_le_chemin() {
    let mut alice = Store::new("x");
    alice.add_annotation("main", Annotation::text("e", 0.0, 0.0, "efface-avant"));
    alice.add_image("main", BoardImage::new("photo-retiree", 0.0, 0.0, 9.0, 9.0));
    alice.add_annotation("main", Annotation::text("r", 0.0, 90.0, "brouillon"));
    for mot in ["mot-de-passe", "la version finale"] {
        alice.update_annotation("main", "r", |a| {
            *a = Annotation::text("r", 0.0, 90.0, mot);
        });
    }
    alice.remove_annotations("main", &["e"]);
    alice.remove_images("main", &["photo-retiree"]);
    let mut faits = alice.journal.prendre_les_ecrits();
    assert!(alice.partager_ce_canevas("a7"));
    let mut salle = Salle::default();
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    let mut bob = salle.rejoindre("k3", true);
    alice.add_annotation("main", Annotation::text("n", 0.0, 180.0, "écrit ensemble"));
    salle.poster(&mut alice);
    faits.extend(alice.journal.prendre_les_ecrits());
    let avant = alice.project.clone();
    // Jusqu'au tout début : chaque geste retourné, du plus récent au plus ancien.
    let mut retour = crate::store::journal::Transaction::default();
    for t in faits.into_iter().rev() {
        retour.edits.extend(t.inverse().edits);
    }
    assert!(format!("{retour:?}").contains("efface-avant"), "aveugle");
    assert!(alice.appliquer_comme_un_geste(retour));
    assert!(alice.project.boards[0].annotations.is_empty());
    salle.poster(&mut alice);
    let parti = format!("{:?}", salle.lettres);
    for mot in ["efface-avant", "photo-retiree", "mot-de-passe", "brouillon"] {
        assert!(!parti.contains(mot), "{mot} est parti");
    }
    salle.livrer(&mut bob);
    assert_eq!(bob.project.boards, alice.project.boards);
    assert!(alice.undo());
    assert_eq!(alice.project, avant, "Ctrl+Z rend l'état d'avant");
}
