//! 🐞 568 : à trois, l'une récrit hors ligne, un autre supprime, la troisième déplace.

use super::tests::{depart, Salle};
use crate::store::journal::Main;
use crate::store::Store;
use crate::types::Annotation;

const T: &str = "main";

const ORDRES: [[usize; 3]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
];

/// Alice, Bob et Chloé voient la note « n ».
fn a_trois() -> (Salle, [Store; 3]) {
    let (mut salle, mut alice, bob) = depart();
    alice.add_annotation(T, Annotation::text("n", 50.0, 500.0, "avant"));
    salle.poster(&mut alice);
    let chloe = salle.rejoindre("c5", true);
    let mut tous = [alice, bob, chloe];
    tout_livrer(&mut salle, &mut tous);
    (salle, tous)
}

/// Tout part et tout arrive, jusqu'à ce que plus rien ne se réponde.
fn tout_livrer(salle: &mut Salle, tous: &mut [Store; 3]) {
    loop {
        let avant = salle.lettres.len();
        for s in tous.iter_mut() {
            salle.livrer(s);
            salle.poster(s);
        }
        if salle.lettres.len() == avant {
            tous.iter_mut().for_each(|s| drop(salle.livrer(s)));
            return;
        }
    }
}

/// Qui lui a remis ce qu'il avait supprimé, et si c'est avec d'autres mots.
fn remis(s: &mut Store) -> Vec<(String, String, bool)> {
    let dits = std::mem::take(&mut s.partage.as_mut().unwrap().remis_par_un_autre);
    dits.into_iter()
        .map(|r| (r.id, nom(&r.par), r.autres_mots))
        .collect()
}

/// Ce qui est parti chez lui sans qu'on ait vu son dernier changement.
fn partis(s: &mut Store) -> Vec<(String, String)> {
    let dits = std::mem::take(&mut s.partage.as_mut().unwrap().supprimes_sans_voir);
    dits.into_iter().map(|d| (d.mots, nom(&d.par))).collect()
}

fn nom(m: &Main) -> String {
    match m {
        Main::Participant { nom, .. } => nom.clone(),
        autre => format!("{autre:?}"),
    }
}

/// **Les mots d'Alice reviennent chez les trois, dans tous les ordres, et Bob apprend pourquoi ce qu'il a supprimé est là.**
#[test]
fn a_trois_568_celui_qui_supprime_apprend_le_retour() {
    for ordre in ORDRES {
        let (mut salle, mut tous) = a_trois();
        tous[0].ecrire_le_texte(T, "n", "mes mots");
        tous[1].remove_annotations(T, &["n"]);
        tous[2].update_annotation(T, "n", |a| a.translate(90.0, 0.0));
        for i in ordre {
            salle.poster(&mut tous[i]);
        }
        tout_livrer(&mut salle, &mut tous);
        let vu = |s: &Store| {
            let n = s.project.boards[0].annotation("n").expect("revenue");
            (n.bounds().left, n.own_text())
        };
        assert_eq!(vu(&tous[0]).1.as_deref(), Some("mes mots"), "{ordre:?}");
        assert_eq!(vu(&tous[0]), vu(&tous[1]), "{ordre:?}");
        assert_eq!(vu(&tous[0]), vu(&tous[2]), "{ordre:?}");
        assert_eq!(
            remis(&mut tous[1]),
            [("n".into(), "A7".into(), true)],
            "{ordre:?}"
        );
        assert!(remis(&mut tous[0]).is_empty() && remis(&mut tous[2]).is_empty());
    }
}

/// **Déplacé d'un côté, supprimé de l'autre** : il reste supprimé, et celle qui le déplaçait lit son nom et par qui, dans les deux
/// ordres. Un vrai glissement aussi : il part par son vecteur, pas par sa place.
#[test]
fn a_trois_568_ce_qu_on_deplacait_se_nomme() {
    for glisse in [false, true] {
        for ordre in [[1, 2], [2, 1]] {
            let (mut salle, mut tous) = a_trois();
            tous[1].remove_annotations(T, &["n"]);
            if glisse {
                tous[2].set_selected_annotation_ids(vec!["n".into()]);
                tous[2].move_selected(T, 90.0, 0.0);
            } else {
                tous[2].update_annotation(T, "n", |a| a.translate(90.0, 0.0));
            }
            for i in ordre {
                salle.poster(&mut tous[i]);
            }
            tout_livrer(&mut salle, &mut tous);
            for s in &tous {
                assert!(s.project.boards[0].annotation("n").is_none());
            }
            let attendu = [("du texte « avant »".to_string(), "K3".to_string())];
            assert_eq!(
                partis(&mut tous[2]),
                attendu,
                "{ordre:?}, glissé : {glisse}"
            );
            assert!(partis(&mut tous[1]).is_empty());
        }
    }
}

/// **Remis exprès, tel qu'il était** : Bob apprend par qui, et rien ne lui dit qu'on y avait écrit.
#[test]
fn a_trois_568_remis_expres_sans_autres_mots() {
    let (mut salle, mut tous) = a_trois();
    let note = tous[0].project.boards[0].annotation("n").cloned().unwrap();
    tous[1].remove_annotations(T, &["n"]);
    tout_livrer(&mut salle, &mut tous);
    assert!(tous[0].project.boards[0].annotation("n").is_none());
    tous[0].add_annotation(T, note);
    tout_livrer(&mut salle, &mut tous);
    assert!(tous[1].project.boards[0].annotation("n").is_some());
    assert_eq!(remis(&mut tous[1]), [("n".into(), "A7".into(), false)]);
    assert!(remis(&mut tous[0]).is_empty() && remis(&mut tous[2]).is_empty());
}

/// Supprimé après avoir été lu, ou des deux côtés : il n'y a rien à dire à personne.
#[test]
fn a_trois_568_lu_ou_supprime_des_deux_cotes_rien_ne_se_dit() {
    for lu in [true, false] {
        let (mut salle, mut tous) = a_trois();
        if lu {
            tous[0].ecrire_le_texte(T, "n", "mes mots");
            tout_livrer(&mut salle, &mut tous);
        } else {
            tous[0].remove_annotations(T, &["n"]);
        }
        tous[1].remove_annotations(T, &["n"]);
        tout_livrer(&mut salle, &mut tous);
        for s in &mut tous {
            assert!(s.project.boards[0].annotation("n").is_none());
            assert!(remis(s).is_empty() && partis(s).is_empty(), "lu : {lu}");
        }
    }
}
