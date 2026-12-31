//! **Deux appareils étalent la même minimisée** (🐞 383) : ce qu'elle portait va à sa place une fois, pas deux.

use super::super::sautees::perdre;
use super::super::tests::{depart, Salle};
use crate::geometry::Rect;
use crate::store::journal::{Edit, Slot};
use crate::store::Store;
use crate::types::{Annotation, MembraneMode};

const T: &str = "main";
const NOEUDS: [&str; 4] = ["une", "deux", "voisine", "loin"];

fn boites(s: &Store) -> Vec<Rect> {
    let boite = |id: &str| s.project.annotation(T, id).expect(id).bounds();
    NOEUDS.map(boite).to_vec()
}

fn note(id: &str, (x, y): (f64, f64), dans: Option<&str>) -> Annotation {
    let mut a = Annotation::text(id, x, y, "des mots");
    if let Annotation::Text { width, height, .. } = &mut a {
        (*width, *height) = (Some(600.0), Some(200.0));
    }
    a.set_membrane_id(dans.map(str::to_string));
    a
}

/// Telles quelles : posées par une main, elles choisiraient leur membrane.
fn poser(s: &mut Store, nes: Vec<Annotation>) {
    let rang = s.board(T).expect("là").annotations.len();
    let edits: Vec<_> = (nes.into_iter().enumerate())
        .map(|(k, a)| Edit::Annotation {
            board: T.into(),
            slot: Slot::inserted(rang + k, a),
        })
        .collect();
    assert!(edits.iter().all(|e| e.apply(&mut s.project)));
    s.record_as_one_gesture(edits);
}

/// Deux notes loin du coin de leur minimisée, une voisine tout près, une autre au loin.
fn scene() -> (Salle, Vec<Store>) {
    let (mut salle, mut alice, bob) = depart();
    let mut m = Annotation::membrane("m", 0.0, 0.0, 300.0, 200.0);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Minimized;
    }
    let nes = [
        m,
        note("une", (1500.0, 900.0), Some("m")),
        note("deux", (1500.0, 1200.0), Some("m")),
        note("voisine", (320.0, 0.0), None),
        note("loin", (9000.0, 0.0), None),
    ];
    poser(&mut alice, nes.to_vec());
    let mut tous = vec![alice, bob];
    finir(&mut salle, &mut tous);
    assert_eq!(boites(&tous[1])[0].left, 1500.0, "la scène");
    (salle, tous)
}

fn finir(salle: &mut Salle, tous: &mut [Store]) {
    for _ in 0..4 {
        tous.iter_mut().for_each(|s| salle.poster(s));
        tous.iter_mut().for_each(|s| drop(salle.livrer(s)));
    }
    assert_eq!(boites(&tous[1]), boites(&tous[0]), "les écrans diffèrent");
}

fn etirer(s: &mut Store) {
    s.begin_live_edit();
    s.changer_le_mode("m", MembraneMode::Stretched)
        .expect("étirée");
    s.etirer_pour_contenir(T, "m", &mut Vec::new());
    s.end_live_edit();
}

fn glisser(s: &mut Store, id: &str, dx: f64) {
    s.begin_live_edit();
    s.clear_selection();
    s.select_annotation(id.into(), false);
    s.move_selected(T, dx, 0.0);
    s.end_live_edit();
}

#[test]
fn etaler_383_deux_suppressions() {
    let (mut salle, mut tous) = scene();
    tous[0].remove_annotations(T, &["m"]);
    let voulu = boites(&tous[0]);
    tous[1].remove_annotations(T, &["m"]);
    assert_eq!(boites(&tous[1]), voulu);
    finir(&mut salle, &mut tous);
    assert_eq!(boites(&tous[0]), voulu);
}

#[test]
fn etaler_383_deux_etirements() {
    let (mut salle, mut tous) = scene();
    etirer(&mut tous[0]);
    let voulu = boites(&tous[0]);
    etirer(&mut tous[1]);
    finir(&mut salle, &mut tous);
    assert_eq!(boites(&tous[0]), voulu);
}

#[test]
fn etaler_383_un_glisser_croise_s_ajoute() {
    for (qui, id) in [(0, "une"), (1, "une"), (0, "voisine"), (1, "voisine")] {
        let (mut salle, mut tous) = scene();
        glisser(&mut tous[qui], id, 40.0);
        tous[1 - qui].remove_annotations(T, &["m"]);
        let mut voulu = boites(&tous[1 - qui]);
        finir(&mut salle, &mut tous);
        voulu[usize::from(id != "une") * 2].left += 40.0;
        assert_eq!(boites(&tous[0]), voulu, "{qui} {id}");
        assert!(tous[0].project.annotation(T, "m").is_none());
    }
}

#[test]
fn etaler_383_l_un_etire_l_autre_supprime() {
    for etire in [0, 1] {
        let (mut salle, mut tous) = scene();
        etirer(&mut tous[etire]);
        tous[1 - etire].remove_annotations(T, &["m"]);
        let voulu = boites(&tous[0]);
        finir(&mut salle, &mut tous);
        assert_eq!(boites(&tous[0]), voulu, "{etire} étire");
        assert!(tous[0].project.annotation(T, "m").is_none(), "{etire}");
    }
}

/// Mon étalement retiré ne se défait pas une seconde fois ; la membrane que moi seul ai retirée revient.
#[test]
fn etaler_383_defaire_apres() {
    let (mut salle, mut tous) = scene();
    let avant = boites(&tous[0]);
    tous[0].remove_annotations(T, &["m"]);
    let voulu = boites(&tous[0]);
    tous[1].remove_annotations(T, &["m"]);
    finir(&mut salle, &mut tous);
    tous[1].undo();
    finir(&mut salle, &mut tous);
    assert_eq!(boites(&tous[0]), voulu, "le second n'a plus rien à défaire");
    tous[0].undo();
    finir(&mut salle, &mut tous);
    assert_eq!(boites(&tous[0]), avant, "le premier rend tout");

    let (mut salle, mut tous) = scene();
    etirer(&mut tous[0]);
    let voulu = boites(&tous[0]);
    tous[1].remove_annotations(T, &["m"]);
    finir(&mut salle, &mut tous);
    tous[1].undo();
    finir(&mut salle, &mut tous);
    assert_eq!(boites(&tous[0]), voulu, "rien ne s'étale ni ne se replie");
    let m = tous[0].project.annotation(T, "m").expect("revenue");
    assert!(matches!(m, Annotation::Membrane { mode, .. } if *mode == MembraneMode::Stretched));
}

/// Défait avant même d'être numéroté : mon geste et son contraire s'annulent, l'étalement de l'autre reste seul.
#[test]
fn etaler_383_defaire_en_route() {
    let (mut salle, mut tous) = scene();
    tous[0].remove_annotations(T, &["m"]);
    let voulu = boites(&tous[0]);
    tous[1].remove_annotations(T, &["m"]);
    tous[1].undo();
    finir(&mut salle, &mut tous);
    assert_eq!(boites(&tous[0]), voulu);
}

/// L'autre l'a ouverte, puis s'est ravisé avant ma lettre : mon étalement est le seul, il reste.
#[test]
fn etaler_383_l_autre_s_est_ravise() {
    let (mut salle, mut tous) = scene();
    tous[1].remove_annotations(T, &["m"]);
    let voulu = boites(&tous[1]);
    tous[0].remove_annotations(T, &["m"]);
    tous[0].undo();
    finir(&mut salle, &mut tous);
    assert_eq!(boites(&tous[0]), voulu);
}

/// Il en ouvre une, j'en ouvre deux d'un geste : la seconde, ouverte par moi seul, garde son étalement.
#[test]
fn etaler_383_plusieurs_minimisees() {
    let (mut salle, mut tous) = scene();
    let mut n = Annotation::membrane("n", 20000.0, 0.0, 300.0, 200.0);
    if let Annotation::Membrane { mode, .. } = &mut n {
        *mode = MembraneMode::Minimized;
    }
    poser(
        &mut tous[0],
        vec![n, note("trois", (21500.0, 900.0), Some("n"))],
    );
    finir(&mut salle, &mut tous);
    let trois = |s: &Store| s.project.annotation(T, "trois").expect("là").bounds();
    let avant = trois(&tous[0]);
    tous[0].remove_annotations(T, &["m"]);
    tous[1].remove_annotations(T, &["m", "n"]);
    let voulu = (boites(&tous[0]), trois(&tous[1]));
    assert_ne!(voulu.1, avant, "la seconde s'étale");
    finir(&mut salle, &mut tous);
    assert_eq!((boites(&tous[0]), trois(&tous[0])), voulu);
    assert_eq!(trois(&tous[1]), voulu.1);
}

/// **Perdue en route, ma lettre repart sous un autre nom** (🐞 421) : ce qu'un autre a étalé avant elle ne se pousse pas deux fois.
#[test]
fn etaler_421_une_suppression_perdue_n_etale_pas_deux_fois() {
    let (mut salle, mut tous) = scene();
    tous[1].remove_annotations(T, &["m"]);
    let voulu = boites(&tous[1]);
    perdre(&mut salle, &mut tous[1]);
    tous[0].remove_annotations(T, &["m"]);
    salle.poster(&mut tous[0]);
    finir(&mut salle, &mut tous);
    assert_eq!(boites(&tous[0]), voulu);
}

#[test]
fn etaler_421_un_etirement_perdu_n_etale_pas_deux_fois() {
    let (mut salle, mut tous) = scene();
    etirer(&mut tous[1]);
    let voulu = boites(&tous[1]);
    perdre(&mut salle, &mut tous[1]);
    etirer(&mut tous[0]);
    salle.poster(&mut tous[0]);
    finir(&mut salle, &mut tous);
    assert_eq!(boites(&tous[0]), voulu);
}
