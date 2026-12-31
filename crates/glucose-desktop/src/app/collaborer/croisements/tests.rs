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
         changé en même temps ici. La version d'ici reste dans la Time Machine (Ctrl+H)."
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
    assert!(phrase.contains("(et 3 autres)"), "{phrase}");
    assert!(phrase.contains("du post-it « a »"), "{phrase}");
    let retire = ce_qui_n_a_pas_tenu(&c[4..5], &p, 0, &clavier()).expect("une phrase");
    assert!(retire.contains("de ce qui a été retiré depuis"), "{retire}");
}

/// **MOTS-410** : un nœud revenu se nomme, plusieurs se comptent, un même nœud revenu deux fois compte pour un.
#[test]
fn mots_410_ce_qui_est_revenu_se_nomme_ou_se_compte() {
    let mut p = projet();
    let m = Annotation::membrane("m", 0.0, 0.0, 9.0, 9.0);
    p.boards[0].annotations.push(m);
    let de = |id: &str, nom: &str| {
        let (marque, nom) = (nom.into(), nom.into());
        (id.to_string(), Main::Participant { marque, nom })
    };
    let dit = |r: &[(String, Main)]| ce_qui_est_revenu(r, &p).unwrap_or_default();
    assert_eq!(ce_qui_est_revenu(&[], &p), None);
    assert_eq!(
        dit(&[de("t", "Bob"), de("t", "Bob")]),
        "« Bob » a supprimé le texte « Les courses de la semaine proc… » sans avoir vu tes derniers mots : il est revenu, avec eux."
    );
    assert_eq!(
        dit(&[de("m", "Bob")]),
        "« Bob » a supprimé la membrane sans avoir vu tes derniers mots : elle est revenue, avec eux."
    );
    let deux = dit(&[de("a", "Bob"), de("b", "Bob"), de("t", "Léa")]);
    assert!(deux.starts_with("« Bob » a supprimé 2 blocs"), "{deux}");
    assert!(deux.contains("\n« Léa » a supprimé le texte"), "{deux}");
}

/// **ONGLET-412** : l'onglet supprimé se nomme, un dossier aussi, et la phrase dit où retrouver ses mots.
#[test]
fn onglet_412_supprime_il_se_nomme_et_dit_ou_sont_les_mots() {
    let perdu = |nom: &str, dossier| OngletPerdu {
        id: nom.into(),
        nom: nom.into(),
        dossier,
        par: Main::Participant {
            marque: "b0b".into(),
            nom: "Bob".into(),
        },
    };
    assert_eq!(ce_qui_est_supprime(&[], &clavier()), None);
    let dit = ce_qui_est_supprime(
        &[perdu("idées", false), perdu("plus loin", true)],
        &clavier(),
    );
    assert_eq!(
        dit.unwrap(),
        "« Bob » a supprimé le tableau « idées », où tu écrivais. Tes mots sont dans la Time Machine (Ctrl+H).\n\
         « Bob » a supprimé le dossier « plus loin », où tu écrivais. Tes mots sont dans la Time Machine (Ctrl+H)."
    );
}

/// **La version posée à côté se dit** (🐞 566), par ses propres mots ; retirée depuis, non.
#[test]
fn recouvert_566_la_version_a_cote_se_dit() {
    let p = projet();
    assert_eq!(ce_qui_est_a_cote(&[], &p), None);
    assert_eq!(ce_qui_est_a_cote(&["partie".into()], &p), None);
    assert_eq!(
        ce_qui_est_a_cote(&["t".into(), "partie".into()], &p).as_deref(),
        Some(
            "Un même texte a été changé des deux côtés, sans se voir. Rien n'est perdu : le texte « Les courses de la semaine \
             proc… » est posé à côté."
        )
    );
    let deux = ce_qui_est_a_cote(&["t".into(), "a".into()], &p).expect("une phrase");
    assert!(deux.starts_with("2 textes ont été changés"), "{deux}");
}
