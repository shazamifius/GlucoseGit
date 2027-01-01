//! 🐞 566 : un même texte, récrit des deux côtés sans se voir, par la salle simulée.

use crate::store::participation::tests::{depart, revenir, Salle};
use crate::store::participation::Store;
use crate::types::Annotation;

const T: &str = "main";

fn ecrire(s: &mut Store, mots: &str) {
    s.update_annotation(T, "t", |a| match a {
        Annotation::Text { text, .. } | Annotation::Sticky { text, .. } => *text = mots.into(),
        _ => panic!("un texte"),
    });
}

fn avec(note: Annotation) -> (Salle, Store, Store) {
    let (mut salle, mut alice, mut bob) = depart();
    alice.add_annotation(T, note);
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    (salle, alice, bob)
}

fn un_texte() -> (Salle, Store, Store) {
    avec(Annotation::text("t", 0.0, 300.0, "avant"))
}

/// Tout le monde reçoit tout, ce que chacun répond compris.
fn se_parler(salle: &mut Salle, tous: &mut [&mut Store]) {
    for _ in 0..3 {
        for s in tous.iter_mut() {
            salle.poster(s);
            salle.livrer(s);
        }
    }
    for s in tous.iter_mut() {
        salle.livrer(s);
    }
    for s in &tous[1..] {
        assert_eq!(s.project.boards, tous[0].project.boards, "tous pareils");
    }
}

/// Le texte de « t », puis ce qui s'est posé à côté : ses mots, et de combien à droite.
fn a_l_ecran(s: &Store) -> (String, Vec<(String, f64)>) {
    let notes = &s.project.boards[0].annotations;
    let t = notes.iter().find(|a| a.id() == "t").expect("il est là");
    let a_cote = notes.iter().filter(|a| a.id().starts_with("cote-"));
    let a_cote = a_cote.map(|a| (a.own_text().unwrap(), a.bounds().left - t.bounds().left));
    (t.own_text().unwrap(), a_cote.collect())
}

/// **Alice écrit sans réseau, Bob plus tard, Alice revient** : le sien garde la place, celui de Bob est à côté, une fois, chez les
/// deux — et les deux ont de quoi le lire.
#[test]
fn recouvert_566_aucune_version_ne_quitte_l_ecran() {
    for note in [
        Annotation::text("t", 0.0, 300.0, "avant"),
        Annotation::sticky("t", 0.0, 300.0, "avant"),
    ] {
        let (mut salle, mut alice, mut bob) = avec(note);
        ecrire(&mut alice, "Alice, à la minute 2");
        alice.partager_les_gestes();
        ecrire(&mut bob, "Bob, à la minute 9");
        salle.poster(&mut bob);
        salle.livrer(&mut bob);
        se_parler(&mut salle, &mut [&mut alice, &mut bob]);
        let (place, a_cote) = a_l_ecran(&alice);
        assert_eq!(place, "Alice, à la minute 2");
        assert_eq!(a_cote.len(), 1, "{a_cote:?}");
        assert_eq!(a_cote[0].0, "Bob, à la minute 9");
        assert!(a_cote[0].1 >= 20.0, "à côté, pas dessus : {a_cote:?}");
        for s in [&mut alice, &mut bob] {
            let a_dire = std::mem::take(&mut s.partage.as_mut().unwrap().versions_a_cote);
            assert_eq!(a_dire.len(), 1, "à lire une fois : {a_dire:?}");
            assert!(s.project.boards[0].annotation(&a_dire[0]).is_some());
        }
    }
}

/// Fermé puis rouvert, l'issue d'avant reste : l'autre garde la place, le mien est à côté. **Et l'autre le lit aussi.**
#[test]
fn recouvert_566_au_retour_l_autre_le_lit_aussi() {
    let (mut salle, mut alice, mut bob) = un_texte();
    let retenu = salle.lettres.len() as u64;
    alice.quitter_le_partage();
    ecrire(&mut alice, "Alice");
    ecrire(&mut bob, "Bob");
    salle.poster(&mut bob);
    assert!(revenir(&salle, &mut alice, Some(retenu)).is_some());
    se_parler(&mut salle, &mut [&mut alice, &mut bob]);
    let (place, a_cote) = a_l_ecran(&bob);
    assert_eq!((place.as_str(), a_cote.len()), ("Bob", 1));
    assert_eq!(a_cote[0].0, "Alice");
    assert_eq!(bob.partage.as_ref().unwrap().versions_a_cote.len(), 1);
}

/// **Plusieurs gestes de part et d'autre, arrivés en plusieurs fois** : seule la dernière version de Bob manquait à l'écran, et elle
/// ne se pose qu'une fois.
#[test]
fn recouvert_566_une_seule_fois_quel_que_soit_le_chemin() {
    let (mut salle, mut alice, mut bob) = un_texte();
    for mots in ["un", "deux", "trois"] {
        ecrire(&mut alice, &format!("Alice {mots}"));
        alice.partager_les_gestes();
    }
    for mots in ["un", "deux", "trois"] {
        ecrire(&mut bob, &format!("Bob {mots}"));
        salle.poster(&mut bob);
        salle.livrer(&mut alice);
    }
    bob.update_image(T, "a", |i| i.x = 77.0);
    salle.poster(&mut bob);
    salle.livrer(&mut alice);
    se_parler(&mut salle, &mut [&mut alice, &mut bob]);
    let (place, a_cote) = a_l_ecran(&bob);
    let mots: Vec<&str> = a_cote.iter().map(|c| c.0.as_str()).collect();
    assert_eq!((place.as_str(), mots), ("Alice trois", vec!["Bob trois"]));
}

/// **À trois**, chacun a la sienne à l'écran.
#[test]
fn recouvert_566_a_trois_chacun_garde_la_sienne() {
    let (mut salle, mut alice, mut bob) = un_texte();
    let mut carole = salle.rejoindre("m5", true);
    ecrire(&mut alice, "Alice");
    ecrire(&mut bob, "Bob");
    ecrire(&mut carole, "Carole");
    se_parler(&mut salle, &mut [&mut alice, &mut bob, &mut carole]);
    let (place, a_cote) = a_l_ecran(&alice);
    let mut mots: Vec<String> = a_cote.into_iter().map(|c| c.0).collect();
    mots.push(place);
    mots.sort();
    assert_eq!(mots, ["Alice", "Bob", "Carole"]);
}

/// **Rien de perdu, rien de posé** : les mêmes mots, un texte vidé, une couleur, ou un texte que j'avais lu.
#[test]
fn recouvert_566_rien_a_garder_ne_pose_rien() {
    type Geste = fn(&mut Store);
    let colorer: Geste = |s| {
        s.update_annotation(T, "t", |a| {
            if let Annotation::Text { color, .. } = a {
                *color = Some("#ff0000".into());
            }
        });
    };
    let cas: [(Geste, Geste, &str); 5] = [
        (
            |s| ecrire(s, "pareil"),
            |s| ecrire(s, "pareil "),
            "une espace au bout",
        ),
        (
            |s| ecrire(s, "pareil"),
            |s| ecrire(s, "pareil"),
            "les mêmes mots",
        ),
        (
            |s| ecrire(s, "Alice"),
            |s| ecrire(s, " "),
            "l'autre l'avait vidé",
        ),
        (|s| ecrire(s, "Alice"), colorer, "l'autre l'a coloré"),
        (colorer, |s| ecrire(s, "Bob"), "je l'ai coloré"),
    ];
    for (d_alice, de_bob, quoi) in cas {
        let (mut salle, mut alice, mut bob) = un_texte();
        d_alice(&mut alice);
        alice.partager_les_gestes();
        de_bob(&mut bob);
        salle.poster(&mut bob);
        se_parler(&mut salle, &mut [&mut alice, &mut bob]);
        assert!(a_l_ecran(&alice).1.is_empty(), "{quoi}");
    }
    let (mut salle, mut alice, mut bob) = un_texte();
    ecrire(&mut bob, "Bob");
    se_parler(&mut salle, &mut [&mut alice, &mut bob]);
    ecrire(&mut alice, "Alice, qui l'a lu");
    se_parler(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(a_l_ecran(&alice).1.is_empty(), "lu, puis changé");
}

/// **`Ctrl+Z` retire la copie, chez tous, sans toucher au texte** ; le suivant défait le texte ; et elle se rétablit.
#[test]
fn recouvert_566_ctrl_z_ne_retire_que_la_copie() {
    let (mut salle, mut alice, mut bob) = un_texte();
    ecrire(&mut alice, "Alice");
    alice.partager_les_gestes();
    ecrire(&mut bob, "Bob");
    salle.poster(&mut bob);
    se_parler(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(a_l_ecran(&bob).1.len(), 1);
    assert!(alice.undo());
    se_parler(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(a_l_ecran(&bob), ("Alice".to_string(), vec![]));
    assert!(alice.redo());
    se_parler(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(a_l_ecran(&bob).1.len(), 1, "rétablie");
}

/// **`Ctrl+Z` rend d'abord ce que je viens de supprimer** : la copie arrivée entre-temps ne prend pas sa place dans ma pile.
#[test]
fn recouvert_566_ctrl_z_defait_d_abord_ce_que_j_ai_fait_depuis() {
    let (mut salle, mut alice, mut bob) = un_texte();
    let b = alice.project.boards[0].id.clone();
    alice.add_annotation(&b, Annotation::text("autre", 0.0, 900.0, "autre"));
    se_parler(&mut salle, &mut [&mut alice, &mut bob]);
    ecrire(&mut alice, "Alice");
    alice.partager_les_gestes();
    ecrire(&mut bob, "Bob");
    salle.poster(&mut bob);
    alice.remove_annotations(&b, &["autre"]);
    se_parler(&mut salle, &mut [&mut alice, &mut bob]);
    let la = |s: &Store| {
        let notes = &s.project.boards[0].annotations;
        let copies = notes.iter().filter(|a| a.id().starts_with("cote-"));
        (copies.count(), notes.iter().any(|a| a.id() == "autre"))
    };
    let mut vus = vec![la(&alice)];
    for _ in 0..2 {
        assert!(alice.undo());
        vus.push(la(&alice));
    }
    assert_eq!(vus, [(1, false), (1, true), (0, true)]);
}

/// **L'onglet supprimé avant que ma lettre revienne** : la version de l'autre l'attend, et s'y pose quand je le rends.
#[test]
fn recouvert_566_l_onglet_rendu_recoit_la_version_de_l_autre() {
    let (mut salle, mut alice, mut bob) = un_texte();
    let b = alice.add_board("deux");
    alice.add_annotation(&b, Annotation::text("u", 0.0, 0.0, "avant"));
    se_parler(&mut salle, &mut [&mut alice, &mut bob]);
    let recrire = |s: &mut Store, mots: &str| {
        s.ecrire_le_texte(&b, "u", mots);
        s.partager_les_gestes();
    };
    recrire(&mut bob, "Bob");
    recrire(&mut alice, "Alice");
    salle.poster(&mut alice);
    assert!(bob.try_remove_board(&b).is_ok());
    salle.poster(&mut bob);
    salle.livrer(&mut bob);
    assert!(bob.board(&b).is_none());
    assert!(bob.undo());
    se_parler(&mut salle, &mut [&mut alice, &mut bob]);
    let rendu = alice.board(&b).expect("il est rendu");
    let mut dits: Vec<_> = (rendu.annotations.iter())
        .filter_map(Annotation::own_text)
        .collect();
    dits.sort_unstable();
    assert_eq!(dits, ["Alice", "Bob"]);
}

/// **Le texte de l'autre se trouve dans le mien par hasard** (🐞 575) : je ne l'avais pas vu. Il se pose à côté, mot entier ou non.
#[test]
fn recouvert_566_un_texte_contenu_dans_un_autre_se_pose_aussi() {
    for (alice_dit, bob_dit) in [
        ("annonce faite, on y va demain", "non"),
        ("non merci", "non"),
        ("Bob, puis Alice", "Bob"),
        ("Bob", "Bob, puis Alice"),
    ] {
        let (mut salle, mut alice, mut bob) = un_texte();
        ecrire(&mut alice, alice_dit);
        alice.partager_les_gestes();
        ecrire(&mut bob, bob_dit);
        salle.poster(&mut bob);
        salle.livrer(&mut bob);
        se_parler(&mut salle, &mut [&mut alice, &mut bob]);
        for (place, a_cote) in [a_l_ecran(&alice), a_l_ecran(&bob)] {
            let a_cote: Vec<_> = a_cote.iter().map(|(dit, _)| dit.as_str()).collect();
            assert_eq!((place.as_str(), a_cote), (alice_dit, vec![bob_dit]));
        }
    }
}
