//! 🐞 420 — Alice restaure un état passé : Bob, dont des blocs ont changé, le lit ; Alice, et qui n'y perd rien, non.

use super::*;

/// Restaure cet état ; si Glucose s'arrête d'abord pour dire ce que les autres y perdraient, une seconde fois.
fn restaurer(g: &mut Dedans, k: usize) {
    g.app.basculer_la_machine();
    for _ in 0..2 {
        g.app.agir_dans_le_temps(TempsIntent::RestaurerLeJalon(k));
        une_image(g);
        let dit = g.app.ui.toast_message().unwrap_or_default();
        if !dit.starts_with("Rien n'est restauré") {
            return;
        }
    }
    panic!("prévenu deux fois, sans rien de neuf");
}

/// Les tours de boucle qu'il faut pour que les comptes arrivent ; ce que l'écran en dit.
fn dit(g: &mut Dedans) -> Option<String> {
    for _ in 0..5000 {
        une_image(g);
        if g.app.attentes.retours.is_empty() {
            let dit = g.app.ui.toast_message().map(str::to_string);
            return dit.filter(|d| d.starts_with("Retour à l'état "));
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("le compte n'est pas venu");
}

/// Bob pose ces textes ; Alice les reçoit au numéro `n`.
fn bob_pose(alice: &mut Dedans, bob: &mut Dedans, n: u64, ids: &[&str]) {
    for id in ids {
        noter(&mut bob.app, id, "de Bob");
        une_image(bob);
    }
    let lettres = partis(bob);
    assert_eq!(lettres.len(), ids.len());
    donner(alice, n, &lettres);
    donner(bob, n, &lettres);
}

#[test]
fn bug_420_un_retour_se_dit_a_qui_y_perd() {
    let (mut alice, mut bob) = alice_et_bob("bug-420-se-dit");
    let k = relue(&alice.app).gestes.len();
    bob_pose(&mut alice, &mut bob, 2, &["b1", "b2"]);
    restaurer(&mut alice, k);
    let lettres = partis(&alice);
    let [_, (_, note)] = &lettres[..] else {
        panic!("le geste puis sa note : {lettres:?}");
    };
    let Corps::Ecrit { texte, .. } = &note.corps else {
        panic!("la note : {note:?}");
    };
    donner(&mut bob, 4, &lettres);
    let phrase = dit(&mut bob).expect("Bob le lit");
    let attendu = format!(
        "{texte}, par Alice : 2 de tes blocs ont changé. Ta version est dans la Time Machine"
    );
    assert!(phrase.starts_with(&attendu), "{phrase}");
    assert_eq!(
        relue(&bob.app).notes.len(),
        1,
        "et la note reste sur le geste"
    );
    donner(&mut alice, 4, &lettres);
    assert_eq!(dit(&mut alice), None, "le sien ne lui apprend rien");
}

/// **Qui n'y perd rien ne lit rien**, et une note écrite sur un geste ordinaire n'est pas un retour.
#[test]
fn bug_420_un_retour_ne_derange_que_qui_y_perd() {
    let (mut alice, mut bob) = alice_et_bob("bug-420-rien");
    bob_pose(&mut alice, &mut bob, 2, &["b1"]);
    let k = relue(&alice.app).gestes.len();
    noter(&mut alice.app, "a1", "d'Alice");
    une_image(&mut alice);
    donner(&mut bob, 3, &partis(&alice));
    restaurer(&mut alice, k);
    let lettres = partis(&alice);
    assert_eq!(lettres.len(), 2, "le geste et sa note");
    donner(&mut bob, 4, &lettres);
    assert_eq!(dit(&mut bob), None);
    assert_eq!(
        relue(&bob.app).notes.len(),
        1,
        "sa Time Machine, elle, le dit"
    );
    let ordinaires = l_ia_d_alice_ecrit(&mut alice);
    donner(&mut bob, 6, &ordinaires);
    assert!(bob.app.attentes.retours.is_empty(), "aucun compte");
}

/// **Ne pas avoir pu compter n'est pas « rien n'a changé »** : le retour se dit quand même.
#[test]
fn bug_420_un_retour_qu_on_ne_peut_pas_compter_se_dit() {
    let (mut alice, mut bob) = alice_et_bob("bug-420-incomptable");
    let k = relue(&alice.app).gestes.len();
    // Son fichier commence ailleurs que son document : son histoire ne se rejoue pas.
    bob.app.disque.depart = Some(glucose_core::types::Project::new("autre"));
    bob_pose(&mut alice, &mut bob, 2, &["b1"]);
    restaurer(&mut alice, k);
    donner(&mut bob, 3, &partis(&alice));
    let phrase = dit(&mut bob).expect("Bob le lit");
    assert!(
        phrase.contains(", par Alice : je n'ai pas pu lire ce qui a changé pour toi."),
        "{phrase}"
    );
}
