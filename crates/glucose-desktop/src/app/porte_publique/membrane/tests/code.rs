//! CODE-TAPE-1 (🐞 530) — **le code de sa page se tape** : sans lui, rien ne se donne, et Glucose ne le montre pas.

use super::question::{arriver_a_la_porte, demander_la_porte, issue, meta, ouverte, posee};
use super::*;
use crate::agents::publique::oauth::Issue;
use crate::app::porte_publique::acces::{Etape, Pour};
use crate::interactions::question::tests::{entree_n_y_fait_rien, repondre};
use crate::ui::question::{Reponse as Touche, Suite};
use winit::keyboard::{Key, NamedKey};

fn etape(app: &GlucoseApp) -> Option<Etape> {
    match &app.ui.question {
        Some((_, Suite::AccordPublic(e))) => Some(e.etape.clone()),
        _ => None,
    }
}

/// Le code de sa page, et un autre.
fn codes(app: &GlucoseApp) -> (String, String) {
    let Some((_, Suite::AccordPublic(e))) = &app.ui.question else {
        panic!("la question du code");
    };
    let Pour::Demande { code, .. } = &e.pour else {
        panic!("une demande");
    };
    let n: u16 = code.parse().expect("des chiffres");
    (code.clone(), format!("{:03}", (n + 1) % 1000))
}

/// **Sans page sous les yeux, rien à taper** : ni la question ni ses réponses ne disent le code, et « Continuer » reste muet,
/// au doigt comme au clavier, avec des lettres, ou deux chiffres.
#[test]
fn code_530_sans_le_code_rien_ne_se_donne() {
    let mut porte = ouverte("code-530-rien", vec![]);
    let demande = arriver_a_la_porte(&mut porte, meta());
    let (bon, _) = codes(&porte.app);
    let q = posee(&porte.app);
    let dit = format!("{} {} {:?} {:?}", q.titre, q.texte, q.choix, q.precisions);
    let espace: Vec<String> = bon.chars().map(String::from).collect();
    assert!(
        !dit.contains(&bon) && !dit.contains(&espace.join(" ")),
        "{dit}"
    );
    assert!(
        dit.contains("Tu n'en vois pas ? Refuse.") && dit.contains("meta.ai"),
        "{dit}"
    );
    entree_n_y_fait_rien(&mut porte.app);
    for ecrit in ["", "a", "-1", "2"] {
        super::question::ecrire(&mut porte.app, ecrit);
        repondre(&mut porte.app, Touche::Oui);
        porte
            .app
            .touche_de_la_question(&Key::Named(NamedKey::Enter), true, None);
        assert_eq!(
            etape(&porte.app),
            Some(Etape::Code { faux: false }),
            "{ecrit}"
        );
    }
    let champ = posee(&porte.app).champ.as_ref().expect("un champ");
    assert_eq!(champ.texte, "12", "les chiffres seuls");
    assert_eq!(issue(&porte, &demande), Issue::Attente);
}

/// **Le bon mène à la question d'accord, qui ne donne rien encore** ; un quatrième chiffre ne compte pas, et Entrée suffit.
#[test]
fn code_530_le_bon_mene_a_l_accord() {
    let mut porte = ouverte("code-530-bon", vec![]);
    let demande = arriver_a_la_porte(&mut porte, meta());
    let (bon, _) = codes(&porte.app);
    super::question::ecrire(&mut porte.app, &format!("{bon}7"));
    porte
        .app
        .touche_de_la_question(&Key::Named(NamedKey::Enter), true, None);
    assert_eq!(etape(&porte.app), Some(Etape::Accord));
    assert_eq!(posee(&porte.app).eteintes, [Touche::Oui], "aucune membrane");
    assert_eq!(issue(&porte, &demande), Issue::Attente);
}

/// **Faux, il se redit une fois ; faux encore, la demande tombe.** L'adresse peut redemander : se tromper n'est pas refuser.
#[test]
fn code_530_faux_deux_fois_la_demande_tombe() {
    let mut porte = ouverte("code-530-faux", vec![]);
    let demande = arriver_a_la_porte(&mut porte, meta());
    let (_, faux) = codes(&porte.app);
    taper(&mut porte.app, &faux);
    assert_eq!(etape(&porte.app), Some(Etape::Code { faux: true }));
    let q = posee(&porte.app);
    assert!(
        q.texte.starts_with("Ce n'est pas ce code-là."),
        "{}",
        q.texte
    );
    assert_eq!(q.champ.as_ref().expect("un champ").texte, "", "à retaper");
    assert_eq!(issue(&porte, &demande), Issue::Attente);
    taper(&mut porte.app, &faux);
    assert!(porte.app.ui.question.is_none());
    assert_eq!(issue(&porte, &demande), Issue::Refusee);

    arriver_a_la_porte(&mut porte, meta());
    let (bon, faux) = codes(&porte.app);
    taper(&mut porte.app, &faux);
    taper(&mut porte.app, &bon);
    assert_eq!(
        etape(&porte.app),
        Some(Etape::Accord),
        "le second essai compte"
    );
}

/// **« Refuser » dès le code** refuse, et l'adresse se tait (TUES-1).
#[test]
fn code_530_refuser_des_le_code() {
    let mut porte = ouverte("code-530-refus", vec![]);
    let demande = arriver_a_la_porte(&mut porte, meta());
    repondre(&mut porte.app, Touche::Annuler);
    assert_eq!(issue(&porte, &demande), Issue::Refusee);
    demander_la_porte(&mut porte, meta());
    assert!(porte.app.ui.question.is_none());
}
