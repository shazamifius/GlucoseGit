//! **Ce qu'un autre appareil sait lire** (🐞 99, fiche 329) : appris de ses lettres, jamais deviné.

use super::lecteur::Lecteur;
use super::lettre::{Corps, Lettre};
use crate::persist::DOCUMENT_VERSION;
use crate::store::journal::Main;

fn selection() -> Corps {
    Corps::Selection {
        tableau: "main".into(),
        ids: Vec::new(),
        en_tout: 0,
        age: 0,
    }
}

fn curseur() -> Corps {
    Corps::Curseur {
        tableau: "main".into(),
        x: 0.0,
        y: 0.0,
    }
}

/// L'annonce se relit telle qu'écrite, au plus petit schéma : la beta.6 la reçoit comme un
/// curseur qu'elle ne sait pas lire, et la jette.
#[test]
fn l_annonce_se_relit_au_plus_petit_schema() {
    let l = Lettre {
        marque: "m".into(),
        appareil: String::new(),
        nom: "Téléphone".into(),
        couleur: 2,
        main: Main::Humain,
        corps: Corps::Lecture {
            jusqu_au_schema: DOCUMENT_VERSION,
        },
    };
    let octets = l.ecrire();
    assert_eq!(Lettre::schema_de(&octets), Some(6));
    assert_eq!(Lettre::lire(&octets).expect("elle se relit"), l);
}

/// **Un appareil qui ne s'est pas dit** (la beta.6 : ses curseurs et ses gestes seulement) : on
/// sait qu'il lit le plancher, rien au-delà — ni oui, ni non.
#[test]
fn qui_ne_s_est_pas_dit_lit_le_plancher_et_le_reste_est_inconnu() {
    let l = Lecteur::default().apprendre(&curseur());
    assert_eq!(l.lit(6), Some(true));
    assert_eq!(l.lit(7), None);
    assert_eq!(l.lit(15), None);
}

/// **Une sélection sans annonce avant elle** : une beta.7 à 12, qui lit jusqu'au 15 exactement.
#[test]
fn une_selection_sans_annonce_trahit_une_beta_7_a_12() {
    let l = Lecteur::default()
        .apprendre(&curseur())
        .apprendre(&selection());
    assert_eq!(l, Lecteur::JusquA(15));
    assert_eq!(l.lit(15), Some(true));
    assert_eq!(l.lit(16), Some(false));
}

/// **Une annonce** dit tout, et la sélection qui la suit n'y change rien.
#[test]
fn l_annonce_prime_sur_la_selection_qui_la_suit() {
    let l = Lecteur::default()
        .apprendre(&Corps::Lecture {
            jusqu_au_schema: 16,
        })
        .apprendre(&selection());
    assert_eq!(l, Lecteur::JusquA(16));
    assert_eq!(l.lit(16), Some(true));
    assert_eq!(l.lit(17), Some(false));
}
