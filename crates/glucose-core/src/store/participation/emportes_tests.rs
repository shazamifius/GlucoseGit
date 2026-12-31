//! 🐞 397 : ce que ma suppression a emporté sans que je le sache revient quand je me reprends, et rien d'autre.

use crate::hasard::Hasard;
use crate::store::participation::rideau_retour::deux_tours;
use crate::store::participation::rideau_singe::remonter;
use crate::store::participation::sautees::perdre;
use crate::store::participation::tests::{depart, Salle};
use crate::store::Store;
use crate::types::{Annotation, CanvasFolder, Grille, Texte};

/// Quand Bob reçoit ce qu'Alice a écrit.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Quand {
    /// Numéroté avant sa suppression, reçu avant qu'il se reprenne.
    AvantLaReprise,
    /// Numéroté avant sa suppression, reçu après qu'il s'est repris.
    ApresLaReprise,
    /// Numéroté entre sa suppression et sa reprise : Alice n'avait pas encore vu l'onglet partir.
    Entre,
    /// La même, et Bob le reçoit avant de se reprendre.
    EntreEtRecu,
}

const TOUS: [Quand; 4] = [
    Quand::AvantLaReprise,
    Quand::ApresLaReprise,
    Quand::Entre,
    Quand::EntreEtRecu,
];

/// Bob supprime pendant qu'Alice écrit, puis se reprend ; tout arrive chez les deux.
fn jouer(
    (salle, alice, bob): (&mut Salle, &mut Store, &mut Store),
    quand: Quand,
    ecrit: &dyn Fn(&mut Store),
    supprime: &dyn Fn(&mut Store),
    se_reprend: &dyn Fn(&mut Store),
) {
    ecrit(alice);
    let entre = matches!(quand, Quand::Entre | Quand::EntreEtRecu);
    if !entre {
        salle.poster(alice);
    }
    supprime(bob);
    salle.poster(bob);
    if entre {
        salle.poster(alice);
    }
    if matches!(quand, Quand::AvantLaReprise | Quand::EntreEtRecu) {
        salle.livrer(bob);
    }
    se_reprend(bob);
    salle.poster(bob);
    deux_tours(salle, &mut [alice, bob]);
    let dit = |s: &Store| format!("{:?}", s.project.boards);
    assert_eq!(dit(alice), dit(bob), "{quand:?} : les deux écrans");
}

/// Tous les nœuds de ce nom, où qu'ils soient : ce qu'ils disent.
fn dits(s: &Store, id: &str) -> Vec<String> {
    let notes = s.project.boards.iter().flat_map(|b| &b.annotations);
    let texte = |a: &Annotation| match a {
        Annotation::Text { text, .. } => text.clone(),
        _ => String::new(),
    };
    notes.filter(|a| a.id() == id).map(texte).collect()
}

fn poser(s: &mut Store, tableau: &str, id: &str, texte: &str) {
    s.add_annotation(tableau, Annotation::text(id, 0.0, 0.0, texte));
}

fn recrire(s: &mut Store, tableau: &str, id: &str, neuf: &str) {
    s.update_annotation(tableau, id, |a| {
        if let Annotation::Text { text, .. } = a {
            *text = neuf.into();
        }
    });
}

fn se_reprendre(s: &mut Store) {
    assert!(s.undo());
}

/// Un onglet que les deux connaissent, avec deux textes.
fn avec_un_onglet() -> (Salle, Store, Store, String) {
    let (mut salle, mut alice, mut bob) = depart();
    let b = alice.add_board("B");
    poser(&mut alice, &b, "un", "un");
    poser(&mut alice, &b, "deux", "deux");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    (salle, alice, bob, b)
}

#[test]
fn emporte_7_l_onglet_rendu_porte_ce_que_l_autre_y_ecrivait() {
    for quand in TOUS {
        let (mut salle, mut alice, mut bob, b) = avec_un_onglet();
        jouer(
            (&mut salle, &mut alice, &mut bob),
            quand,
            &|s| {
                poser(s, &b, "neuf", "neuf");
                recrire(s, &b, "un", "un, récrit");
                s.remove_annotations(&b, &["deux"]);
            },
            &|s| assert!(s.try_remove_board(&b).is_ok()),
            &se_reprendre,
        );
        assert_eq!(dits(&bob, "neuf"), ["neuf"], "{quand:?} : posé");
        assert_eq!(dits(&bob, "un"), ["un, récrit"], "{quand:?} : récrit");
        assert!(dits(&bob, "deux").is_empty(), "{quand:?} : elle l'a effacé");
    }
}

/// Un dossier dans un dossier : Alice écrit au fond.
#[test]
fn emporte_8_le_dossier_rendu_porte_ce_que_l_autre_ecrivait_au_fond() {
    for quand in TOUS {
        let (mut salle, mut alice, mut bob) = depart();
        let main = alice.project.boards[0].id.clone();
        let mut fond = main.clone();
        for nom in ["d1", "d2"] {
            let mut dossier = CanvasFolder::new(nom, nom, "");
            (dossier.x, dossier.y) = (5000.0, 5000.0);
            alice.create_folder(&fond, dossier);
            let la = alice.project.boards.iter().find(|b| b.id == fond);
            fond = la.unwrap().folders[0].child_board_id.clone();
        }
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        jouer(
            (&mut salle, &mut alice, &mut bob),
            quand,
            &|s| poser(s, &fond, "neuf", "neuf"),
            &|s| s.remove_folders(&main, &["d1"]),
            &se_reprendre,
        );
        assert_eq!(dits(&bob, "neuf"), ["neuf"], "{quand:?}");
    }
}

/// Un texte seul : ce qu'Alice y tapait pendant que Bob le supprimait.
#[test]
fn emporte_9_le_texte_rendu_dit_ce_que_l_autre_y_tapait() {
    for quand in TOUS {
        let (mut salle, mut alice, mut bob, b) = avec_un_onglet();
        jouer(
            (&mut salle, &mut alice, &mut bob),
            quand,
            &|s| recrire(s, &b, "un", "un, récrit"),
            &|s| s.remove_annotations(&b, &["un"]),
            &se_reprendre,
        );
        assert_eq!(dits(&bob, "un"), ["un, récrit"], "{quand:?}");
    }
}

/// Bob remonte dans la Time Machine au lieu de faire `Ctrl+Z`.
#[test]
fn emporte_10_l_onglet_rendu_par_la_time_machine_aussi() {
    for quand in TOUS {
        let (mut salle, mut alice, mut bob, b) = avec_un_onglet();
        let passe = bob.project.clone();
        jouer(
            (&mut salle, &mut alice, &mut bob),
            quand,
            &|s| poser(s, &b, "neuf", "neuf"),
            &|s| assert!(s.try_remove_board(&b).is_ok()),
            &|s| remonter(s, &passe),
        );
        assert_eq!(dits(&bob, "neuf"), ["neuf"], "{quand:?}");
    }
}

/// Bob se reprend, refait sa suppression, se reprend encore : rien ne se perd en route, rien ne naît deux fois.
#[test]
fn emporte_11_se_reprendre_deux_fois_ne_perd_rien() {
    for quand in TOUS {
        let (mut salle, mut alice, mut bob, b) = avec_un_onglet();
        jouer(
            (&mut salle, &mut alice, &mut bob),
            quand,
            &|s| poser(s, &b, "neuf", "neuf"),
            &|s| assert!(s.try_remove_board(&b).is_ok()),
            &|s| assert!(s.undo() && s.redo() && s.undo()),
        );
        assert_eq!(dits(&bob, "neuf"), ["neuf"], "{quand:?}");
    }
}

/// Le texte qu'il a reçu revient avec l'onglet, tout de suite : la salle peut être loin.
#[test]
fn emporte_13_ce_qui_est_deja_arrive_revient_sans_attendre_la_salle() {
    let (mut salle, mut alice, mut bob, b) = avec_un_onglet();
    poser(&mut alice, &b, "neuf", "neuf");
    salle.poster(&mut alice);
    assert!(bob.try_remove_board(&b).is_ok());
    salle.livrer(&mut bob);
    se_reprendre(&mut bob);
    assert_eq!(dits(&bob, "neuf"), ["neuf"]);
}

/// Alice et Bob suppriment le même texte ; Bob se reprend : il le voulait, il revient.
#[test]
fn emporte_14_ce_que_les_deux_ont_supprime_revient_a_qui_se_reprend() {
    for quand in TOUS {
        let (mut salle, mut alice, mut bob, b) = avec_un_onglet();
        jouer(
            (&mut salle, &mut alice, &mut bob),
            quand,
            &|s| s.remove_annotations(&b, &["un"]),
            &|s| s.remove_annotations(&b, &["un"]),
            &se_reprendre,
        );
        assert_eq!(dits(&bob, "un"), ["un"], "{quand:?}");
    }
}

/// Tout ce que chaque tableau porte, un nœud par ligne. Sans l'ordre de la pile : de deux nœuds posés au même instant, rien ne dit
/// lequel est dessus, sinon que c'est le même chez les deux ([`jouer`] le vérifie).
/// `copies` : avec les versions posées à côté (🐞 566). Si la salle a numéroté la suppression avant les mots d'Alice, ils n'y ont rien
/// recouvert, et la copie peut manquer (fiche 722 § 4) : on ne la compare pas.
fn contenus(s: &Store, copies: bool) -> Vec<String> {
    let mut tout = Vec::new();
    for b in &s.project.boards {
        let siens = (b.annotations.iter()).filter(|x| copies || !x.id().starts_with("cote-"));
        tout.extend(siens.map(|x| format!("{} {x:?}", b.id)));
        tout.extend(b.panels.iter().map(|x| format!("{} {x:?}", b.id)));
        tout.extend(b.storyboards.iter().map(|x| format!("{} {x:?}", b.id)));
        tout.extend(b.folders.iter().map(|x| format!("{} {x:?}", b.id)));
    }
    tout.sort();
    tout
}

/// Ce que quelqu'un fait chez lui.
type Joue<'a> = &'a dyn Fn(&mut Store);

/// **Supprimer puis se reprendre ne change rien** à ce que les deux auraient eu sans cela.
fn comme_si_de_rien(
    depart: &dyn Fn() -> (Salle, Store, Store),
    (bob_avant, ecrit): (Joue, Joue),
    supprime: &dyn Fn(&mut Store),
) {
    for quand in TOUS {
        let fin = |supprime: &dyn Fn(&mut Store), se_reprend: &dyn Fn(&mut Store)| {
            let (mut salle, mut alice, mut bob) = depart();
            // Rien n'est encore parti de chez Bob : Alice est numérotée avant lui.
            bob_avant(&mut bob);
            let trio = (&mut salle, &mut alice, &mut bob);
            jouer(trio, quand, ecrit, supprime, se_reprend);
            let suit = matches!(quand, Quand::AvantLaReprise | Quand::ApresLaReprise);
            contenus(&bob, suit)
        };
        let sans = fin(&|_| {}, &|_| {});
        let avec = fin(supprime, &se_reprendre);
        let seuls = |a: &[String], b: &[String]| -> Vec<String> {
            a.iter().filter(|x| !b.contains(x)).cloned().collect()
        };
        assert_eq!(seuls(&avec, &sans), seuls(&sans, &avec), "{quand:?}");
    }
}

/// Un onglet, un storyboard de trois cases dedans ; le nom de l'onglet, du storyboard et des cases.
fn avec_un_storyboard() -> (Salle, Store, Store, (String, String, Vec<String>)) {
    let (mut salle, mut alice, mut bob, b) = avec_un_onglet();
    let sb = alice.poser_le_storyboard(&b, Grille::default(), (3000.0, 0.0));
    let sb = sb.expect("un storyboard");
    while alice.cases(&b, &sb).len() < 3 {
        alice.ajouter_une_case(&b, &sb);
    }
    let cases = alice.cases(&b, &sb).iter().map(|c| c.id.clone()).collect();
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    (salle, alice, bob, (b, sb, cases))
}

/// Alice écrit dans une case pendant que Bob supprime la case, le storyboard ou l'onglet.
#[test]
fn emporte_15_le_storyboard_rendu_porte_ce_que_l_autre_y_ecrivait() {
    let (_, _, _, (b, sb, cases)) = avec_un_storyboard();
    let depart = || {
        let (salle, alice, bob, noms) = avec_un_storyboard();
        assert_eq!(
            noms,
            (b.clone(), sb.clone(), cases.clone()),
            "les mêmes noms"
        );
        (salle, alice, bob)
    };
    let ecrit = |s: &mut Store| {
        s.ecrire_dans_la_case(&b, &cases[1], Texte::Description, "elle court");
        s.regler_la_duree_du_storyboard((&b, &sb), 4321);
    };
    let gestes: [&dyn Fn(&mut Store); 3] = [
        &|s| s.retirer_la_case(&b, &cases[1]),
        &|s| s.effacer_le_storyboard(&b, &sb),
        &|s| assert!(s.try_remove_board(&b).is_ok()),
    ];
    for supprime in gestes {
        comme_si_de_rien(&depart, (&|_| {}, &ecrit), supprime);
    }
}

/// Bob avait lui-même récrit le texte, juste avant de tout supprimer : ses mots d'alors restent les derniers.
#[test]
fn emporte_16_mes_mots_d_avant_la_suppression_restent_les_derniers() {
    let (_, _, _, b) = avec_un_onglet();
    let depart = || {
        let (salle, alice, bob, _) = avec_un_onglet();
        (salle, alice, bob)
    };
    let bob_avant = |s: &mut Store| recrire(s, &b, "un", "ceux de Bob");
    let ecrit = |s: &mut Store| recrire(s, &b, "un", "ceux d'Alice");
    comme_si_de_rien(&depart, (&bob_avant, &ecrit), &|s| {
        assert!(s.try_remove_board(&b).is_ok());
    });
}

/// Un geste d'Alice ou de Bob dans l'onglet, au hasard : ce qu'il fait, et sur quoi.
type Geste = (usize, usize, usize);

fn un_geste(
    s: &mut Store,
    (quoi, ou, n): Geste,
    (b, sb, cases): &(String, String, Vec<String>),
    qui: &str,
) {
    let texte = ["un", "deux"][ou % 2];
    let case = &cases[ou % cases.len()];
    let mot = format!("{qui}-{n}");
    match quoi {
        0 => poser(s, b, &mot, &mot),
        1 => recrire(s, b, texte, &mot),
        2 => s.update_annotation(b, texte, |a| {
            if let Annotation::Text { x, .. } = a {
                *x += 1000.0 * (n + 1) as f64;
            }
        }),
        3 => s.ecrire_dans_la_case(b, case, Texte::Description, &mot),
        4 => s.ecrire_dans_la_case(b, case, Texte::Champ(0), &mot),
        5 => s.regler_la_duree(b, case, Some(100 + n as u32)),
        _ => s.regler_la_duree_du_storyboard((b, sb), 2000 + n as u32),
    }
}

/// **Au hasard : supprimer puis se reprendre ne change rien**, quoi que chacun ait écrit, et quoi que Bob supprime.
#[test]
fn emporte_17_au_hasard_supprimer_puis_se_reprendre_ne_change_rien() {
    let noms = avec_un_storyboard().3;
    let depart = || {
        let (salle, alice, bob, _) = avec_un_storyboard();
        (salle, alice, bob)
    };
    let mut h = Hasard::de(397);
    let combien = std::env::var("PARTIES").map_or(300, |n| n.parse().expect("PARTIES=nombre"));
    for _ in 0..combien {
        let mut tirer =
            |n: usize| -> Vec<Geste> { (0..n).map(|n| (h.sous(7), h.sous(6), n)).collect() };
        let (d_alice, de_bob) = (tirer(4), tirer(3));
        let (quoi, ou) = (h.sous(4), h.sous(6));
        let tous = |s: &mut Store, gestes: &[Geste], qui: &str| {
            for g in gestes {
                un_geste(s, *g, &noms, qui);
            }
        };
        let (b, sb, cases) = &noms;
        println!("Alice {d_alice:?}, Bob {de_bob:?}, puis supprime {quoi} {ou}");
        comme_si_de_rien(
            &depart,
            (&|s| tous(s, &de_bob, "b"), &|s| tous(s, &d_alice, "a")),
            &|s| match quoi {
                0 => assert!(s.try_remove_board(b).is_ok()),
                1 => s.effacer_le_storyboard(b, sb),
                2 => s.retirer_la_case(b, &cases[ou % cases.len()]),
                _ => s.remove_annotations(b, &[["un", "deux"][ou % 2]]),
            },
        );
    }
}

#[path = "emportes_au_passe_tests.rs"]
mod au_passe;

/// **Perdues en route, ma suppression ou ma reprise repartent sous un autre nom** (🐞 421) : ce qu'elle a emporté revient encore.
#[test]
fn emporte_421_perdue_en_route_la_reprise_rend_ce_que_l_autre_ecrivait() {
    for reprise_perdue in [false, true] {
        let (mut salle, mut alice, mut bob, b) = avec_un_onglet();
        assert!(bob.try_remove_board(&b).is_ok());
        if reprise_perdue {
            salle.poster(&mut bob);
        } else {
            perdre(&mut salle, &mut bob);
        }
        poser(&mut alice, &b, "neuf", "neuf");
        recrire(&mut alice, &b, "un", "un, récrit");
        salle.poster(&mut alice);
        if reprise_perdue {
            se_reprendre(&mut bob);
            perdre(&mut salle, &mut bob);
        } else {
            salle.poster(&mut bob);
            assert!(bob.undo() && bob.undo(), "le petit geste, puis l'onglet");
        }
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        for (qui, s) in [("Alice", &alice), ("Bob", &bob)] {
            assert_eq!(dits(s, "neuf"), ["neuf"], "{qui}, {reprise_perdue}");
            assert_eq!(dits(s, "un"), ["un, récrit"], "{qui}, {reprise_perdue}");
        }
    }
}

/// **Ma reprise perdue puis arrivée, c'est fini** : ce que nous changeons ensuite va au dernier qui l'a dit, comme partout.
#[test]
fn emporte_421_une_reprise_perdue_puis_arrivee_n_attend_plus_rien() {
    let (mut salle, mut alice, mut bob, b) = avec_un_onglet();
    assert!(bob.try_remove_board(&b).is_ok());
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    se_reprendre(&mut bob);
    perdre(&mut salle, &mut bob);
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    recrire(&mut alice, &b, "un", "d'Alice");
    salle.poster(&mut alice);
    recrire(&mut bob, &b, "un", "de Bob");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    for (qui, s) in [("Alice", &alice), ("Bob", &bob)] {
        assert_eq!(dits(s, "un"), ["de Bob"], "{qui}");
    }
    assert!(bob
        .partage
        .as_ref()
        .is_some_and(|p| p.emportes.0.is_empty()));
}
