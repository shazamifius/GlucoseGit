//! FUSION-132 (🐞 132, fiche 366) : deux mains sur le même nœud, par la salle simulée. Ce qui a
//! changé des deux côtés sur deux champs reste ; le même champ, un seul gagne partout, et celui qui
//! perd le sait ; un geste gardé hors ligne finit comme s'il était parti à temps.

use super::tests::{depart, Salle};
use super::*;
use crate::store::journal::partage::Rencontre;
use crate::types::Annotation;

const T: &str = "main";

/// Alice pose un texte ; tous l'ont.
fn avec_un_texte() -> (Salle, Store, Store) {
    let (mut salle, mut alice, mut bob) = depart();
    alice.add_annotation(T, Annotation::text("t", 0.0, 300.0, "avant"));
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    (salle, alice, bob)
}

fn ecrire(s: &mut Store, mots: &str) {
    s.update_annotation(T, "t", |a| {
        if let Annotation::Text { text, .. } = a {
            *text = mots.into();
        }
    });
}

fn elargir(s: &mut Store, largeur: f64) {
    s.update_annotation(T, "t", |a| {
        if let Annotation::Text { width, .. } = a {
            *width = Some(largeur);
        }
    });
}

fn colorer(s: &mut Store, couleur: &str) {
    s.update_annotation(T, "t", |a| {
        if let Annotation::Text { color, .. } = a {
            *color = Some(couleur.into());
        }
    });
}

fn le_texte(s: &Store) -> (String, Option<f64>, Option<String>) {
    let t = s.project.boards[0]
        .annotations
        .iter()
        .find(|a| a.id() == "t");
    match t {
        Some(Annotation::Text {
            text, width, color, ..
        }) => (text.clone(), *width, color.clone()),
        _ => panic!("le texte"),
    }
}

/// **Alice écrit pendant que Bob élargit** : les deux restent, chez les deux, dans les deux ordres
/// de la salle — et ce n'est un conflit pour personne. Avant FUSION-132, le geste numéroté le
/// dernier remettait le nœud entier : le texte d'Alice disparaissait.
#[test]
fn fusion_132_ecrire_et_elargir_en_meme_temps_les_deux_restent() {
    for alice_d_abord in [true, false] {
        let (mut salle, mut alice, mut bob) = avec_un_texte();
        ecrire(&mut alice, "le texte d'Alice");
        elargir(&mut bob, 500.0);
        if alice_d_abord {
            salle.poster(&mut alice);
            salle.poster(&mut bob);
        } else {
            salle.poster(&mut bob);
            salle.poster(&mut alice);
        }
        let chez_alice = salle.croiser(&mut alice);
        let chez_bob = salle.croiser(&mut bob);
        let attendu = ("le texte d'Alice".to_string(), Some(500.0), None);
        assert_eq!(
            (le_texte(&alice), le_texte(&bob)),
            (attendu.clone(), attendu)
        );
        assert_eq!(alice.project.boards, bob.project.boards);
        assert!(
            chez_alice.is_empty() && chez_bob.is_empty(),
            "{chez_alice:?} {chez_bob:?}"
        );
    }
}

/// **La même couleur, des deux côtés** : la salle numérote Alice, puis Bob ; le rouge de Bob gagne
/// partout. Alice, qui perd, l'apprend — la couleur, et de qui ; Bob sait que son geste a pris le
/// pas sur celui d'Alice.
#[test]
fn fusion_132_le_meme_champ_un_seul_gagne_et_le_perdant_le_sait() {
    let (mut salle, mut alice, mut bob) = avec_un_texte();
    colorer(&mut alice, "#0000ff");
    colorer(&mut bob, "#ff0000");
    salle.poster(&mut alice);
    salle.poster(&mut bob);
    let chez_alice = salle.croiser(&mut alice);
    let chez_bob = salle.croiser(&mut bob);
    assert_eq!(le_texte(&alice).2.as_deref(), Some("#ff0000"));
    assert_eq!(alice.project.boards, bob.project.boards);
    let conflit = Rencontre::Conflit("t".into(), vec!["color"]);
    let perdu = (chez_alice.iter()).find(|c| c.rencontre == conflit && !c.ici_l_emporte);
    assert!(
        matches!(perdu.map(|c| &c.par), Some(Main::Participant { marque, .. }) if marque == "k3"),
        "{chez_alice:?}"
    );
    assert!(
        chez_bob.iter().all(|c| c.ici_l_emporte),
        "Bob n'a rien perdu : {chez_bob:?}"
    );
}

/// **Un geste gardé hors ligne** (la connexion d'Alice tombée, sa lettre attend) **finit comme s'il
/// était parti à temps** : le même canevas, et les mêmes croisements chez Bob, que si la salle
/// avait reçu les deux gestes en même temps dans cet ordre.
#[test]
fn fusion_132_un_geste_hors_ligne_au_retour_meme_issue_que_connecte() {
    let issue = |hors_ligne: bool| {
        let (mut salle, mut alice, mut bob) = avec_un_texte();
        ecrire(&mut alice, "écrit hors ligne");
        colorer(&mut alice, "#0000ff");
        alice.partager_les_gestes();
        let gardees = alice.prendre_les_sortants();
        elargir(&mut bob, 500.0);
        colorer(&mut bob, "#ff0000");
        salle.poster(&mut bob);
        if hors_ligne {
            salle.livrer(&mut bob); // Bob voit son geste confirmé, Alice est coupée.
        }
        for s in gardees {
            let n = salle.lettres.len() as u64 + 1;
            salle.lettres.push((n, s));
        }
        let chez_alice = salle.croiser(&mut alice);
        let chez_bob = salle.croiser(&mut bob);
        assert_eq!(alice.project.boards, bob.project.boards, "{hors_ligne}");
        (le_texte(&bob), chez_alice, chez_bob)
    };
    let connecte = issue(false);
    let attendu = (
        "écrit hors ligne".to_string(),
        Some(500.0),
        Some("#0000ff".to_string()),
    );
    assert_eq!(connecte.0, attendu);
    assert_eq!(issue(true), connecte);
    let perdu = (connecte.2.iter()).any(|c| !c.ici_l_emporte);
    assert!(perdu, "Bob perd sa couleur et le sait : {:?}", connecte.2);
}

/// Alice hors ligne, Bob dans la salle : chacun `changer` le texte « t » ; Alice revient. Rend
/// combien de nœuds elle a ensuite.
fn revenir_croise(changer: fn(&mut Store, &str)) -> usize {
    let (mut salle, mut alice, mut bob) = avec_un_texte();
    let retenu = salle.lettres.len() as u64;
    alice.quitter_le_partage();
    changer(&mut bob, "#f87171");
    salle.poster(&mut bob);
    changer(&mut alice, "#60a5fa");
    let croises = super::tests::revenir(&salle, &mut alice, Some(retenu));
    assert_eq!(croises, Some(vec!["t".to_string()]), "un croisé");
    alice.project.boards[0].annotations.len()
}

/// **Au retour, seul un texte perdu pose un double** (fiche 370) : des
/// heures de texte hors ligne valent mieux en double nommé qu'en perte ; une couleur perdue se
/// dit, sans double.
#[test]
fn revenir_370_seul_un_texte_perdu_pose_un_double() {
    assert_eq!(revenir_croise(ecrire), 2, "le texte d'ici posé à côté");
    assert_eq!(
        revenir_croise(colorer),
        1,
        "une couleur perdue, sans double"
    );
}

/// **Un texte que j'ai vidé, qu'un autre a récrit** (🐞 449) : le sien reste, et aucun bloc vide ne se pose à côté.
#[test]
fn revenir_449_un_texte_vide_ne_pose_rien_a_cote() {
    let vider =
        |s: &mut Store, qui: &str| ecrire(s, if qui == "#60a5fa" { " " } else { "le sien" });
    assert_eq!(revenir_croise(vider), 1, "aucun bloc vide");
}
