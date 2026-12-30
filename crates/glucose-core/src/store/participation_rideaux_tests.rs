//! **PARTAGE-3 — un rideau personnel reste ici** (🐞 137, fiche 374) : Alice crée un rideau dans
//! un canevas partagé et y écrit ; rien ne part, pas même la fiche du rideau (🐞 145, fiche 380),
//! et `Ctrl+Z` défait chez Alice ce qu'elle y a fait.

use super::tests::{depart, Salle};
use super::*;
use crate::curtain_model::CurtainOwner;
use crate::store::journal::partage::EditionPartagee;
use crate::store::journal::partage::GestePartage;
use crate::store::journal::{Edit, Slot};
use crate::store::CeQueLaSalleGarde;
use crate::types::{Annotation, Board, CanvasFolder};

fn alice_proprietaire() -> CurtainOwner {
    CurtainOwner {
        id: "Alice".into(),
        name: "Alice".into(),
        color: "#ff0000".into(),
    }
}

/// **Tire le bord comme jusqu'à la 2.0.4-beta.32** : la part s'écrivait dans chaque fiche, en un geste. Ces versions sont encore
/// dans les salles.
fn tirer_comme_avant(store: &mut Store, membrane: &str, part: f64) {
    let b = store.project.boards[0].id.clone();
    store.update_annotation(&b, membrane, |a| {
        if let Annotation::Membrane { curtains, .. } = a {
            for c in curtains.iter_mut() {
                c.collapsed_ratio = Some(part);
            }
        }
    });
}

/// Les éditions de toutes les lettres que la salle garde, à partir de la `depuis`-ième.
fn editions(salle: &Salle, depuis: usize) -> Vec<EditionPartagee> {
    (salle.lettres[depuis..].iter())
        .filter_map(|(_, s)| match &s.envoi {
            Envoi::Geste(g) => Some(g.editions.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

fn tableau(s: &Store, id: &str) -> bool {
    s.project.boards.iter().any(|b| b.id == id)
}

/// Le rideau d'Alice comme une version d'avant les noms l'écrivait : rien n'y dit qu'il est personnel. Rend ce nom.
fn d_avant_les_noms(alice: &mut Store, t: &str) -> String {
    let p = &mut alice.project;
    let b = p.boards.iter_mut().find(|b| b.id == t).unwrap();
    b.id = "board-9".into();
    for a in p.boards.iter_mut().flat_map(|b| &mut b.annotations) {
        if let Annotation::Membrane { curtains, .. } = a {
            for c in curtains {
                c.board_id = Some("board-9".into());
            }
        }
    }
    "board-9".into()
}

/// Le canevas de départ, une membrane « m » posée par Alice, livrée à Bob.
fn avec_une_membrane() -> (Salle, Store, Store) {
    let (mut salle, mut alice, mut bob) = depart();
    let main = alice.project.boards[0].id.clone();
    alice.add_annotation(&main, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    (salle, alice, bob)
}

/// **Un rideau personnel ne part pas** : ni son tableau, ni sa fiche (🐞 145) — le créer ne fait
/// aucune lettre ; ce qu'Alice y écrit non plus ; `Ctrl+Z` le défait chez elle.
#[test]
fn rideau_137_le_contenu_d_un_rideau_personnel_ne_part_pas() {
    let (mut salle, mut alice, mut bob) = avec_une_membrane();
    let avant = salle.lettres.len();
    let t = alice.creer_un_rideau("m", alice_proprietaire(), 1).unwrap();
    salle.poster(&mut alice);
    let parti = editions(&salle, avant);
    assert!(parti.is_empty(), "ni son tableau, ni sa fiche : {parti:?}");
    salle.livrer(&mut bob);
    salle.livrer(&mut alice);
    assert!(bob.rideaux_de("m").is_empty(), "Bob n'a pas la fiche");
    assert!(!tableau(&bob, &t), "ni le tableau");
    assert!(tableau(&alice, &t));
    let lettres = salle.lettres.len();
    alice.add_annotation(&t, Annotation::text("secret", 0.0, 0.0, "à moi"));
    salle.poster(&mut alice);
    assert_eq!(
        salle.lettres.len(),
        lettres,
        "écrire dans son rideau ne fait aucune lettre"
    );
    assert!(alice.undo(), "Ctrl+Z défait ce qu'elle y a fait");
    let b = alice.project.boards.iter().find(|b| b.id == t).unwrap();
    assert!(b.annotations.is_empty());
    salle.poster(&mut alice);
    assert_eq!(salle.lettres.len(), lettres, "ni le défaire");
    assert!(alice.redo(), "et le refaire");
    salle.poster(&mut alice);
    assert_eq!(salle.lettres.len(), lettres);
    salle.livrer(&mut alice);
    assert!(tableau(&alice, &t), "la salle ne lui retire rien");
}

/// **Défaire la création d'un rideau** : sa fiche et son tableau, que Bob n'a jamais eus, ne
/// partent qu'en squelette — leurs noms seuls, rien de ce qu'ils disaient (🐞 145).
#[test]
fn rideau_137_defaire_un_rideau_ne_dit_pas_son_tableau() {
    let (mut salle, mut alice, mut bob) = avec_une_membrane();
    let t = alice.creer_un_rideau("m", alice_proprietaire(), 1).unwrap();
    alice.add_annotation(&t, Annotation::text("secret", 0.0, 0.0, "à moi"));
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    let avant = salle.lettres.len();
    assert!(alice.undo());
    assert!(alice.undo());
    salle.poster(&mut alice);
    let parti = format!("{:?}", editions(&salle, avant));
    assert!(
        ["Alice", "#ff0000", "Rideau"]
            .iter()
            .all(|mot| !parti.contains(mot)),
        "rien de ce qu'ils disaient, ni le nom du tableau : {parti}"
    );
    salle.livrer(&mut bob);
    assert!(bob.rideaux_de("m").is_empty());
    assert!(!tableau(&alice, &t));
}

/// **La base d'un canevas qu'on partage** n'a ni le tableau d'un rideau personnel, ni ceux qu'on
/// ouvre depuis lui ; l'onglet regardé, s'il en était un, devient le premier qui part.
#[test]
fn rideau_137_la_base_garde_ses_rideaux_ici() {
    let mut p = Project::new("seul");
    let main = p.boards[0].id.clone();
    p.boards[0]
        .annotations
        .push(Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    let mut alice = Store::new("x");
    alice.load_project(p);
    let t = alice.creer_un_rideau("m", alice_proprietaire(), 1).unwrap();
    alice.project.boards.push(Board::new("dedans", "Dedans"));
    let porte = CanvasFolder::new("porte", "Dedans", "dedans");
    (alice
        .project
        .boards
        .iter_mut()
        .find(|b| b.id == t)
        .unwrap()
        .folders)
        .push(porte);
    alice.project.active_board_id.clone_from(&t);
    assert!(alice.partager_ce_canevas("a7"));
    let base = alice
        .prendre_les_sortants()
        .into_iter()
        .find_map(|s| match s.envoi {
            Envoi::Base(p) => Some(p),
            _ => None,
        });
    let base = base.expect("la base");
    let ids: Vec<&str> = base.boards.iter().map(|b| b.id.as_str()).collect();
    assert_eq!(ids, [main.as_str()], "ni le rideau, ni ce qu'il ouvre");
    let fiches = |a: &Annotation| match a {
        Annotation::Membrane { curtains, .. } => curtains.len(),
        _ => 0,
    };
    let fiches: usize = base.boards[0].annotations.iter().map(fiches).sum();
    assert_eq!(fiches, 0, "ni sa fiche (🐞 145)");
    assert_eq!(base.active_board_id, main);
    let dedans = &alice.project.boards.last().unwrap().id;
    assert!(
        tableau(&alice, &t) && dedans.starts_with(&format!("{t}/")),
        "tout reste ici"
    );
}

/// **Rien de ce qui arrive ne touche le tableau d'un de mes rideaux** : une lettre qui le
/// retirerait (l'homonyme d'un autre appareil, une version d'avant qui en garde une copie) le
/// laisse ici.
#[test]
fn rideau_137_ce_qui_arrive_ne_touche_pas_un_tableau_d_ici() {
    let (mut salle, mut alice, _bob) = avec_une_membrane();
    alice.proprietaire = Some("Alice".into());
    let t = alice.creer_un_rideau("m", alice_proprietaire(), 1).unwrap();
    salle.poster(&mut alice);
    let i = alice.project.boards.iter().position(|b| b.id == t).unwrap();
    let retrait = Edit::Board {
        slot: Slot::removed(i, alice.project.boards[i].clone()),
    };
    let n = salle.lettres.len() as u64 + 1;
    salle.lettres.push((
        n,
        Sortant {
            id: "k3-99".into(),
            main: Main::Humain,
            envoi: Envoi::Geste(GestePartage {
                editions: vec![EditionPartagee::Telle(retrait)],
            }),
        },
    ));
    salle.livrer(&mut alice);
    assert!(tableau(&alice, &t), "son rideau est resté");
}

/// La salle d'avant la règle a le tableau d'un rideau d'Alice, où Bob a écrit ; elle vient d'y revenir, et rien n'est encore parti.
pub(super) fn un_rideau_rapatrie() -> (Salle, Store, Store, String) {
    let mut p = Project::new("partagé");
    p.boards[0]
        .annotations
        .push(Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    p.boards[0]
        .images
        .push(crate::types::BoardImage::new("a", 900.0, 0.0, 10.0, 10.0));
    let mut alice = Store::new("x");
    alice.load_project(p);
    alice.proprietaire = Some("Alice".into());
    let t = alice.creer_un_rideau("m", alice_proprietaire(), 1).unwrap();
    alice.add_annotation(&t, Annotation::text("secret", 0.0, 0.0, "à moi"));
    let t = d_avant_les_noms(&mut alice, &t);
    // La salle d'avant la règle : la base portait tout.
    let mut salle = Salle::default();
    let base = Envoi::Base(Box::new(alice.project.clone()));
    let (id, main) = ("a7-1".to_string(), Main::Humain);
    salle.lettres.push((
        1,
        Sortant {
            id,
            main,
            envoi: base,
        },
    ));
    let mut bob = salle.rejoindre("k3", true);
    // Bob sait qui il est (le bureau le pose toujours) : le rideau d'Alice n'est pas à lui.
    bob.proprietaire = Some("Bob".into());
    assert!(tableau(&bob, &t), "la copie partie avant la règle");
    // Une version d'avant la règle, chez Bob, écrit dans sa copie (la nôtre ne l'enverrait pas).
    let de_bob = Edit::Annotation {
        board: t.clone(),
        slot: Slot::inserted(1, Annotation::text("de-bob", 50.0, 50.0, "chez elle")),
    };
    let n = salle.lettres.len() as u64 + 1;
    salle.lettres.push((
        n,
        Sortant {
            id: "k3-1".into(),
            main: Main::Humain,
            envoi: Envoi::Geste(GestePartage {
                editions: vec![EditionPartagee::Telle(de_bob)],
            }),
        },
    ));
    let gestes: Vec<(u64, GestePartage)> = (salle.lettres[1..].iter())
        .filter_map(|(n, s)| match &s.envoi {
            Envoi::Geste(g) => Some((*n, g.clone())),
            _ => None,
        })
        .collect();
    let Envoi::Base(base) = &salle.lettres[0].1.envoi else {
        unreachable!()
    };
    let garde = CeQueLaSalleGarde {
        base,
        gestes: &gestes,
        n: salle.lettres.len() as u64,
        manquees: &[],
        deja: &[],
        miennes: &[],
    };
    let retenu = Some((1, crate::store::journal::par_propriete::Lecture::ParChamp));
    let revenu = alice
        .revenir_dans_la_salle(garde, retenu, "a7", true)
        .unwrap();
    assert_eq!(revenu.rapatries, 1);
    (salle, alice, bob, t)
}

/// **Un rideau parti avant la règle se rapatrie au retour** (REVENIR) : son tableau prend un nom
/// neuf, que la salle ne connaît pas ; l'ancien est retiré de chez Bob ; rien n'est perdu ici, et
/// ce que Bob avait fait dans sa copie n'entre pas chez Alice.
#[test]
fn rideau_137_un_rideau_parti_se_rapatrie_au_retour() {
    let (mut salle, mut alice, mut bob, t) = un_rideau_rapatrie();
    let neuf = alice.rideaux_de("m")[0].board_id.clone().unwrap();
    assert_ne!(neuf, t, "un nom neuf");
    assert!(!tableau(&alice, &t));
    let b = alice.project.boards.iter().find(|b| b.id == neuf).unwrap();
    let ids: Vec<&str> = b.annotations.iter().map(Annotation::id).collect();
    assert_eq!(ids, ["secret"], "tout est là, rien de Bob");
    let avant = salle.lettres.len();
    salle.poster(&mut alice);
    let parti = editions(&salle, avant);
    let tableaux_partis = |inseres: bool| {
        (parti.iter())
            .filter_map(|e| match e {
                EditionPartagee::Telle(Edit::Board { slot }) => {
                    let b = if inseres { &slot.after } else { &slot.before };
                    (slot.after.is_some() == inseres).then(|| b.as_ref().unwrap().id.clone())
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        tableaux_partis(false),
        [t.as_str()],
        "l'ancien est retiré de la salle"
    );
    assert!(tableaux_partis(true).is_empty(), "le neuf ne part pas");
    let dit = format!("{parti:?}");
    assert!(
        !dit.contains("à moi") && !dit.contains("Alice"),
        "les retraits partent sans rien de ce qu'ils disaient (🐞 145) : {dit}"
    );
    let rencontres = salle.livrer(&mut bob);
    let conflit = |r: &Rencontre| matches!(r, Rencontre::Conflit(..));
    assert!(
        !rencontres.iter().any(conflit),
        "un squelette ne prend rien à personne : {rencontres:?}"
    );
    assert!(
        !tableau(&bob, &t) && !tableau(&bob, &neuf),
        "Bob n'a plus rien"
    );
    assert!(bob.rideaux_de("m").is_empty(), "ni la fiche (🐞 145)");
    assert_eq!(alice.rideaux_de("m").len(), 1, "Alice la garde");
    assert!(!alice.undo(), "un retour ne s'annule pas (686)");
    let avant = salle.lettres.len();
    salle.poster(&mut alice);
    assert!(
        tableaux_partis_depuis(&salle, avant).is_empty(),
        "sans rien renvoyer"
    );
}

/// Les tableaux posés par les lettres de la salle depuis la `depuis`-ième.
fn tableaux_partis_depuis(salle: &Salle, depuis: usize) -> Vec<String> {
    (editions(salle, depuis).into_iter())
        .filter_map(|e| match e {
            EditionPartagee::Telle(Edit::Board { slot }) => slot.after.map(|b| b.id),
            _ => None,
        })
        .collect()
}

/// Un rideau partagé (venu de Tauri : aucun geste d'ici n'en crée), au tableau `tableau`.
fn un_rideau_partage(id: &str, tableau: &str) -> crate::types::MembraneCurtain {
    let mut c = crate::curtain_model::create_curtain(id, alice_proprietaire(), 0);
    c.visibility = crate::types::CurtainVisibility::Shared;
    c.board_id = Some(tableau.into());
    c
}

/// **Un geste de Bob sur les rideaux de la membrane ne retire pas celui d'Alice** (🐞 145) : sa
/// lettre ne nomme pas la fiche qu'il n'a pas ; les rideaux se fondent un par un.
#[test]
fn rideau_145_un_geste_de_bob_ne_retire_pas_le_rideau_d_alice() {
    let (mut salle, mut alice, mut bob) = depart();
    let main = alice.project.boards[0].id.clone();
    let mut m = Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0);
    if let Annotation::Membrane { curtains, .. } = &mut m {
        curtains.push(un_rideau_partage("s", "s-tab"));
    }
    alice.add_annotation(&main, m);
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    alice.proprietaire = Some("Alice".into());
    let t = alice.creer_un_rideau("m", alice_proprietaire(), 1).unwrap();
    salle.poster(&mut alice);
    tirer_comme_avant(&mut bob, "m", 0.3);
    salle.poster(&mut bob);
    let rencontres = salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    let chez_alice: Vec<_> = (alice.rideaux_de("m").iter())
        .map(|c| (c.board_id.clone().unwrap(), c.collapsed_ratio))
        .collect();
    assert_eq!(
        chez_alice,
        [("s-tab".to_string(), Some(0.3)), (t, None)],
        "le sien reste, la part de Bob est prise"
    );
    assert!(
        rencontres.is_empty(),
        "rien de pris à personne : {rencontres:?}"
    );
    let chez_bob: Vec<_> = bob.rideaux_de("m").iter().map(|c| c.id.clone()).collect();
    assert_eq!(chez_bob, ["s"]);
}

/// **Une fiche partie avant la règle se rapatrie au retour** (🐞 145) : la salle a la fiche du
/// rideau d'Alice, pas son tableau (parti après PARTAGE-3). Au retour, la fiche prend un nom neuf ;
/// son squelette retire l'ancienne de chez Bob ; le rideau et ce qu'il contient restent ici.
#[test]
fn rideau_145_une_fiche_partie_se_rapatrie_au_retour() {
    let mut p = Project::new("partagé");
    p.boards[0]
        .annotations
        .push(Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    let mut alice = Store::new("x");
    alice.load_project(p);
    alice.proprietaire = Some("Alice".into());
    let t = alice.creer_un_rideau("m", alice_proprietaire(), 1).unwrap();
    alice.add_annotation(&t, Annotation::text("secret", 0.0, 0.0, "à moi"));
    let t = d_avant_les_noms(&mut alice, &t);
    let mut base = alice.project.clone();
    base.boards.retain(|b| b.id != t);
    let mut salle = Salle::default();
    salle.lettres.push((
        1,
        Sortant {
            id: "a7-1".into(),
            main: Main::Humain,
            envoi: Envoi::Base(Box::new(base.clone())),
        },
    ));
    let mut bob = salle.rejoindre("k3", true);
    bob.proprietaire = Some("Bob".into());
    assert_eq!(
        bob.rideaux_de("m").len(),
        1,
        "la fiche partie avant la règle"
    );
    let ancien = alice.rideaux_de("m")[0].id.clone();
    let garde = CeQueLaSalleGarde {
        base: &base,
        gestes: &[],
        n: 1,
        manquees: &[],
        deja: &[],
        miennes: &[],
    };
    let retenu = Some((1, crate::store::journal::par_propriete::Lecture::ParChamp));
    let revenu = alice.revenir_dans_la_salle(garde, retenu, "a7", true);
    assert_eq!(revenu.unwrap().rapatries, 1);
    let rideau = alice.rideaux_de("m")[0].clone();
    assert_ne!(rideau.id, ancien, "un nom neuf");
    let neuf = rideau.board_id.as_deref().expect("son tableau");
    let b = (alice.project.boards.iter().find(|b| b.id == neuf)).unwrap();
    assert_eq!(b.annotations.len(), 1, "et ce qu'il contient");
    let avant = salle.lettres.len();
    salle.poster(&mut alice);
    let dit = format!("{:?}", editions(&salle, avant));
    assert!(!dit.contains("Alice") && !dit.contains("à moi"), "{dit}");
    let rencontres = salle.livrer(&mut bob);
    assert!(rencontres.is_empty(), "rien de pris à Bob : {rencontres:?}");
    assert!(bob.rideaux_de("m").is_empty(), "Bob n'a plus la fiche");
    assert!(!tableau(&bob, &t));
    salle.livrer(&mut alice);
    assert_eq!(alice.rideaux_de("m").len(), 1, "Alice la garde");
}

/// **Rien de ce qui arrive ne retire la fiche d'un de mes rideaux** (🐞 145) : le squelette d'un
/// homonyme (🐞 82) ou d'une version d'avant la laisse ici.
#[test]
fn rideau_145_ce_qui_arrive_ne_retire_pas_ma_fiche() {
    let (mut salle, mut alice, _bob) = avec_une_membrane();
    alice.proprietaire = Some("Alice".into());
    alice.creer_un_rideau("m", alice_proprietaire(), 1).unwrap();
    salle.poster(&mut alice);
    let (b, i) = (alice.project.boards.iter().enumerate())
        .find_map(|(bi, b)| Some((bi, b.annotations.iter().position(|a| a.id() == "m")?)))
        .unwrap();
    let avec = alice.project.boards[b].annotations[i].clone();
    let mut sans = avec.clone();
    if let Annotation::Membrane { curtains, .. } = &mut sans {
        curtains.clear();
    }
    let retrait = Edit::Annotation {
        board: alice.project.boards[b].id.clone(),
        slot: Slot::changed(i, avec, sans),
    };
    let n = salle.lettres.len() as u64 + 1;
    salle.lettres.push((
        n,
        Sortant {
            id: "k3-98".into(),
            main: Main::Humain,
            envoi: Envoi::Geste(GestePartage {
                editions: vec![EditionPartagee::Telle(retrait)],
            }),
        },
    ));
    salle.livrer(&mut alice);
    assert_eq!(alice.rideaux_de("m").len(), 1, "sa fiche est restée");
}

/// **La fiche d'un autre repart telle qu'il l'a envoyée** (🐞 145) : Alice, d'une version d'avant,
/// a envoyé la fiche de son rideau personnel ; Bob, à jour, change la membrane. Sa lettre porte la
/// fiche d'Alice — une version d'avant le 🐞 132 pose la membrane reçue en entier, et perdrait la
/// porte de son rideau si Bob la taisait ; la sienne, non.
#[test]
fn rideau_145_la_fiche_d_un_autre_repart() {
    let (mut salle, _alice, mut bob) = avec_une_membrane();
    // Arrivée d'une version d'avant le 145, qui l'envoyait.
    let mut d_alice = crate::curtain_model::create_curtain("c-alice", alice_proprietaire(), 0);
    d_alice.board_id = Some("t-alice".into());
    let notes = bob
        .project
        .boards
        .iter_mut()
        .flat_map(|b| &mut b.annotations);
    for a in notes {
        if let Annotation::Membrane { curtains, .. } = a {
            curtains.push(d_alice.clone());
        }
    }
    bob.proprietaire = Some("Bob".into());
    let bob_moi = CurtainOwner {
        id: "Bob".into(),
        name: "Bob".into(),
        color: "#0000ff".into(),
    };
    bob.creer_un_rideau("m", bob_moi, 2).unwrap();
    salle.poster(&mut bob);
    let avant = salle.lettres.len();
    tirer_comme_avant(&mut bob, "m", 0.3);
    salle.poster(&mut bob);
    let parti = format!("{:?}", editions(&salle, avant));
    assert!(
        parti.contains("#ff0000"),
        "la fiche d'Alice repart entière, pas en squelette : {parti}"
    );
    assert!(!parti.contains("#0000ff"), "pas la sienne : {parti}");
}

/// Ce que ce Glucose a fait part, et les `perdues` premières lettres se perdent en route.
pub(super) fn poster_sauf(perdues: usize, salle: &mut Salle, qui: &mut Store) {
    qui.partager_les_gestes();
    for s in qui.prendre_les_sortants().into_iter().skip(perdues) {
        super::tests::se_lit_entiere(qui, &s);
        let n = salle.lettres.len() as u64 + 1;
        salle.lettres.push((n, s));
    }
}

/// Alice a écrit « à moi seule » dans son rideau personnel, dans la membrane « m » ; la salle n'en sait rien.
pub(super) fn avec_un_texte_cache() -> (Salle, Store, Store, String) {
    let (mut salle, mut alice, bob) = avec_une_membrane();
    let t = alice.creer_un_rideau("m", alice_proprietaire(), 1).unwrap();
    alice.add_annotation(&t, Annotation::text("secret", 0.0, 0.0, "à moi seule"));
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    (salle, alice, bob, t)
}

/// **Une lettre sautée repart sans ce qui n'est qu'ici** : Alice retire la membrane où vit son rideau personnel, la lettre se
/// perd, elle est renvoyée. Ce qu'elle avait écrit dans son rideau n'y est pas.
#[test]
fn rideau_261_une_lettre_sautee_ne_dit_pas_le_rideau() {
    let (mut salle, mut alice, _bob, _t) = avec_un_texte_cache();
    alice.remove_annotations("main", &["m"]);
    alice.partager_les_gestes();
    alice.update_image("main", "a", |i| i.x = 40.0);
    poster_sauf(1, &mut salle, &mut alice);
    salle.livrer(&mut alice);
    assert_eq!(alice.prendre_les_sautees(), (1, 0), "elle repart");
    salle.poster(&mut alice);
    let parti = format!("{:?}", editions(&salle, 0));
    assert!(!parti.contains("à moi seule"), "{parti}");
}

/// **Une lettre d'avant se perd, la mienne revient** : ce qu'elle a fait chez moi seul reste fait. Alice rend par `Ctrl+Z` la
/// membrane où vit son rideau personnel ; il est encore là, son texte aussi.
#[test]
fn rideau_261_une_lettre_sautee_ne_retire_pas_le_rideau() {
    let (mut salle, mut alice, _bob, t) = avec_un_texte_cache();
    alice.remove_annotations("main", &["m"]);
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    alice.update_image("main", "a", |i| i.x = 40.0);
    alice.partager_les_gestes();
    assert!(alice.undo() && alice.undo());
    let mots = |s: &Store| {
        let b = s.project.boards.iter().find(|b| b.id == t);
        b.map_or(0, |b| b.annotations.len())
    };
    assert_eq!((mots(&alice), alice.rideaux_de("m").len()), (1, 1));
    poster_sauf(2, &mut salle, &mut alice);
    salle.livrer(&mut alice);
    assert_eq!((mots(&alice), alice.rideaux_de("m").len()), (1, 1));
}

/// **Des heures sans réseau, Glucose ouvert** : Alice retire la membrane où vit son rideau personnel, la rend, y écrit
/// encore. Bob écrit pendant ce temps. Au retour du réseau, tout ce qu'elle a écrit dans son rideau y est, et rien n'en part.
#[test]
fn rideau_261_ce_qu_on_y_ecrit_sans_reseau_y_reste() {
    let (mut salle, mut alice, mut bob, t) = avec_un_texte_cache();
    alice.remove_annotations("main", &["m"]);
    alice.partager_les_gestes();
    assert!(alice.undo(), "la membrane revient");
    alice.partager_les_gestes();
    for id in ["une", "deux"] {
        alice.add_annotation(&t, Annotation::text(id, 0.0, 0.0, "à moi seule"));
        alice.partager_les_gestes();
    }
    bob.add_annotation("main", Annotation::text("de-bob", 0.0, 0.0, "bonjour"));
    salle.poster(&mut bob);
    let mots = |s: &Store| -> Vec<String> {
        let b = s.project.boards.iter().find(|b| b.id == t);
        (b.into_iter().flat_map(|b| &b.annotations))
            .map(|a| a.id().to_string())
            .collect()
    };
    for quand in ["le geste de Bob d'abord", "puis les siens"] {
        salle.livrer(&mut alice);
        assert_eq!(mots(&alice), ["secret", "une", "deux"], "{quand}");
        salle.poster(&mut alice);
    }
    let parti = format!("{:?}", salle.lettres);
    assert!(!parti.contains("à moi seule"), "{parti}");
}

/// **Un dossier dans un rideau personnel** : retirer la membrane ne dit rien de ce qu'il contient, ni sur le moment, ni quand
/// les deux gestes se font dans la même image.
#[test]
fn rideau_261_un_dossier_du_rideau_retire_ne_part_pas() {
    for d_un_coup in [false, true] {
        let (mut salle, mut alice, _bob, t) = avec_un_texte_cache();
        alice.create_folder(&t, CanvasFolder::new("dossier", "à moi seule", ""));
        let la = alice.project.boards.iter().find(|b| b.id == t).unwrap();
        let dedans = la.folders[0].child_board_id.clone();
        if !d_un_coup {
            salle.poster(&mut alice);
        }
        let avant = salle.lettres.len();
        alice.add_annotation(
            &dedans,
            Annotation::text("au-fond", 0.0, 0.0, "à moi seule"),
        );
        alice.remove_annotations("main", &["m"]);
        salle.poster(&mut alice);
        let parti = format!("{:?}", editions(&salle, avant));
        assert!(!parti.contains("à moi seule"), "{d_un_coup} : {parti}");
    }
}

/// **Refaire deux fois un rideau dont la membrane est partie** : il revient avec sa porte chaque fois, sinon ce qu'on y écrit
/// partirait.
#[test]
fn rideau_261_refaire_un_rideau_lui_rend_sa_porte() {
    let (mut salle, mut alice, mut bob) = avec_une_membrane();
    let t = alice.creer_un_rideau("m", alice_proprietaire(), 1).unwrap();
    alice.partager_les_gestes();
    assert!(alice.undo());
    for fois in 1..=2 {
        salle.poster(&mut alice);
        salle.livrer(&mut bob);
        bob.remove_annotations("main", &["m"]);
        salle.poster(&mut bob);
        salle.livrer(&mut alice);
        assert!(alice.redo(), "{fois}");
        assert!(tableau(&alice, &t));
        assert!(
            alice.membrane_du_rideau(&t).is_some(),
            "sans porte ({fois})"
        );
        assert!(alice.undo(), "{fois}");
    }
}

/// **Chacun tire la largeur pour soi** : rien ne part dans la salle, les autres gardent la leur, et un lecteur, dont tout geste
/// se refuse, règle la sienne.
#[test]
fn rideau_part_reste_chez_qui_la_tire() {
    let (mut salle, mut alice, _) = depart();
    let main = alice.project.boards[0].id.clone();
    let mut m = Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0);
    if let Annotation::Membrane { curtains, .. } = &mut m {
        curtains.push(un_rideau_partage("s", "s-tab"));
    }
    alice.add_annotation(&main, m);
    salle.poster(&mut alice);
    let mut carol = salle.rejoindre("c5", false);
    assert!(carol.lecteur());
    let lettres = salle.lettres.len();
    for qui in [&mut alice, &mut carol] {
        assert_eq!(qui.part_des_rideaux("m"), 0.1);
        assert!(qui.regler_la_part_des_rideaux("m", 0.4));
        salle.poster(qui);
        salle.livrer(qui);
        assert_eq!(qui.part_des_rideaux("m"), 0.4, "elle tient");
    }
    assert_eq!(salle.lettres.len(), lettres, "rien n'est parti");
}
