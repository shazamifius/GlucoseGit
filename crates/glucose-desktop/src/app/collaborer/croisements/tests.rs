//! FUSION-132 : la phrase de celui qui perd.

use super::*;
use glucose_core::types::Annotation;

fn clavier() -> Clavier {
    crate::commandes::clavier_de_glucose().0
}

fn projet() -> Project {
    let mut p = Project::new("p");
    let t = Annotation::text(
        "t",
        0.0,
        0.0,
        "Les courses de la semaine prochaine, au marché",
    );
    p.boards[0].annotations.push(t);
    for n in ["a", "b", "c", "d"] {
        p.boards[0]
            .annotations
            .push(Annotation::sticky(n, 0.0, 0.0, n));
    }
    p
}

fn croise(champs: Vec<&'static str>, ici_l_emporte: bool) -> Croisement {
    Croisement {
        rencontre: Rencontre::Conflit("t".into(), champs),
        par: Main::Participant {
            marque: "k3".into(),
            nom: "Bob".into(),
        },
        ici_l_emporte,
    }
}

/// **Celui qui perd** apprend le nœud (sa sorte, ses premiers mots), ce qui a été remplacé, qui
/// l'a fait, et où retrouver l'ancienne valeur. Jamais « le plus récent l'emporte ».
#[test]
fn fusion_132_le_perdant_apprend_le_noeud_le_champ_et_qui() {
    let p = projet();
    let phrase = ce_qui_n_a_pas_tenu(
        &[croise(vec!["color", "width", "height"], false)],
        &p,
        0,
        &clavier(),
    )
    .expect("une phrase");
    assert_eq!(
        phrase,
        "« Bob » a remplacé la couleur et la taille du texte « Les courses de la semaine proc… » : \
         changé en même temps ici. L'ancienne valeur reste dans la Time Machine (Ctrl+H)."
    );
}

/// **Celui qui l'emporte** ne voit rien changer : rien à dire. Le lecteur prime.
#[test]
fn fusion_132_le_gagnant_n_entend_rien_et_le_lecteur_prime() {
    let p = projet();
    assert_eq!(
        ce_qui_n_a_pas_tenu(&[croise(vec!["color"], true)], &p, 0, &clavier()),
        None
    );
    assert_eq!(ce_qui_n_a_pas_tenu(&[], &p, 0, &clavier()), None);
    let lecteur = ce_qui_n_a_pas_tenu(&[croise(vec!["color"], false)], &p, 2, &clavier());
    assert!(lecteur.is_some_and(|l| l.contains("ne fait que regarder")));
}

/// **Beaucoup à la fois** : trois dites, les autres comptées ; un nœud retiré depuis se dit tel.
#[test]
fn fusion_132_au_dela_de_trois_les_autres_se_comptent() {
    let p = projet();
    let mut c: Vec<Croisement> = ["a", "b", "c", "d", "e"]
        .iter()
        .map(|n| Croisement {
            rencontre: Rencontre::Conflit((*n).into(), vec!["x"]),
            ..croise(vec![], false)
        })
        .collect();
    c.push(croise(vec!["text"], false));
    let phrase = ce_qui_n_a_pas_tenu(&c, &p, 0, &clavier()).expect("une phrase");
    assert!(phrase.contains("(et 3 autre(s))"), "{phrase}");
    assert!(phrase.contains("du post-it « a »"), "{phrase}");
    let retire = ce_qui_n_a_pas_tenu(&c[4..5], &p, 0, &clavier()).expect("une phrase");
    assert!(retire.contains("d'un nœud, retiré depuis"), "{retire}");
}
