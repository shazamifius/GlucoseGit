//! FONDRE-1 : ce qu'un geste publie est la composée exacte de ce qu'il a écrit, et rien de plus.

use super::super::edit::{Bouts, Edit};
use super::super::{Journal, Slot, Transaction, Whole};
use crate::types::{
    Annotation, BoardImage, CanvasFolder, Domain, Grille, Preset, Project, Storyboard,
    StoryboardPanel,
};

fn image(id: &str, x: f64) -> BoardImage {
    BoardImage::new(id, x, 0.0, 100.0, 100.0)
}

fn change(index: usize, avant: f64, apres: f64) -> Edit {
    Edit::Image {
        board: "main".into(),
        slot: Slot::changed(index, image("i", avant), image("i", apres)),
    }
}

fn fondre(edits: Vec<Edit>) -> Vec<Edit> {
    let mut tx = Transaction { edits };
    tx.fondre();
    tx.edits
}

/// **Cent changements de la même case n'en font qu'un** : l'avant du premier, l'après du
/// dernier — le redimensionnement d'une carte pendant cinq secondes.
#[test]
fn test_fondre_1_cent_changements_d_une_case_n_en_font_qu_un() {
    let edits = (0..100)
        .map(|k| change(3, f64::from(k) * 0.1, f64::from(k + 1) * 0.1))
        .collect();
    assert_eq!(fondre(edits), vec![change(3, 0.0, 100.0 * 0.1)]);
}

/// **Insérer, changer, puis retirer la même case ne laisse rien** ; retirer puis insérer à la
/// même place est un changement.
#[test]
fn test_fondre_1_ce_qui_ne_change_rien_disparait() {
    let i = |x| Some(Box::new(image("i", x)));
    let slot = |avant, apres| Edit::Image {
        board: "main".into(),
        slot: Slot {
            index: 2,
            before: avant,
            after: apres,
        },
    };
    assert!(fondre(vec![
        slot(None, i(1.0)),
        slot(i(1.0), i(2.0)),
        slot(i(2.0), None)
    ])
    .is_empty());
    assert_eq!(
        fondre(vec![slot(i(1.0), None), slot(None, i(5.0))]),
        vec![slot(i(1.0), i(5.0))]
    );
}

/// **Seules se fondent des éditions qui se suivent** : la seconde part de là où la première
/// arrive, et rien ne les sépare qu'un changement sur place d'une autre case (FONDRE-145).
#[test]
fn test_fondre_1_seules_des_voisines_qui_se_suivent_se_fondent() {
    let entrelacees = vec![
        change(1, 0.0, 1.0),
        change(2, 0.0, 1.0),
        change(1, 1.0, 2.0),
    ];
    assert_eq!(
        fondre(entrelacees),
        vec![change(1, 0.0, 2.0), change(2, 0.0, 1.0)]
    );
    let decousues = vec![change(1, 0.0, 1.0), change(1, 7.0, 8.0)];
    assert_eq!(fondre(decousues.clone()), decousues);
    // Deux cases différentes, dont les valeurs s'enchaînent pourtant : rien ne se fond.
    let deux_cases = vec![change(1, 0.0, 1.0), change(2, 1.0, 2.0)];
    assert_eq!(fondre(deux_cases.clone()), deux_cases);
    let tableaux = vec![
        change(1, 0.0, 1.0),
        Edit::Image {
            board: "autre".into(),
            slot: Slot::changed(1, image("i", 1.0), image("i", 2.0)),
        },
    ];
    assert_eq!(fondre(tableaux.clone()), tableaux);
}

/// **Une translation ne se fond jamais** : elle porte un pas, et additionner des pas ne redonne
/// pas la position qu'ils ont laissée (GLISSER-1 s'en charge).
#[test]
fn test_fondre_1_une_translation_ne_se_fond_pas() {
    let pas = |d| Edit::Translation {
        board: "main".into(),
        delta: (d, 0.0),
        images: vec![0],
        annotations: vec![],
        folders: vec![],
        bouts: vec![(
            0,
            Bouts {
                origine: true,
                cible: false,
            },
        )],
    };
    assert_eq!(fondre(vec![pas(0.1), pas(0.2)]), vec![pas(0.1), pas(0.2)]);
}

/// Un nom changé deux fois de suite n'en fait qu'un changement.
#[test]
fn test_fondre_1_une_valeur_entiere_aussi() {
    let nom = |a: &str, b: &str| Edit::ProjectName {
        whole: Whole::new(a.to_string(), b.to_string()),
    };
    assert_eq!(
        fondre(vec![nom("a", "b"), nom("b", "c")]),
        vec![nom("a", "c")]
    );
    let decousus = vec![nom("a", "b"), nom("x", "y")];
    assert_eq!(
        fondre(decousus.clone()),
        decousus,
        "un avant qui ne suit pas"
    );
}

/// **Le geste publié rejoue exactement ce que le geste a fait** : cent pas fractionnaires d'une
/// même case, appliqués un à un au document, puis le geste fondu rejoué sur le document de
/// départ — les deux documents sont égaux, au bit près ; et le geste défait rend le départ.
#[test]
fn test_fondre_1_le_geste_publie_rejoue_exactement_le_geste() {
    let mut depart = Project::new("fondre");
    depart
        .boards
        .iter_mut()
        .find(|b| b.id == "main")
        .expect("le tableau principal")
        .images
        .push(image("i", 0.0));

    let mut vivant = depart.clone();
    let mut journal = Journal::new(10);
    journal.begin();
    let mut x = 0.0;
    for k in 0..100 {
        let suivant = x + 0.1 * f64::from(k % 7) - 0.03;
        let edit = change(0, x, suivant);
        assert!(edit.apply(&mut vivant));
        journal.record(edit);
        x = suivant;
    }
    assert!(journal.end(), "le geste publie");
    let publies = journal.prendre_les_ecrits();
    assert_eq!(publies.len(), 1);
    assert_eq!(publies[0].edits.len(), 1, "une seule édition");

    let mut rejoue = depart.clone();
    assert!(publies[0].apply(&mut rejoue));
    assert_eq!(rejoue, vivant);
    assert!(journal.undo(&mut vivant));
    assert_eq!(vivant, depart);
}

/// **FONDRE-145 : une saisie qui pousse un voisin, revenue à son départ, ne laisse rien** — le
/// texte, le voisin, le texte, le voisin, puis tout ramené.
#[test]
fn test_fondre_145_des_cases_entrelacees_revenues_ne_laissent_rien() {
    let aller_retour = vec![
        change(1, 0.0, 1.0),
        change(2, 0.0, 5.0),
        change(1, 1.0, 2.0),
        change(2, 5.0, 9.0),
        change(1, 2.0, 0.0),
        change(2, 9.0, 0.0),
    ];
    assert_eq!(fondre(aller_retour), Vec::<Edit>::new());
}

/// **FONDRE-145 : une insertion ou un retrait entre deux arrête la fusion** — les rangs ont pu
/// bouger, la seconde case n'est peut-être plus la première (JRN-2).
#[test]
fn test_fondre_145_une_insertion_entre_deux_garde_tout() {
    let insertion = Edit::Image {
        board: "main".into(),
        slot: Slot::inserted(0, image("neuve", 3.0)),
    };
    let coupees = vec![change(1, 0.0, 1.0), insertion, change(1, 1.0, 2.0)];
    assert_eq!(fondre(coupees.clone()), coupees);
}

/// **Un élément posé au rang d'un autre reste un autre** : retiré puis remplacé, deux éditions ; le même, retiré puis reposé
/// changé, une seule.
#[test]
fn test_fondre_1_un_autre_element_ne_se_fond_pas() {
    let remplacer = |par: &str| {
        let retrait = Slot::removed(0, image("a", 1.0));
        let pose = Slot::inserted(0, image(par, 2.0));
        fondre(
            [retrait, pose]
                .map(|slot| Edit::Image {
                    board: "main".into(),
                    slot,
                })
                .into(),
        )
    };
    assert_eq!(remplacer("b").len(), 2);
    assert_eq!(remplacer("a").len(), 1);
}

/// L'image 0 déplacée de `d`.
fn translation(d: f64) -> Edit {
    Edit::Translation {
        board: "main".into(),
        delta: (d, 0.0),
        images: vec![0],
        annotations: vec![],
        folders: vec![],
        bouts: vec![],
    }
}

fn fondre_les_pas(edits: Vec<Edit>) -> Vec<Edit> {
    let mut tx = Transaction { edits };
    tx.fondre_les_pas();
    tx.edits
}

/// **FONDRE-145 : une translation qui ne déplace pas la case ne sépare pas ses éditions** ; une
/// qui la déplace, si.
#[test]
fn test_fondre_145_une_translation_ne_coupe_que_ce_qu_elle_deplace() {
    let ailleurs = vec![change(1, 0.0, 1.0), translation(5.0), change(1, 1.0, 0.0)];
    assert_eq!(fondre(ailleurs), vec![translation(5.0)]);
    let dessus = vec![change(0, 0.0, 1.0), translation(5.0), change(0, 1.0, 2.0)];
    assert_eq!(fondre(dessus.clone()), dessus);
}

/// **FONDRE-145, dans la pile** : les translations d'un même ensemble s'additionnent, et une
/// saisie revenue à son départ ne laisse rien — le fichier, lui, garde chaque pas.
#[test]
fn test_fondre_145_dans_la_pile_les_pas_s_additionnent() {
    let saisie = vec![
        change(1, 0.0, 1.0),
        translation(5.0),
        change(1, 1.0, 0.0),
        translation(-5.0),
    ];
    assert_eq!(fondre_les_pas(saisie.clone()), Vec::<Edit>::new());
    assert_eq!(fondre(saisie).len(), 2, "le fichier n'additionne rien");
    assert_eq!(
        fondre_les_pas(vec![translation(0.5), translation(0.25)]),
        vec![translation(0.75)]
    );
    let coupees = vec![translation(5.0), change(0, 5.0, 9.0), translation(-5.0)];
    assert_eq!(
        fondre_les_pas(coupees.clone()),
        coupees,
        "un changement de l'image entre deux"
    );
}

/// Case 0, une autre case sur place, case 0 : combien d'éditions restent ?
fn en_sandwich<T: Clone>(
    edition: impl Fn(Slot<T>) -> Edit,
    [a, b, c]: [T; 3],
    autre: (T, T),
) -> usize {
    fondre(vec![
        edition(Slot::changed(0, a, b.clone())),
        edition(Slot::changed(1, autre.0, autre.1)),
        edition(Slot::changed(0, b, c)),
    ])
    .len()
}

/// **FONDRE-145 vaut pour chaque liste**, pas seulement les photos : deux changements d'une case
/// se rejoignent par-dessus le changement sur place d'une autre.
#[test]
fn test_fondre_145_chaque_liste_se_rejoint_par_dessus_une_autre_case() {
    let main = || "main".to_string();
    let note = |x: f64| {
        let mut n = mk_sticky("n", "t");
        n.translate(x, 0.0);
        n
    };
    let notes = [note(0.0), note(1.0), note(2.0)];
    let n = en_sandwich(
        |slot| Edit::Annotation {
            board: main(),
            slot,
        },
        notes,
        (note(5.0), note(6.0)),
    );
    assert_eq!(n, 2, "annotation");
    let dossier = |nom: &str| CanvasFolder::new("d", nom, "");
    let n = en_sandwich(
        |slot| Edit::Folder {
            board: main(),
            slot,
        },
        ["a", "b", "c"].map(dossier),
        (dossier("x"), dossier("y")),
    );
    assert_eq!(n, 2, "dossier");
    let case = |rang: i32| StoryboardPanel::new("c", "s", rang, (0.0, 0.0), (1.0, 1.0));
    let n = en_sandwich(
        |slot| Edit::Panel {
            board: main(),
            slot,
        },
        [0, 1, 2].map(case),
        (case(5), case(6)),
    );
    assert_eq!(n, 2, "case de storyboard");
    let planches = |colonnes: usize| {
        let grille = Grille {
            colonnes,
            ..Grille::default()
        };
        Storyboard::neuf("s", grille)
    };
    let n = en_sandwich(
        |slot| Edit::Storyboard {
            board: main(),
            slot,
        },
        [1, 2, 3].map(planches),
        (planches(5), planches(6)),
    );
    assert_eq!(n, 2, "storyboard");
    let tableau = |id: &str, nom: &str| {
        let mut t = Project::new("p").boards[0].clone();
        (t.id, t.name) = (id.into(), nom.into());
        t
    };
    let n = en_sandwich(
        |slot| Edit::Board { slot },
        ["a", "b", "c"].map(|nom| tableau("main", nom)),
        (tableau("autre", "x"), tableau("autre", "y")),
    );
    assert_eq!(n, 2, "tableau");
    let domaine = |nom: &str| Domain {
        id: "d".into(),
        name: nom.into(),
        color: String::new(),
        icon: String::new(),
        defini_a: 0,
    };
    let n = en_sandwich(
        |slot| Edit::Domain { slot },
        ["a", "b", "c"].map(domaine),
        (domaine("x"), domaine("y")),
    );
    assert_eq!(n, 2, "domaine");
    let preset = |nom: &str| Preset {
        id: "p".into(),
        name: nom.into(),
        description: String::new(),
        slots: Vec::new(),
        is_builtin: false,
        created_at: 0,
    };
    let n = en_sandwich(
        |slot| Edit::Preset { slot },
        ["a", "b", "c"].map(preset),
        (preset("x"), preset("y")),
    );
    assert_eq!(n, 2, "préréglage");
}

fn un_pas(
    delta: (f64, f64),
    annotations: Vec<u32>,
    folders: Vec<u32>,
    bouts: Vec<(u32, Bouts)>,
) -> Edit {
    Edit::Translation {
        board: "main".into(),
        delta,
        images: Vec::new(),
        annotations,
        folders,
        bouts,
    }
}

/// **Une translation qui déplace la case sépare ses changements** : une annotation en entier, un
/// bout de flèche, un dossier. D'un autre rang, elle les laisse se rejoindre.
#[test]
fn test_fondre_145_une_translation_de_la_case_separe() {
    let note = mk_sticky("n", "t");
    let mut autre = note.clone();
    autre.translate(1.0, 0.0);
    let notes = |t: Edit| {
        let e = |a: &Annotation, b: &Annotation| Edit::Annotation {
            board: "main".into(),
            slot: Slot::changed(0, a.clone(), b.clone()),
        };
        fondre(vec![e(&note, &autre), t, e(&autre, &note)]).len()
    };
    let bout = |rang| {
        vec![(
            rang,
            Bouts {
                origine: true,
                cible: false,
            },
        )]
    };
    assert_eq!(notes(un_pas((1.0, 0.0), vec![0], vec![], vec![])), 3);
    assert_eq!(notes(un_pas((1.0, 0.0), vec![], vec![], bout(0))), 3);
    assert_eq!(notes(un_pas((1.0, 0.0), vec![9], vec![], bout(9))), 1);
    let d = |nom: &str| CanvasFolder::new("d", nom, "");
    let e = |a: &str, b: &str| Edit::Folder {
        board: "main".into(),
        slot: Slot::changed(0, d(a), d(b)),
    };
    let t = un_pas((1.0, 0.0), vec![], vec![0], vec![]);
    assert_eq!(fondre(vec![e("a", "b"), t, e("b", "a")]).len(), 3);
}

/// **Dans la pile, deux pas du même ensemble s'additionnent**, composante par composante.
#[test]
fn test_fondre_145_les_pas_s_additionnent() {
    let pas = |delta| un_pas(delta, vec![0], vec![], vec![]);
    let mut tx = Transaction {
        edits: vec![pas((1.0, 2.0)), pas((3.0, 5.0))],
    };
    tx.fondre_les_pas();
    assert_eq!(tx.edits, vec![pas((4.0, 7.0))]);
}

fn mk_sticky(id: &str, text: &str) -> Annotation {
    Annotation::Sticky {
        id: id.to_string(),
        x: 0.0,
        y: 0.0,
        width: Some(160.0),
        height: Some(120.0),
        text: text.to_string(),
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
    }
}

/// **Un tableau changé porte tout ce qu'il contient** : rien de ce qu'on change dedans ne passe par-dessus (🐞 421, graine 7117 du
/// singe long). Fondu quand même, le rejouer remettait le bloc où il était avant le premier changement.
#[test]
fn bug_421_ce_qui_change_dans_un_tableau_ne_passe_pas_par_dessus_lui() {
    let tableau = |x: f64, nom: &str| {
        let mut b = crate::types::Board::new("main", nom);
        b.images = vec![image("i", x)];
        b
    };
    let renomme = |x: f64, avant: &str, apres: &str| Edit::Board {
        slot: Slot::changed(0, tableau(x, avant), tableau(x, apres)),
    };
    let mut depart = crate::types::Project::new("fondre");
    depart.boards = vec![tableau(0.0, "Un")];
    let rejouer = |edits: Vec<Edit>| {
        let mut projet = depart.clone();
        assert!(Transaction { edits }.apply(&mut projet));
        projet.boards
    };
    let entre = vec![
        change(0, 0.0, 5.0),
        renomme(5.0, "Un", "Deux"),
        change(0, 5.0, 9.0),
    ];
    assert_eq!(
        rejouer(entre.clone()),
        rejouer(fondre(entre)),
        "le bloc autour du tableau"
    );
    let glisse = |x: f64| Edit::Translation {
        board: "main".into(),
        delta: (x, 0.0),
        images: vec![0],
        annotations: vec![],
        folders: vec![],
        bouts: vec![],
    };
    let entre = vec![glisse(3.0), renomme(3.0, "Un", "Deux"), glisse(4.0)];
    let mut pile = Transaction {
        edits: entre.clone(),
    };
    pile.fondre_les_pas();
    assert_eq!(
        rejouer(entre),
        rejouer(pile.edits),
        "le glisser autour du tableau"
    );
}
